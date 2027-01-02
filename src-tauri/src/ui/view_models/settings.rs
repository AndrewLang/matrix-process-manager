//! The settings dialog: a draft of the settings, applied on Save.

use super::AppViewModel;
use crate::{
    commands,
    ui::{
        kit::TextInput,
        mvvm::{background, spawn, Shared},
        settings::Settings,
    },
};
use gaf::{view_model, Signal};
use std::rc::Rc;

#[view_model]
pub struct SettingsViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    pub open: Signal<bool>,
    pub draft: Signal<Shared<Settings>>,
    pub category: Signal<usize>,
    pub error: Signal<String>,
    #[init(TextInput::new(""))]
    pub font: Rc<TextInput>,
    #[init(TextInput::new(""))]
    pub font_size: Rc<TextInput>,
    #[init(TextInput::new(""))]
    pub opacity: Rc<TextInput>,
    #[init(TextInput::new(""))]
    pub history: Rc<TextInput>,
    #[init(TextInput::new(""))]
    pub autocomplete: Rc<TextInput>,
    #[init(TextInput::new(""))]
    pub sqlite: Rc<TextInput>,
}

impl SettingsViewModel {
    pub fn open(&self) {
        self.app.menu.set(None);
        self.draft.set(Shared::new((*self.app.settings()).clone()));
        self.error.set(String::new());
        self.fill_fields();
        self.open.set(true);
    }

    pub fn close(&self) {
        self.open.set(false);
    }

    pub fn select_category(&self, index: usize) {
        self.category.set(index);
        self.app.menu.set(None);
    }

    /// Changes the draft; nothing is applied until [`Self::save`].
    pub fn edit(&self, change: impl FnOnce(&mut Settings)) {
        let mut draft = (*self.draft.get().0).clone();
        change(&mut draft);
        self.draft.set(Shared::new(draft));
    }

    pub fn reset(&self) {
        self.draft.set(Shared::default());
        self.fill_fields();
    }

    fn fill_fields(&self) {
        let draft = self.draft.get();
        self.font.set_value(draft.terminal_font.clone());
        self.font_size
            .set_value(draft.terminal_font_size.to_string());
        self.opacity.set_value(draft.terminal_opacity.to_string());
        self.history
            .set_value(draft.terminal_history_size.to_string());
        self.autocomplete
            .set_value(draft.autocomplete_delay_ms.to_string());
        self.sqlite.set_value(draft.sqlite_location.clone());
    }

    fn read_fields(&self) -> anyhow::Result<Settings> {
        let mut draft = (*self.draft.get().0).clone();
        let text = |input: &TextInput| input.value().trim().to_string();
        draft.terminal_font = text(&self.font);
        draft.terminal_font_size = text(&self.font_size).parse()?;
        draft.terminal_opacity = text(&self.opacity).parse()?;
        draft.terminal_history_size = text(&self.history).parse()?;
        draft.autocomplete_delay_ms = text(&self.autocomplete).parse()?;
        draft.sqlite_location = text(&self.sqlite);
        draft.validate()?;
        Ok(draft)
    }

    pub fn save(&self) {
        let next = match self.read_fields() {
            Ok(settings) => settings,
            Err(error) => {
                self.error.set(error.to_string());
                return;
            }
        };
        let this = self.__gaf.this().expect("the settings view model is alive");
        spawn(async move {
            let start = next.start_with_windows;
            if start != this.app.settings().start_with_windows {
                let result = background(move || commands::set_start_with_windows(start)).await;
                if let Err(error) = result {
                    this.error.set(error.message);
                    return;
                }
            }
            this.apply(next);
        });
    }

    fn apply(&self, mut next: Settings) {
        let current = self.app.settings();
        next.active_view = current.active_view.clone();
        next.sidebar_width = current.sidebar_width;
        next.update_interval_ms = current.update_interval_ms;
        next.window_width = current.window_width;
        next.window_height = current.window_height;
        next.window_x = current.window_x;
        next.window_y = current.window_y;
        next.window_maximized = current.window_maximized;
        let database_changed = next.sqlite_location != current.sqlite_location;
        self.app.update_settings(|settings| *settings = next);
        if self.app.save_settings() {
            self.close();
            self.app.message.set(
                if database_changed {
                    "Settings saved. Restart Prism to use the new SQLite location."
                } else {
                    "Settings saved."
                }
                .into(),
            );
        }
    }
}
