//! Operating system services GAF does not provide: the tray icon, showing and
//! hiding the window, file dialogs and the file manager.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn open_url(url: &str) {
    if let Err(error) = open::that_detached(url) {
        eprintln!("Could not open {url}: {error}");
    }
}

/// Shows `path` selected in the file manager.
pub fn reveal_path(path: &Path) {
    #[cfg(windows)]
    let result = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
    };
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let result = std::process::Command::new("xdg-open")
        .arg(path.parent().unwrap_or(path))
        .spawn();
    if let Err(error) = result {
        eprintln!("Could not reveal {}: {error}", path.display());
    }
}

pub fn write_clipboard(text: &str) {
    let result = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text));
    if let Err(error) = result {
        eprintln!("Could not copy to the clipboard: {error}");
    }
}

pub fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .ok()
}

pub fn save_file_dialog(directory: &Path, name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_directory(directory)
        .set_file_name(name)
        .save_file()
}

pub fn open_file_dialog(directory: &Path) -> Option<PathBuf> {
    rfd::FileDialog::new().set_directory(directory).pick_file()
}

/// The visible top-level window of this process.
#[cfg(windows)]
pub fn main_window() -> Option<isize> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowTextW, GetWindowThreadProcessId, GW_OWNER,
    };

    struct Search {
        process: u32,
        found: isize,
    }

    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` is the `Search` passed to `EnumWindows` below.
        let search = unsafe { &mut *(data as *mut Search) };
        let mut process = 0;
        let mut title = [0u16; 64];
        // SAFETY: `window` is valid for the duration of the enumeration and the
        // buffers match the lengths passed.
        let (owner, length) = unsafe {
            GetWindowThreadProcessId(window, &mut process);
            (
                GetWindow(window, GW_OWNER),
                GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32),
            )
        };
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        if process == search.process && owner.is_null() && title == "Prism" {
            search.found = window as isize;
            return 0;
        }
        1
    }

    let mut search = Search {
        process: std::process::id(),
        found: 0,
    };
    // SAFETY: the callback only uses `search` while `EnumWindows` runs.
    unsafe {
        EnumWindows(Some(visit), &mut search as *mut Search as LPARAM);
    }
    (search.found != 0).then_some(search.found)
}

#[cfg(windows)]
pub fn hide_window(window: isize) {
    // SAFETY: showing or hiding a window handle has no preconditions.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
            window as _,
            windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
        );
    }
}

#[cfg(windows)]
pub fn restore_window(window: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    // SAFETY: both calls accept any window handle.
    unsafe {
        ShowWindow(window as _, SW_RESTORE);
        SetForegroundWindow(window as _);
    }
}

static MINIMIZE_TO_TRAY: AtomicBool = AtomicBool::new(false);

/// Chooses whether minimizing hides the window in the tray.
pub fn set_minimize_to_tray(enabled: bool) {
    MINIMIZE_TO_TRAY.store(enabled, Ordering::Relaxed);
}

/// Hides the window as it is minimized, when [`set_minimize_to_tray`] asks.
pub fn watch_minimize() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EVENT_SYSTEM_MINIMIZESTART, WINEVENT_OUTOFCONTEXT,
        };

        unsafe extern "system" fn minimized(
            _: HWINEVENTHOOK,
            _: u32,
            window: HWND,
            _: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            if MINIMIZE_TO_TRAY.load(Ordering::Relaxed) && main_window() == Some(window as isize) {
                hide_window(window as isize);
            }
        }

        // SAFETY: the callback is a static function, limited to this process,
        // and runs on this thread's message loop until the process exits.
        unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZESTART,
                std::ptr::null_mut(),
                Some(minimized),
                std::process::id(),
                0,
                WINEVENT_OUTOFCONTEXT,
            );
        }
    }
}

/// Brings the window back when the tray icon is clicked.
pub fn restore_on_tray_click() {
    tray_icon::TrayIconEvent::set_event_handler(Some(|event| {
        if matches!(event, tray_icon::TrayIconEvent::Click { .. }) {
            #[cfg(windows)]
            if let Some(window) = main_window() {
                restore_window(window);
            }
        }
    }));
}

pub fn tray() -> anyhow::Result<tray_icon::TrayIcon> {
    let image = image::load_from_memory(include_bytes!("../../icons/icon.png"))?.into_rgba8();
    let (width, height) = image.dimensions();
    let icon = tray_icon::Icon::from_rgba(image.into_raw(), width, height)?;
    Ok(tray_icon::TrayIconBuilder::new()
        .with_tooltip("Prism")
        .with_icon(icon)
        .build()?)
}
