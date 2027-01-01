use gpui::{App, Window};

#[cfg(windows)]
pub fn window_handle(window: &Window) -> anyhow::Result<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow::anyhow!("{error}"))?
        .as_raw()
    {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        _ => anyhow::bail!("Window does not have a Win32 handle"),
    }
}

pub fn minimize(window: &Window, cx: &App, to_tray: bool) -> anyhow::Result<()> {
    if to_tray {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                window_handle(window)? as _,
                windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
            );
        }
        #[cfg(not(windows))]
        cx.hide();
    } else {
        window.minimize_window();
    }
    let _ = cx;
    Ok(())
}

pub fn restore(window: &Window, cx: &App) -> anyhow::Result<()> {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
            window_handle(window)? as _,
            windows_sys::Win32::UI::WindowsAndMessaging::SW_RESTORE,
        );
    }
    window.activate_window();
    cx.activate(true);
    Ok(())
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
