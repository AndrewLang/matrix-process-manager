use super::{AdapterSample, AppViewModel, MonitorViewModel, TableState};
use crate::models::{DiskDriveUsage, ProcessRow};
use gaf::{view_model, Signal};
use std::{cmp::Ordering, rc::Rc};

#[view_model]
pub struct PerformanceViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
    pub selected: Signal<usize>,
    pub gpu_adapter: Signal<usize>,
    pub network_adapter: Signal<usize>,
    pub disk_index: Signal<usize>,
    pub sort_by_label: Signal<bool>,
    /// Column widths and sort of the System theme's top consumers.
    pub consumers: Rc<TableState>,
}

impl PerformanceViewModel {
    /// Selects the CPU, GPU, memory, disk or network metric.
    pub fn select(&self, index: usize) {
        self.selected.set(index);
    }

    pub fn select_gpu(&self, adapter_index: usize) {
        self.gpu_adapter.set(adapter_index);
    }

    pub fn select_network(&self, adapter_index: usize) {
        self.network_adapter.set(adapter_index);
    }

    pub fn select_disk(&self, disk_index: usize) {
        self.disk_index.set(disk_index);
    }

    pub fn sort_disks(&self, by_label: bool) {
        self.sort_by_label.set(by_label);
    }

    /// The physical disks in the chosen order; unlabeled disks sort last by label.
    pub fn drives(&self) -> Vec<DiskDriveUsage> {
        let mut drives = self
            .monitor
            .snapshot()
            .map(|s| s.disk_drives.clone())
            .unwrap_or_default();
        if self.sort_by_label.get() {
            drives.sort_by(|a, b| {
                let left = a.labels.first().cloned().unwrap_or_default();
                let right = b.labels.first().cloned().unwrap_or_default();
                match (left.is_empty(), right.is_empty()) {
                    (true, false) => Ordering::Greater,
                    (false, true) => Ordering::Less,
                    _ => left
                        .to_lowercase()
                        .cmp(&right.to_lowercase())
                        .then(a.disk_index.cmp(&b.disk_index)),
                }
            });
        } else {
            drives.sort_by_key(|drive| drive.disk_index);
        }
        drives
    }

    /// One value per recent sample, oldest first.
    pub fn adapter_series<T>(&self, value: impl Fn(&AdapterSample) -> T) -> Vec<T> {
        self.monitor
            .history
            .get()
            .adapters
            .iter()
            .map(|sample| value(sample))
            .collect()
    }

    /// The five processes using the most CPU, then memory.
    pub fn top_consumers(&self) -> Vec<ProcessRow> {
        let Some(snapshot) = self.monitor.snapshot() else {
            return vec![];
        };
        let mut rows: Vec<&ProcessRow> = snapshot.processes.iter().collect();
        rows.sort_by(|a, b| {
            b.metrics
                .cpu_percent
                .partial_cmp(&a.metrics.cpu_percent)
                .unwrap_or(Ordering::Equal)
                .then(b.metrics.memory_bytes.cmp(&a.metrics.memory_bytes))
        });
        rows.into_iter().take(5).cloned().collect()
    }
}
