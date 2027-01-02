//! Samples the processes and hardware on a timer.

use super::AppViewModel;
use crate::{
    commands,
    models::*,
    ui::{
        fmt, kit,
        mvvm::{background, Shared},
    },
    AppState,
};
use base64::Engine;
use gaf::{view_model, Delay, RasterImage, Signal};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

pub const HISTORY_LEN: usize = 60;

pub struct AdapterSample {
    pub gpus: Vec<GpuAdapterUsage>,
    pub disks: Vec<DiskDriveUsage>,
    pub networks: Vec<NetworkAdapterUsage>,
}

/// The recent samples charts draw.
#[derive(Default)]
pub struct History {
    /// CPU, GPU, memory, disk and network percentages.
    pub metrics: VecDeque<[f32; 5]>,
    pub adapters: VecDeque<Rc<AdapterSample>>,
}

#[view_model]
pub struct MonitorViewModel {
    #[inject]
    backend: Arc<AppState>,
    #[inject]
    app: Rc<AppViewModel>,
    pub snapshot: Signal<Option<Shared<ProcessSnapshot>>>,
    pub history: Signal<Shared<History>>,
    /// Decoded application icons by their data URL.
    pub icons: Signal<Shared<HashMap<String, RasterImage>>>,
}

#[view_model]
impl MonitorViewModel {
    #[initialize]
    async fn monitor(&self) {
        loop {
            let backend = self.backend.clone();
            match background(move || commands::get_process_snapshot(&backend)).await {
                Ok(snapshot) => self.apply(snapshot),
                Err(error) => self.app.fail(error),
            }
            let mut interval = self.app.settings().update_interval_ms;
            while interval == 0 {
                Delay::new(Duration::from_millis(200)).await;
                interval = self.app.settings().update_interval_ms;
            }
            Delay::new(Duration::from_millis(interval)).await;
        }
    }
}

impl MonitorViewModel {
    fn apply(&self, snapshot: ProcessSnapshot) {
        let previous = self.history.get();
        let mut history = History {
            metrics: previous.metrics.clone(),
            adapters: previous.adapters.clone(),
        };
        history.metrics.push_back([
            snapshot.total_cpu_percent,
            snapshot.total_gpu_percent,
            if snapshot.total_memory_bytes == 0 {
                0.
            } else {
                snapshot.used_memory_bytes as f32 * 100. / snapshot.total_memory_bytes as f32
            },
            snapshot.total_disk_percent,
            snapshot.total_network_percent,
        ]);
        history.adapters.push_back(Rc::new(AdapterSample {
            gpus: snapshot.gpu_adapters.clone(),
            disks: snapshot.disk_drives.clone(),
            networks: snapshot.network_adapters.clone(),
        }));
        if history.metrics.len() > HISTORY_LEN {
            history.metrics.pop_front();
            history.adapters.pop_front();
        }
        self.decode_icons(&snapshot);
        self.history.set(Shared::new(history));
        self.snapshot.set(Some(Shared::new(snapshot)));
    }

    fn decode_icons(&self, snapshot: &ProcessSnapshot) {
        let seen: HashSet<&String> = snapshot
            .processes
            .iter()
            .filter_map(|p| p.info.icon_data_url.as_ref())
            .collect();
        let icons = self.icons.get();
        if seen.len() == icons.len() && seen.iter().all(|url| icons.contains_key(*url)) {
            return;
        }
        let mut next = HashMap::with_capacity(seen.len());
        for url in seen {
            if let Some(image) = icons.get(url) {
                next.insert(url.clone(), image.clone());
                continue;
            }
            let decoded = url
                .strip_prefix("data:image/png;base64,")
                .and_then(|encoded| {
                    base64::engine::general_purpose::STANDARD
                        .decode(encoded)
                        .ok()
                })
                .and_then(|bytes| kit::decode(&bytes));
            match decoded {
                Some(image) => {
                    next.insert(url.clone(), image);
                }
                None => eprintln!("Could not decode application icon"),
            }
        }
        self.icons.set(Shared::new(next));
    }

    pub fn snapshot(&self) -> Option<Shared<ProcessSnapshot>> {
        self.snapshot.get()
    }

    pub fn icon(&self, url: &str) -> Option<RasterImage> {
        self.icons.get().get(url).cloned()
    }

    pub fn metric_percents(&self) -> [f32; 5] {
        self.history
            .get()
            .metrics
            .back()
            .copied()
            .unwrap_or_default()
    }

    pub fn metric_details(&self) -> [String; 5] {
        let Some(snapshot) = self.snapshot() else {
            return Default::default();
        };
        let disk_bytes: u64 = snapshot
            .processes
            .iter()
            .map(|row| row.metrics.disk_read_bytes + row.metrics.disk_written_bytes)
            .sum();
        let network_bytes: u64 = snapshot
            .network_adapters
            .iter()
            .map(|adapter| adapter.receive_bytes_per_sec + adapter.send_bytes_per_sec)
            .sum();
        [
            "Total CPU usage".into(),
            "GPU engine utilization".into(),
            fmt::bytes_precise(snapshot.used_memory_bytes),
            fmt::bytes_rate(disk_bytes),
            fmt::bytes_rate(network_bytes),
        ]
    }

    pub fn series(&self, index: usize) -> Vec<f32> {
        self.history
            .get()
            .metrics
            .iter()
            .map(|sample| sample[index])
            .collect()
    }

    pub fn local_ip(&self) -> String {
        let Some(snapshot) = self.snapshot() else {
            return "Unavailable".into();
        };
        let usable = |address: &String| {
            !address.is_empty()
                && address.as_str() != "127.0.0.1"
                && !address.starts_with("169.254.")
                && !address.starts_with("0.")
        };
        let priority = |adapter: &NetworkAdapterUsage| -> i64 {
            let traffic =
                (adapter.receive_bytes_per_sec + adapter.send_bytes_per_sec).min(10_000_000) as i64;
            let details = format!(
                "{} {} {}",
                adapter.name,
                adapter.connection_name.clone().unwrap_or_default(),
                adapter.adapter_type.clone().unwrap_or_default()
            )
            .to_lowercase();
            let preferred = ["wi-fi", "wifi", "wireless", "ethernet", "lan"]
                .iter()
                .any(|pattern| details.contains(pattern));
            let penalized = [
                "virtual",
                "vmware",
                "hyper-v",
                "bluetooth",
                "loopback",
                "tunnel",
                "tap",
                "vpn",
                "vethernet",
                "wsl",
            ]
            .iter()
            .any(|pattern| details.contains(pattern));
            let mut score = traffic + (adapter.utilization_percent * 100.).round() as i64;
            if adapter.ipv4_addresses.iter().any(usable) {
                score += 10_000;
            }
            if adapter.link_speed_bits_per_sec.unwrap_or(0) > 0 {
                score += 1000;
            }
            if preferred {
                score += 400;
            }
            if penalized {
                score -= 600;
            }
            score
        };
        let mut adapters: Vec<_> = snapshot.network_adapters.iter().collect();
        adapters.sort_by_key(|adapter| std::cmp::Reverse(priority(adapter)));
        adapters
            .iter()
            .find_map(|adapter| adapter.ipv4_addresses.iter().find(|a| usable(a)).cloned())
            .unwrap_or_else(|| "Unavailable".into())
    }
}
