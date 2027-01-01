use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub publisher: String,
    pub status: String,
    pub user: String,
    pub path: String,
    pub has_visible_window: bool,
    pub icon_data_url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessMetrics {
    pub cpu_percent: f32,
    pub gpu_percent: f32,
    pub memory_bytes: u64,
    pub disk_read_bytes: u64,
    pub disk_written_bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRow {
    pub info: ProcessInfo,
    pub metrics: ProcessMetrics,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub model: String,
    pub current_speed_mhz: u64,
    pub base_speed_mhz: u64,
    pub sockets: usize,
    pub cores: usize,
    pub logical_processors: usize,
    pub uptime_seconds: u64,
    pub total_threads: usize,
    pub total_handles: Option<usize>,
    pub virtualization: Option<String>,
    pub l1_cache_bytes: Option<u64>,
    pub l2_cache_bytes: Option<u64>,
    pub l3_cache_bytes: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub installed_bytes: Option<u64>,
    pub in_use_bytes: u64,
    pub compressed_bytes: Option<u64>,
    pub available_bytes: u64,
    pub committed_bytes: u64,
    pub commit_limit_bytes: u64,
    pub cached_bytes: u64,
    pub paged_pool_bytes: u64,
    pub non_paged_pool_bytes: u64,
    pub speed_mhz: Option<u64>,
    pub slots_used: Option<usize>,
    pub slots_total: Option<usize>,
    pub form_factor: Option<String>,
    pub hardware_reserved_bytes: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuEngineUsage {
    pub name: String,
    pub utilization_percent: f32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuAdapterUsage {
    pub name: String,
    pub adapter_index: usize,
    pub utilization_percent: f32,
    pub engines: Vec<GpuEngineUsage>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskDriveUsage {
    pub name: String,
    pub labels: Vec<String>,
    pub disk_index: usize,
    pub active_time_percent: f32,
    pub average_response_time_ms: f32,
    pub read_bytes_per_sec: u64,
    pub write_bytes_per_sec: u64,
    pub capacity_bytes: Option<u64>,
    pub formatted_bytes: Option<u64>,
    pub system_disk: Option<bool>,
    pub page_file: Option<bool>,
    pub disk_type: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskVolumeUsage {
    pub label: String,
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub system_drive: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskCleanupTarget {
    pub id: String,
    pub name: String,
    pub path: String,
    pub description: String,
    pub bytes: u64,
    pub exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageInsight {
    pub id: String,
    pub name: String,
    pub path: String,
    pub category: String,
    pub description: String,
    pub safe_to_clean: bool,
    pub safety: String,
    pub bytes: u64,
    pub exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskCleanupScan {
    pub volumes: Vec<DiskVolumeUsage>,
    pub targets: Vec<DiskCleanupTarget>,
    pub usage_insights: Vec<DiskUsageInsight>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskCleanupRequest {
    pub target_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageInsightCleanupRequest {
    pub insight_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskCleanupResult {
    pub released_bytes: u64,
    pub skipped_bytes: u64,
    pub cleaned_targets: Vec<DiskCleanupTarget>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageInsightCleanupResult {
    pub released_bytes: u64,
    pub skipped_bytes: u64,
    pub cleaned_insight: DiskUsageInsight,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortUsage {
    pub protocol: String,
    pub local_address: String,
    pub local_port: u16,
    pub remote_address: Option<String>,
    pub remote_port: Option<u16>,
    pub state: String,
    pub pid: Option<u32>,
    pub process_name: String,
    pub process_path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortScan {
    pub scanned_at: String,
    pub ports: Vec<PortUsage>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDevice {
    pub ip_address: String,
    pub mac_address: Option<String>,
    pub hostname: Option<String>,
    pub interface_name: String,
    pub state: String,
    pub source: String,
    pub reachable: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDeviceScan {
    pub scanned_at: String,
    pub network_count: usize,
    pub devices: Vec<NetworkDevice>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyInfo {
    pub name: String,
    pub key_type: String,
    pub public_key_path: String,
    pub private_key_path: Option<String>,
    pub public_key: String,
    pub fingerprint: Option<String>,
    pub comment: Option<String>,
    pub modified_at: Option<String>,
    pub has_private_key: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyGenerationRequest {
    pub file_name: String,
    pub key_type: String,
    pub comment: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerAvailability {
    pub installed: bool,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub parent_name: Option<String>,
    pub service_name: Option<String>,
    pub state: String,
    pub status: String,
    pub ports: String,
    pub created: String,
    pub running: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerImage {
    pub id: String,
    pub repository: String,
    pub tag: String,
    pub size: String,
    pub created: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerRegistryRequest {
    pub registry: String,
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerRegistryImage {
    pub repository: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerDashboard {
    pub installed: bool,
    pub running: bool,
    pub version: Option<String>,
    pub server_version: Option<String>,
    pub error: Option<String>,
    pub containers: Vec<DockerContainer>,
    pub images: Vec<DockerImage>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkAdapterUsage {
    pub name: String,
    pub adapter_index: usize,
    pub utilization_percent: f32,
    pub receive_bytes_per_sec: u64,
    pub send_bytes_per_sec: u64,
    pub link_speed_bits_per_sec: Option<u64>,
    pub connection_name: Option<String>,
    pub mac_address: Option<String>,
    pub adapter_type: Option<String>,
    pub ipv4_addresses: Vec<String>,
    pub ipv6_addresses: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsInfo {
    pub device_name: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub system_type: Option<String>,
    pub device_id: Option<String>,
    pub product_id: Option<String>,
    pub os_edition: Option<String>,
    pub os_version: Option<String>,
    pub installed_on: Option<String>,
    pub os_build: Option<String>,
    pub experience: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSnapshot {
    pub processes: Vec<ProcessRow>,
    pub total_processes: usize,
    pub total_cpu_percent: f32,
    pub total_gpu_percent: f32,
    pub total_disk_percent: f32,
    pub total_network_percent: f32,
    pub used_memory_bytes: u64,
    pub total_memory_bytes: u64,
    pub cpu_info: CpuInfo,
    pub memory_info: MemoryInfo,
    pub gpu_adapters: Vec<GpuAdapterUsage>,
    pub disk_drives: Vec<DiskDriveUsage>,
    pub network_adapters: Vec<NetworkAdapterUsage>,
    pub windows_info: WindowsInfo,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupApp {
    pub name: String,
    pub publisher: String,
    pub icon_data_url: Option<String>,
    pub status: String,
    pub impact: String,
    pub startup_type: String,
    pub source: String,
    pub command: String,
    pub path: String,
    pub value_name: Option<String>,
    pub delay_seconds: Option<f32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupCommandUpdateRequest {
    pub source: String,
    pub value_name: String,
    pub command: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub fn process_snapshot_failed(message: impl Into<String>) -> Self {
        Self {
            code: "processSnapshotFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn native_tool_failed(message: impl Into<String>) -> Self {
        Self {
            code: "nativeToolFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn settings_failed(message: impl Into<String>) -> Self {
        Self {
            code: "settingsFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn process_action_failed(message: impl Into<String>) -> Self {
        Self {
            code: "processActionFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn terminal_failed(message: impl Into<String>) -> Self {
        Self {
            code: "terminalFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn disk_cleanup_failed(message: impl Into<String>) -> Self {
        Self {
            code: "diskCleanupFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn port_scan_failed(message: impl Into<String>) -> Self {
        Self {
            code: "portScanFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn network_scan_failed(message: impl Into<String>) -> Self {
        Self {
            code: "networkScanFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn ssh_key_failed(message: impl Into<String>) -> Self {
        Self {
            code: "sshKeyFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn docker_failed(message: impl Into<String>) -> Self {
        Self {
            code: "dockerFailed".to_string(),
            message: message.into(),
        }
    }

    pub fn screenshot_failed(message: impl Into<String>) -> Self {
        Self {
            code: "screenshotFailed".to_string(),
            message: message.into(),
        }
    }
}
