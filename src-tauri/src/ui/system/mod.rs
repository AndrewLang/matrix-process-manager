//! The System theme: Prism's screens built from GAF controls, following the
//! operating system's mode and accent.

mod console;
mod consumers;
mod dashboard;
mod docker;
mod hint;
mod layout;
mod network;
mod ops_common;
mod ops_table;
mod performance;
mod ports;
mod process_table;
mod processes;
mod scan;
mod settings;
mod shell;
mod side_pane;
mod ssh;
mod startup;
mod storage;
mod system_info;
mod theme;
mod widgets;

use crate::ui::view_models::ShellViewModel;
use gaf::{BindError, View, ViewBuilder, ViewRegistry};

pub use theme::service;

/// The window: whichever look the theme setting asks for.
pub struct RootView;

impl View<ShellViewModel> for RootView {
    fn build(&self, view: &mut ViewBuilder<'_, ShellViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let scope = view.scope().clone();
        view.tree_builder()
            .host_dialogs(&scope, vm.dialogs.clone())?;
        view.content(ShellViewModel::LOOK)?;
        Ok(())
    }
}

pub fn register(views: &mut ViewRegistry) -> Result<(), BindError> {
    views.add_view(RootView)?;
    views.add_view(shell::SystemView)?;
    views.add_view(shell::ConfirmView)?;
    views.add_view(processes::ProcessesPage)?;
    views.add_view(ports::PortsPage)?;
    views.add_view(network::NetworkPage)?;
    views.add_view(system_info::SystemPage)?;
    views.add_view(storage::StoragePage)?;
    views.add_view(storage::StorageRowView)?;
    views.add_view(docker::DockerPage)?;
    views.add_view(ssh::SshPage)?;
    views.add_view(startup::StartupPage)?;
    views.add_view(console::ConsolePage)?;
    views.add_view(settings::SettingsPage)?;
    views.add_view(dashboard::DashboardPage)?;
    views.add_view(performance::PerformancePage)?;
    Ok(())
}
