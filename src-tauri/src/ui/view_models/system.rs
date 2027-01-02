use super::{AppViewModel, MonitorViewModel};
use crate::ui::fmt;
use gaf::view_model;
use std::rc::Rc;

#[view_model]
pub struct SystemViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
}

/// A headline hardware component.
pub struct SystemCard {
    pub icon: &'static str,
    pub label: &'static str,
    pub value: String,
    pub detail: String,
}

/// The device and operating system facts, formatted for display.
pub struct SystemDetails {
    pub cards: Vec<SystemCard>,
    pub device_name: String,
    pub model: String,
    pub device_rows: Vec<(&'static str, String)>,
    pub os_rows: Vec<(&'static str, String)>,
}

fn sys_bytes(bytes: u64) -> String {
    if bytes >= 1 << 40 {
        format!("{:.2} TB", bytes as f64 / (1u64 << 40) as f64)
    } else if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    } else {
        format!("{bytes} B")
    }
}

fn or(value: &Option<String>, fallback: &str) -> String {
    value
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.into())
}

impl SystemViewModel {
    /// `None` until the first sample arrives.
    pub fn details(&self) -> Option<SystemDetails> {
        let snapshot = self.monitor.snapshot()?;
        let info = &snapshot.windows_info;
        let cpu = &snapshot.cpu_info;
        let cpu_model = cpu.model.split_whitespace().collect::<Vec<_>>().join(" ");
        let memory_used = fmt::bytes_precise(snapshot.used_memory_bytes);
        let installed = snapshot
            .memory_info
            .installed_bytes
            .filter(|bytes| *bytes > 0)
            .map(sys_bytes)
            .unwrap_or_else(|| memory_used.clone());
        let installed_detail = format!("{installed} ({memory_used} usable)");
        let speed = fmt::megahertz(cpu.current_speed_mhz);
        let gpus = &snapshot.gpu_adapters;
        let graphics_value = if gpus.len() > 1 {
            format!("{} GPUs", gpus.len())
        } else {
            gpus.first()
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "Unavailable".into())
        };
        let graphics_detail = match gpus.len() {
            0 => "No GPU adapters detected".to_string(),
            1 => gpus[0].name.clone(),
            _ => "Multiple GPUs installed".to_string(),
        };
        let graphics_list = if gpus.is_empty() {
            "Unavailable".to_string()
        } else {
            gpus.iter()
                .map(|g| g.name.clone())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let total: u64 = snapshot
            .disk_drives
            .iter()
            .map(|d| d.capacity_bytes.unwrap_or(0))
            .sum();
        let formatted: u64 = snapshot
            .disk_drives
            .iter()
            .map(|d| d.formatted_bytes.unwrap_or(0))
            .sum();
        let storage_total = if total > 0 {
            sys_bytes(total)
        } else {
            "Unavailable".into()
        };
        let storage_used = if total == 0 {
            "Unavailable".to_string()
        } else if formatted > 0 {
            format!("{} of {} used", sys_bytes(formatted), sys_bytes(total))
        } else {
            sys_bytes(total)
        };
        let card = |icon, label, value, detail| SystemCard {
            icon,
            label,
            value,
            detail,
        };
        let cards = vec![
            card("cpu", "Processor", cpu_model.clone(), speed.clone()),
            card(
                "memory",
                "Installed RAM",
                installed,
                snapshot
                    .memory_info
                    .speed_mhz
                    .filter(|s| *s > 0)
                    .map(|s| format!("Speed: {s} MT/s"))
                    .unwrap_or_else(|| "Speed unavailable".into()),
            ),
            card("gpu-card", "Graphics card", graphics_value, graphics_detail),
            card("device-hdd", "Storage", storage_total, storage_used.clone()),
        ];
        let device_name = or(&info.device_name, "Unknown");
        let device_rows = vec![
            ("Device name", device_name.clone()),
            ("Processor", format!("{cpu_model} ({speed})")),
            ("Installed RAM", installed_detail),
            ("Graphics card", graphics_list),
            ("Storage", storage_used),
            ("Device ID", or(&info.device_id, "Unavailable")),
            ("Product ID", or(&info.product_id, "Unavailable")),
            ("System type", or(&info.system_type, "Unknown")),
            ("Input support", "Standard input devices".into()),
        ];
        let os_rows = vec![
            ("Edition", or(&info.os_edition, "Unknown")),
            ("Version", or(&info.os_version, "Unknown")),
            ("Installed on", or(&info.installed_on, "Unavailable")),
            ("OS build", or(&info.os_build, "Unavailable")),
            ("System firmware", or(&info.experience, "Unavailable")),
        ];
        Some(SystemDetails {
            cards,
            device_name,
            model: or(&info.model, "Unknown"),
            device_rows,
            os_rows,
        })
    }
}
