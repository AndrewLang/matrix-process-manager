//! The ViewModels, one per screen plus the state they share.

mod app;
mod console;
mod dashboard;
mod docker;
mod looks;
mod monitor;
mod network;
mod performance;
mod ports;
mod processes;
mod settings;
mod shell;
mod ssh;
mod startup;
mod storage;
mod system;
mod table_state;

pub use app::{AppViewModel, Confirm, SettingsStore};
pub use console::ConsoleViewModel;
pub use dashboard::DashboardViewModel;
pub use docker::DockerViewModel;
pub use looks::{ConfirmViewModel, PrismLook, SystemLook};
pub use monitor::{AdapterSample, MonitorViewModel};
pub use network::NetworkViewModel;
pub use performance::PerformanceViewModel;
pub use ports::PortsViewModel;
pub use processes::{Groups, ProcessesViewModel};
pub use settings::SettingsViewModel;
pub use shell::{ShellViewModel, NAV, TOOLS};
pub use ssh::SshViewModel;
pub use startup::StartupViewModel;
pub use storage::StorageViewModel;
pub use system::SystemViewModel;
pub use table_state::{next_sort, TableState};
