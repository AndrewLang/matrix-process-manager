use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub active_view: String,
    pub sidebar_width: f32,
    pub update_interval_ms: u64,
    pub confirm_before_killing_processes: bool,
    pub minimize_to_tray: bool,
    pub start_with_windows: bool,
    /// `prism`, or `system` to match the operating system.
    pub theme: String,
    pub terminal_shell: String,
    pub language: String,
    pub date_time_format: String,
    pub terminal_font: String,
    pub terminal_font_size: f32,
    pub terminal_history_size: usize,
    pub command_intelligence: bool,
    pub autocomplete_delay_ms: u64,
    pub terminal_opacity: u8,
    pub terminal_theme: String,
    pub terminal_cursor_style: String,
    pub indexing_schedule: String,
    pub sqlite_location: String,
    pub tools: Vec<String>,
    pub window_width: f32,
    pub window_height: f32,
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    pub window_maximized: bool,
    /// Side panes collapsed to a strip in the System theme.
    pub collapsed_panes: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            active_view: "dashboard".into(),
            sidebar_width: 200.,
            update_interval_ms: 1000,
            confirm_before_killing_processes: true,
            minimize_to_tray: false,
            start_with_windows: false,
            theme: "prism".into(),
            terminal_shell: if cfg!(windows) { "powerShell" } else { "zsh" }.into(),
            language: "System Default".into(),
            date_time_format: "System Default".into(),
            terminal_font: if cfg!(windows) {
                "Cascadia Mono"
            } else {
                "Menlo"
            }
            .into(),
            terminal_font_size: 12.,
            terminal_history_size: 600,
            command_intelligence: false,
            autocomplete_delay_ms: 120,
            terminal_opacity: 96,
            terminal_theme: "matrix".into(),
            terminal_cursor_style: "block".into(),
            indexing_schedule: "manual".into(),
            sqlite_location: "default".into(),
            tools: [
                "taskManager",
                "systemSettings",
                "diskManager",
                "terminal",
                "envVariables",
                "snippingTool",
            ]
            .map(str::to_owned)
            .to_vec(),
            window_width: 1920.,
            window_height: 1080.,
            window_x: None,
            window_y: None,
            window_maximized: false,
            collapsed_panes: Vec::new(),
        }
    }
}

impl Settings {
    pub fn path() -> anyhow::Result<PathBuf> {
        Ok(dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Application configuration directory is unavailable"))?
            .join("Prism")
            .join("settings.json"))
    }

    pub fn load() -> anyhow::Result<Self> {
        let path = Self::path()?;
        let settings = match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error.into()),
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (120. ..=320.).contains(&self.sidebar_width),
            "Sidebar width must be 120-320"
        );
        anyhow::ensure!(
            [0, 500, 1000, 2000, 5000].contains(&self.update_interval_ms),
            "Invalid refresh interval"
        );
        anyhow::ensure!(
            (8. ..=32.).contains(&self.terminal_font_size),
            "Terminal font size must be 8-32"
        );
        anyhow::ensure!(
            (100..=5000).contains(&self.terminal_history_size),
            "Terminal history must be 100-5000 lines"
        );
        anyhow::ensure!(
            self.autocomplete_delay_ms <= 1000,
            "Autocomplete delay must be 0-1000 ms"
        );
        anyhow::ensure!(
            (50..=100).contains(&self.terminal_opacity),
            "Terminal opacity must be 50-100"
        );
        anyhow::ensure!(
            ["prism", "system"].contains(&self.theme.as_str()),
            "Invalid theme"
        );
        anyhow::ensure!(
            ["matrix", "midnight", "slate"].contains(&self.terminal_theme.as_str()),
            "Invalid terminal theme"
        );
        anyhow::ensure!(
            ["block", "bar", "underline"].contains(&self.terminal_cursor_style.as_str()),
            "Invalid cursor style"
        );
        anyhow::ensure!(
            ["system", "powerShell", "cmd", "zsh", "bash"].contains(&self.terminal_shell.as_str()),
            "Invalid terminal shell"
        );
        anyhow::ensure!(
            ["manual", "startup", "hourly", "daily"].contains(&self.indexing_schedule.as_str()),
            "Invalid indexing schedule"
        );
        anyhow::ensure!(
            self.window_width.is_finite() && self.window_width >= 980.,
            "Invalid window width"
        );
        anyhow::ensure!(
            self.window_height.is_finite() && self.window_height >= 640.,
            "Invalid window height"
        );
        anyhow::ensure!(
            self.window_x.is_none_or(f32::is_finite) && self.window_y.is_none_or(f32::is_finite),
            "Invalid window position"
        );
        anyhow::ensure!(
            self.sqlite_location == "default"
                || std::path::Path::new(&self.sqlite_location).is_absolute(),
            "SQLite location must be default or an absolute file path"
        );
        anyhow::ensure!(
            !self.terminal_font.trim().is_empty(),
            "Terminal font cannot be empty"
        );
        anyhow::ensure!(
            [
                "dashboard",
                "processes",
                "performance",
                "storage",
                "ports",
                "network",
                "docker",
                "ssh",
                "startup",
                "system",
                "console",
                "settings"
            ]
            .contains(&self.active_view.as_str()),
            "Unknown view"
        );
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        self.validate()?;
        let path = Self::path()?;
        std::fs::create_dir_all(
            path.parent()
                .ok_or_else(|| anyhow::anyhow!("Invalid settings path"))?,
        )?;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temporary, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        settings.validate().unwrap();
        let saved = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.terminal_history_size, 600);
        assert_eq!(restored.tools.len(), 6);
    }

    #[test]
    fn rejects_invalid_settings() {
        let mut settings = Settings::default();
        settings.update_interval_ms = 1;
        assert!(settings.validate().is_err());
        settings.update_interval_ms = 1000;
        settings.terminal_history_size = usize::MAX;
        assert!(settings.validate().is_err());
    }
}
