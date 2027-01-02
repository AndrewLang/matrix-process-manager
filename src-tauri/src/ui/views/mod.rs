//! The views: functions from ViewModel state to elements, drawn by the shell.

pub mod common;
mod console;
mod dashboard;
mod docker;
mod grid;
mod network;
mod performance;
mod ports;
mod processes;
mod settings_dialog;
mod shell;
mod ssh;
mod startup;
mod storage;
mod system;

pub use shell::ShellView;
