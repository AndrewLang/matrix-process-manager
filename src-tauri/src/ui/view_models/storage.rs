use super::{AppViewModel, Confirm, MonitorViewModel, TableState};
use crate::{
    commands,
    models::*,
    ui::{
        fmt,
        mvvm::{background, spawn, Shared},
    },
};
use gaf::{view_model, Signal};
use std::{collections::HashSet, rc::Rc};

#[view_model]
pub struct StorageViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
    pub scan: Signal<Option<Shared<DiskCleanupScan>>>,
    pub loading: Signal<bool>,
    pub cleaning: Signal<bool>,
    pub error: Signal<String>,
    pub released: Signal<Option<u64>>,
    pub skipped: Signal<u64>,
    pub volume: Signal<String>,
    pub selected: Signal<HashSet<String>>,
    pub insights_tab: Signal<bool>,
    pub table: Signal<bool>,
    /// Column widths and sort of the Table view's candidates and insights.
    pub candidates_table: Rc<TableState>,
    pub insights_table: Rc<TableState>,
}

impl StorageViewModel {
    pub fn refresh(self: &Rc<Self>) {
        self.app.message.set(String::new());
        self.load();
    }

    /// The refresh button, which also dismisses the last cleanup's totals.
    pub fn rescan(self: &Rc<Self>) {
        if self.loading.get() || self.cleaning.get() {
            return;
        }
        self.released.set(None);
        self.skipped.set(0);
        self.load();
    }

    fn load(self: &Rc<Self>) {
        self.loading.set(true);
        self.error.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let result = background(commands::get_disk_cleanup_scan).await;
            vm.loading.set(false);
            match result {
                Ok(scan) => vm.apply(scan),
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    fn apply(&self, scan: DiskCleanupScan) {
        let volume = self.volume.get();
        if !scan.volumes.iter().any(|v| v.label == volume) {
            self.volume.set(
                scan.volumes
                    .iter()
                    .find(|v| v.system_drive)
                    .or(scan.volumes.first())
                    .map(|v| v.label.clone())
                    .unwrap_or_default(),
            );
        }
        let mut selected = self.selected.get();
        selected.retain(|id| scan.targets.iter().any(|t| &t.id == id));
        self.selected.set(selected);
        self.scan.set(Some(Shared::new(scan)));
    }

    pub fn toggle_target(&self, id: &str) {
        let mut selected = self.selected.get();
        if !selected.remove(id) {
            selected.insert(id.to_owned());
        }
        self.selected.set(selected);
    }

    pub fn request_clean_targets(self: &Rc<Self>) {
        let count = self.selected.get().len();
        if count == 0 || self.cleaning.get() {
            return;
        }
        let vm = self.clone();
        self.app.ask(Confirm {
            heading: "Clean storage",
            title: format!("Clean {count} selected folders?"),
            message: "This permanently removes the contents of the selected cleanup folders."
                .into(),
            detail: None,
            label: "Clean".into(),
            icon: "stars",
            color: 0xff9a2e,
            action: Box::new(move |_| vm.clean_targets()),
        });
    }

    pub fn request_clean_insight(self: &Rc<Self>, insight: &DiskUsageInsight) {
        let vm = self.clone();
        let id = insight.id.clone();
        self.app.ask(Confirm {
            heading: "Clean folder",
            title: format!("Clean {}?", insight.name),
            message: format!(
                "This removes the contents of the folder and may release {}.",
                fmt::bytes_compact(insight.bytes)
            ),
            detail: Some(insight.path.clone()),
            label: "Clean".into(),
            icon: "stars",
            color: 0xff9a2e,
            action: Box::new(move |_| vm.clean_insight(id.clone())),
        });
    }

    fn clean_targets(self: &Rc<Self>) {
        let target_ids: Vec<String> = self.selected.get().into_iter().collect();
        self.cleaning.set(true);
        self.error.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let request = DiskCleanupRequest { target_ids };
            let result = background(move || commands::clean_disk(request)).await;
            vm.cleaning.set(false);
            match result {
                Ok(done) => {
                    vm.released.set(Some(done.released_bytes));
                    vm.skipped.set(done.skipped_bytes);
                    vm.selected.set(HashSet::new());
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    fn clean_insight(self: &Rc<Self>, insight_id: String) {
        self.cleaning.set(true);
        self.error.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let request = DiskUsageInsightCleanupRequest { insight_id };
            let result = background(move || commands::clean_disk_usage_insight(request)).await;
            vm.cleaning.set(false);
            match result {
                Ok(done) => {
                    vm.released.set(Some(done.released_bytes));
                    vm.skipped.set(done.skipped_bytes);
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }
}
