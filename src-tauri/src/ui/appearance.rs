//! The operating system's light or dark mode and accent color, followed by the
//! System theme.

/// Zooms the System theme from GAF's 14 px text to the size of the OS's own
/// UI text: 12 px on Windows, 13 px on macOS.
pub const SYSTEM_ZOOM: f32 = if cfg!(target_os = "macos") {
    13. / 14.
} else {
    12. / 14.
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub dark: bool,
    /// The accent shade used on light surfaces.
    pub accent_light: [u8; 3],
    /// The accent shade used on dark surfaces.
    pub accent_dark: [u8; 3],
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            dark: true,
            accent_light: [0, 95, 184],
            accent_dark: [96, 205, 255],
        }
    }
}

#[cfg(windows)]
pub fn read() -> Appearance {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    let user = RegKey::predef(HKEY_CURRENT_USER);
    let light = user
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"));
    let mut appearance = Appearance {
        // Windows is light unless the value says otherwise.
        dark: light.is_ok_and(|light| light == 0),
        ..Appearance::default()
    };
    // Eight RGBA shades: three light ones, the accent, then three dark ones.
    // WinUI fills with "light 2" on dark and "dark 1" on light.
    if let Ok(palette) = user
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
        .and_then(|key| key.get_raw_value("AccentPalette"))
    {
        if let [_, _, _, _, r, g, b, _, _, _, _, _, _, _, _, _, x, y, z, ..] = palette.bytes[..] {
            appearance.accent_dark = [r, g, b];
            appearance.accent_light = [x, y, z];
        }
    }
    appearance
}

#[cfg(target_os = "macos")]
pub fn read() -> Appearance {
    let preferences = dirs::home_dir().and_then(|home| {
        plist::Value::from_file(home.join("Library/Preferences/.GlobalPreferences.plist")).ok()
    });
    let setting = |name: &str| {
        preferences
            .as_ref()
            .and_then(plist::Value::as_dictionary)
            .and_then(|values| values.get(name))
    };
    let accent = match setting("AppleAccentColor").and_then(plist::Value::as_signed_integer) {
        Some(-1) => [142, 142, 147],
        Some(0) => [255, 82, 87],
        Some(1) => [247, 130, 27],
        Some(2) => [255, 198, 0],
        Some(3) => [98, 186, 70],
        Some(5) => [165, 80, 167],
        Some(6) => [247, 79, 158],
        _ => [0, 122, 255],
    };
    Appearance {
        dark: setting("AppleInterfaceStyle").and_then(plist::Value::as_string) == Some("Dark"),
        accent_light: accent,
        accent_dark: accent,
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn read() -> Appearance {
    Appearance::default()
}
