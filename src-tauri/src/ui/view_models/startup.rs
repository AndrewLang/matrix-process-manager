use super::{AppViewModel, MonitorViewModel, TableState};
use crate::{
    commands,
    models::{StartupApp, StartupCommandUpdateRequest},
    ui::{
        kit::{Drag, DragPhase, TextInput},
        mvvm::{background, spawn, Shared},
    },
    AppState,
};
use gaf::{view_model, Signal};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

pub struct Column {
    pub label: &'static str,
    pub width: f32,
    pub min: f32,
    pub right: bool,
}

const fn column(label: &'static str, width: f32, min: f32, right: bool) -> Column {
    Column {
        label,
        width,
        min,
        right,
    }
}

/// Where the command editor was last painted, to hit-test and follow the caret.
#[derive(Default)]
pub struct CommandEditor {
    pub viewport_y: Cell<f32>,
    pub content: Cell<(f32, f32)>,
    /// The text and caret of the previous frame.
    pub seen: RefCell<(String, usize)>,
}

#[view_model]
pub struct StartupViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
    #[inject]
    backend: Arc<AppState>,
    pub apps: Signal<Shared<Vec<StartupApp>>>,
    #[init(TextInput::new("Search startup apps..."))]
    pub query: Rc<TextInput>,
    pub source: Signal<usize>,
    pub impact: Signal<usize>,
    #[init(Signal::new(true))]
    pub show_disabled: Signal<bool>,
    pub selected: Signal<Option<String>>,
    #[init(TextInput::multiline(""))]
    pub command: Rc<TextInput>,
    pub editor: Rc<CommandEditor>,
    pub saving: Signal<bool>,
    pub error: Signal<String>,
    #[init(Signal::new(Self::COLUMNS.iter().map(|c| c.width).collect()))]
    pub widths: Signal<Vec<f32>>,
    /// The width of the column being resized when its drag started.
    drag_width: Cell<f32>,
    /// Column widths and sort of the System theme's table.
    pub table: Rc<TableState>,
}

impl StartupViewModel {
    pub const COLUMNS: [Column; 7] = [
        column("Name", 260., 160., false),
        column("Publisher", 160., 112., false),
        column("Status", 96., 82., false),
        column("Impact", 96., 82., false),
        column("Startup Type", 132., 104., false),
        column("Source", 132., 104., false),
        column("Actions", 92., 76., true),
    ];
    pub const SOURCES: [&'static str; 3] = ["All Sources", "Registry", "Startup Folder"];
    pub const IMPACTS: [&'static str; 4] = ["All Impact", "High", "Medium", "Low"];

    pub fn refresh(self: &Rc<Self>) {
        self.app.message.set(String::new());
        self.load();
    }

    pub fn load(self: &Rc<Self>) {
        let backend = self.backend.clone();
        let vm = self.clone();
        spawn(async move {
            match background(move || commands::get_startup_apps(&backend)).await {
                Ok(apps) => {
                    vm.apps.set(Shared::new(apps));
                    vm.sync_selection();
                }
                Err(error) => {
                    vm.apps.set(Shared::default());
                    vm.error.set(error.message);
                }
            }
        });
    }

    /// Indices of the apps passing the filters, enabled ones first.
    pub fn visible(&self) -> Vec<usize> {
        let filter = self.query.value().trim().to_lowercase();
        let (source, impact) = (self.source.get(), self.impact.get());
        let show_disabled = self.show_disabled.get();
        let apps = self.apps.get();
        let mut visible: Vec<usize> = apps
            .iter()
            .enumerate()
            .filter(|(_, app)| {
                (filter.is_empty()
                    || app.name.to_lowercase().contains(&filter)
                    || app.publisher.to_lowercase().contains(&filter)
                    || app.command.to_lowercase().contains(&filter))
                    && (source == 0 || app.startup_type == Self::SOURCES[source])
                    && (impact == 0 || app.impact == Self::IMPACTS[impact])
                    && (show_disabled || app.status == "Enabled")
            })
            .map(|(index, _)| index)
            .collect();
        visible.sort_by(|a, b| {
            let (left, right) = (&apps[*a], &apps[*b]);
            ((left.status != "Enabled") as u8, left.name.to_lowercase())
                .cmp(&((right.status != "Enabled") as u8, right.name.to_lowercase()))
        });
        visible
    }

    pub fn selected_app(&self) -> Option<StartupApp> {
        let apps = self.apps.get();
        self.selected
            .get()
            .and_then(|name| apps.iter().find(|app| app.name == name))
            .or_else(|| self.visible().first().map(|index| &apps[*index]))
            .cloned()
    }

    fn sync_selection(&self) {
        self.selected.set(self.selected_app().map(|app| app.name));
        self.reset_command();
    }

    fn reset_command(&self) {
        if let Some(app) = self.selected_app() {
            self.command.set_value(app.command);
        }
    }

    pub fn select(&self, name: String) {
        self.selected.set(Some(name));
        self.error.set(String::new());
        self.reset_command();
    }

    pub fn revert(&self) {
        self.reset_command();
        self.error.set(String::new());
    }

    pub fn save(self: &Rc<Self>) {
        if self.saving.get() {
            return;
        }
        let Some(app) = self.selected_app() else {
            return;
        };
        let Some(value_name) = app.value_name else {
            return;
        };
        let command = self.command.value();
        if command.trim().is_empty() {
            self.error.set("Command cannot be empty.".into());
            return;
        }
        self.saving.set(true);
        let request = StartupCommandUpdateRequest {
            source: app.source,
            value_name,
            command,
        };
        let backend = self.backend.clone();
        let vm = self.clone();
        spawn(async move {
            let result =
                background(move || commands::update_startup_command(&backend, request)).await;
            vm.saving.set(false);
            match result {
                Ok(()) => {
                    vm.error.set(String::new());
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn resize_column(&self, index: usize, drag: &Drag) {
        let mut widths = self.widths.get();
        if drag.phase == DragPhase::Start {
            self.drag_width.set(widths[index]);
            return;
        }
        widths[index] =
            (self.drag_width.get() + drag.x - drag.start_x).max(Self::COLUMNS[index].min);
        self.widths.set(widths);
    }
}
