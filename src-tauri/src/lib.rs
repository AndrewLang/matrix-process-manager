mod command_knowledge;
mod commands;
mod disk_cleanup;
mod managers;
mod models;
mod providers;
mod startup;
mod terminal;
mod ui;

use command_knowledge::service::CommandKnowledgeService;
use managers::ProcessManager;
use providers::SysinfoProcessProvider;
use startup::StartupManager;
use terminal::service::TerminalService;

pub struct AppState {
    process_manager: ProcessManager<SysinfoProcessProvider>,
    startup_manager: StartupManager,
    terminal_service: TerminalService,
    command_knowledge_service: CommandKnowledgeService,
}

impl AppState {
    fn new(database_path: Option<&std::path::Path>) -> Result<Self, models::CommandError> {
        Ok(Self {
            process_manager: ProcessManager::new(SysinfoProcessProvider::new()),
            startup_manager: StartupManager::new(),
            terminal_service: TerminalService::new()?,
            command_knowledge_service: CommandKnowledgeService::with_database_path(database_path)?,
        })
    }
}

pub fn run() {
    ui::run();
}
