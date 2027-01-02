//! State every screen shares: settings, status messages, the confirmation
//! dialog and the open menu.

use crate::{
    models::CommandError,
    ui::{
        appearance::{self, Appearance},
        kit::Cx,
        mvvm::{spawn, Shared},
        settings::Settings,
    },
};
use gaf::{view_model, Delay, Signal};
use std::{rc::Rc, sync::Arc, time::Duration};

/// The settings loaded before the window opens.
pub struct SettingsStore {
    pub loaded: Settings,
}

/// A destructive action awaiting confirmation.
pub struct Confirm {
    pub heading: &'static str,
    pub title: String,
    pub message: String,
    pub detail: Option<String>,
    pub label: String,
    pub icon: &'static str,
    pub color: u32,
    pub action: Box<dyn Fn(&mut Cx)>,
}

#[view_model]
pub struct AppViewModel {
    #[inject]
    store: Arc<SettingsStore>,
    pub settings: Signal<Shared<Settings>>,
    pub error: Signal<Option<String>>,
    pub notice: Signal<Option<String>>,
    /// The status chip page headers show, such as "Endpoint copied.".
    pub message: Signal<String>,
    pub confirm: Signal<Option<Shared<Confirm>>>,
    /// The id of the open drop-down or popup menu.
    pub menu: Signal<Option<String>>,
    /// The id of the screen being shown.
    pub view: Signal<String>,
    /// The operating system's look, followed while the theme is `system`.
    pub appearance: Signal<Appearance>,
}

#[view_model]
impl AppViewModel {
    #[initialize]
    fn load(&self) {
        self.settings.set(Shared::new(self.store.loaded.clone()));
        self.view.set(self.store.loaded.active_view.clone());
        self.appearance.set(appearance::read());
        let current = self.appearance.clone();
        spawn(async move {
            loop {
                Delay::new(Duration::from_secs(2)).await;
                let next = appearance::read();
                if next != current.get() {
                    current.set(next);
                }
            }
        });
    }
}

impl AppViewModel {
    /// Whether the System theme's GAF views are shown instead of Prism's.
    pub fn system_theme(&self) -> bool {
        self.settings().theme == "system"
    }

    pub fn pane_collapsed(&self, pane: &str) -> bool {
        self.settings().collapsed_panes.iter().any(|id| id == pane)
    }

    /// Collapses or expands the side pane `pane` and remembers it.
    pub fn toggle_pane(&self, pane: &str) {
        self.update_settings(|settings| {
            let collapsed = &mut settings.collapsed_panes;
            match collapsed.iter().position(|id| id == pane) {
                Some(index) => {
                    collapsed.remove(index);
                }
                None => collapsed.push(pane.to_owned()),
            }
        });
        self.save_settings();
    }

    /// Shows the screen `id` and remembers it.
    pub fn navigate(&self, id: &str) {
        self.menu.set(None);
        self.update_settings(|settings| settings.active_view = id.to_owned());
        self.save_settings();
        self.view.set(id.to_owned());
    }

    pub fn settings(&self) -> Rc<Settings> {
        self.settings.get().0
    }

    /// Changes settings in memory; call [`Self::save_settings`] to persist them.
    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = (*self.settings()).clone();
        change(&mut settings);
        self.settings.set(Shared::new(settings));
    }

    pub fn save_settings(&self) -> bool {
        match self.settings().save() {
            Ok(()) => true,
            Err(error) => {
                self.fail(CommandError::settings_failed(error.to_string()));
                false
            }
        }
    }

    pub fn fail(&self, error: CommandError) {
        eprintln!("{}: {}", error.code, error.message);
        self.error
            .set(Some(format!("{}: {}", error.code, error.message)));
    }

    pub fn notify(&self, message: impl Into<String>) {
        self.notice.set(Some(message.into()));
    }

    pub fn ask(&self, confirm: Confirm) {
        self.menu.set(None);
        self.confirm.set(Some(Shared::new(confirm)));
    }

    pub fn toggle_menu(&self, id: &str) {
        let open = self.menu.get().as_deref() == Some(id);
        self.menu.set((!open).then(|| id.to_owned()));
    }

    pub fn is_menu_open(&self, id: &str) -> bool {
        self.menu.get().as_deref() == Some(id)
    }
}
