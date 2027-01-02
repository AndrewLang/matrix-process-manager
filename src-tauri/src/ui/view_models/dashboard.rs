use super::{AppViewModel, MonitorViewModel, PerformanceViewModel, TableState};
use crate::models::ProcessRow;
use gaf::{view_model, Signal};
use std::rc::Rc;

#[view_model]
pub struct DashboardViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
    #[inject]
    pub performance: Rc<PerformanceViewModel>,
    pub details_closed: Signal<bool>,
    /// Column widths and sort of the System theme's top consumers.
    pub consumers: Rc<TableState>,
}

impl DashboardViewModel {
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
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.metrics.memory_bytes.cmp(&a.metrics.memory_bytes))
        });
        rows.into_iter().take(5).cloned().collect()
    }

    pub fn system_summary(&self) -> Vec<(&'static str, String)> {
        let details = self.monitor.metric_details();
        let snapshot = self.monitor.snapshot();
        let info = snapshot.as_ref().map(|s| &s.cpu_info);
        let unavailable = || "Unavailable".to_string();
        vec![
            (
                "OS",
                if cfg!(windows) { "Win32" } else { "MacIntel" }.into(),
            ),
            (
                "CPU",
                info.map(|i| i.model.clone()).unwrap_or_else(unavailable),
            ),
            (
                "Cores",
                info.map(|i| i.cores.to_string())
                    .unwrap_or_else(unavailable),
            ),
            (
                "Memory",
                if details[2].is_empty() {
                    unavailable()
                } else {
                    details[2].clone()
                },
            ),
            ("Architecture", "64-bit".into()),
            (
                "Virtualization",
                info.and_then(|i| i.virtualization.clone())
                    .unwrap_or_else(unavailable),
            ),
        ]
    }

    /// Shows the performance screen with the metric at `index` selected.
    pub fn open_performance(&self, index: usize) {
        self.performance.select(index);
        self.app.navigate("performance");
    }
}
