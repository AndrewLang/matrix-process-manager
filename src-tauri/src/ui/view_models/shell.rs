//! The window: navigation, command palette, tray and the screens it hosts.

use super::*;
use crate::{
    commands,
    ui::{
        appearance::SYSTEM_ZOOM,
        kit::TextInput,
        mvvm::{background, spawn},
        platform,
        settings::Settings,
    },
};
use gaf::{view_model, Delay, DialogService, Signal, Subscription, UiZoom, ViewModelRef};
use std::{cell::RefCell, rc::Rc, time::Duration};

pub const NAV: [(&str, &str, &str); 11] = [
    ("dashboard", "Dashboard", "speedometer2"),
    ("processes", "Processes", "list-task"),
    ("performance", "Performance", "activity"),
    ("storage", "Storage", "device-ssd"),
    ("ports", "Ports", "ethernet"),
    ("network", "Network", "router"),
    ("docker", "Docker", "box-seam"),
    ("ssh", "SSH Keys", "key"),
    ("startup", "Startup Apps", "rocket-takeoff"),
    ("system", "System Info", "info-circle"),
    ("console", "Console (Beta)", "terminal-plus"),
];

pub struct Tool {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
}

const fn label(windows: &'static str, mac: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        windows
    }
}

pub const TOOLS: [Tool; 6] = [
    Tool {
        id: "taskManager",
        label: label("Task Manager", "Activity Monitor"),
        icon: "window-stack",
    },
    Tool {
        id: "systemSettings",
        label: label("System Setting", "System Settings"),
        icon: "sliders",
    },
    Tool {
        id: "diskManager",
        label: label("Disk Manager", "Disk Utility"),
        icon: "device-hdd",
    },
    Tool {
        id: "terminal",
        label: "Terminal",
        icon: "terminal",
    },
    Tool {
        id: "envVariables",
        label: label("Env Variables", "Environment"),
        icon: "braces",
    },
    Tool {
        id: "snippingTool",
        label: label("Snipping Tool", "Screenshot"),
        icon: "scissors",
    },
];

#[derive(Clone, Copy)]
pub enum PaletteTarget {
    View(&'static str),
    Tool(&'static str),
}

#[derive(Clone, Copy)]
pub struct PaletteItem {
    pub label: &'static str,
    pub icon: &'static str,
    pub target: PaletteTarget,
}

#[view_model]
pub struct ShellViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
    #[inject]
    pub dashboard: Rc<DashboardViewModel>,
    #[inject]
    pub processes: Rc<ProcessesViewModel>,
    #[inject]
    pub performance: Rc<PerformanceViewModel>,
    #[inject]
    pub storage: Rc<StorageViewModel>,
    #[inject]
    pub ports: Rc<PortsViewModel>,
    #[inject]
    pub network: Rc<NetworkViewModel>,
    #[inject]
    pub ssh: Rc<SshViewModel>,
    #[inject]
    pub startup: Rc<StartupViewModel>,
    #[inject]
    pub docker: Rc<DockerViewModel>,
    #[inject]
    pub system: Rc<SystemViewModel>,
    #[inject]
    pub console: Rc<ConsoleViewModel>,
    #[inject]
    pub settings_dialog: Rc<SettingsViewModel>,
    #[inject]
    pub dialogs: Rc<DialogService>,
    #[inject]
    prism_look: Rc<PrismLook>,
    #[inject]
    system_look: Rc<SystemLook>,
    /// The ViewModel of the look shown: [`PrismLook`] or [`SystemLook`].
    pub look: Signal<Option<ViewModelRef>>,
    pub palette_open: Signal<bool>,
    #[init(TextInput::new("Search commands..."))]
    pub palette_query: Rc<TextInput>,
    pub docker_installed: Signal<bool>,
    /// Whether Docker and which tools the navigation was built with.
    nav: RefCell<(bool, Vec<String>)>,
    tray: RefCell<Option<tray_icon::TrayIcon>>,
    subscriptions: RefCell<Vec<Box<dyn std::any::Any>>>,
}

#[view_model]
impl ShellViewModel {
    #[initialize]
    fn start(&self) {
        match platform::tray() {
            Ok(tray) => {
                platform::restore_on_tray_click();
                *self.tray.borrow_mut() = Some(tray);
            }
            Err(error) => self.app.fail(crate::models::CommandError::settings_failed(
                format!("System tray is unavailable: {error}"),
            )),
        }
        self.apply_tray_setting(&self.app.settings());
        platform::watch_minimize();
        let this = self.__gaf.this().expect("the shell is alive");
        let weak = Rc::downgrade(&this);
        let views: Subscription<String> = self.app.view.subscribe(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.refresh();
            }
        });
        let weak = Rc::downgrade(&this);
        let settings = self.app.settings.subscribe(move |settings| {
            if let Some(shell) = weak.upgrade() {
                shell.apply_tray_setting(&settings);
                shell.apply_theme();
                shell.rebuild_navigation();
            }
        });
        let weak = Rc::downgrade(&this);
        let docker = self.docker_installed.subscribe(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.rebuild_navigation();
            }
        });
        self.nav
            .replace((false, self.app.settings().tools.clone()));
        self.apply_theme();
        *self.subscriptions.borrow_mut() =
            vec![Box::new(views), Box::new(settings), Box::new(docker)];
        let installed = self.docker_installed.clone();
        let app = self.app.clone();
        spawn(async move {
            match background(|| commands::get_docker_availability(None)).await {
                Ok(availability) => {
                    installed.set(availability.installed);
                }
                Err(error) => app.fail(error),
            }
        });
        if !NAV.iter().any(|(id, _, _)| *id == self.app.view.get()) {
            self.app.view.set("dashboard".into());
        }
        self.refresh();
    }
}

impl ShellViewModel {
    fn apply_theme(&self) {
        let (look, zoom) = if self.app.system_theme() {
            (ViewModelRef::from(self.system_look.clone()), SYSTEM_ZOOM)
        } else {
            (ViewModelRef::from(self.prism_look.clone()), 1.)
        };
        UiZoom::set(zoom).expect("a supported zoom");
        if self.look.get().is_none_or(|current| current != look) {
            self.settings_dialog.close();
            self.look.set(Some(look));
        }
    }

    /// Rebuilds the System look when Docker or the enabled tools change, as
    /// its navigation items are fixed once built.
    fn rebuild_navigation(&self) {
        let nav = (
            self.docker_installed.get(),
            self.app.settings().tools.clone(),
        );
        if *self.nav.borrow() == nav {
            return;
        }
        self.nav.replace(nav);
        if !self.app.system_theme() {
            return;
        }
        let look = self.look.clone();
        let system = ViewModelRef::from(self.system_look.clone());
        look.set(None);
        spawn(async move {
            // The old view must be gone before the same ViewModel returns.
            Delay::new(Duration::from_millis(50)).await;
            look.set(Some(system));
        });
    }

    fn apply_tray_setting(&self, settings: &Settings) {
        let available = self.tray.borrow().is_some();
        platform::set_minimize_to_tray(settings.minimize_to_tray && available);
    }

    /// Reloads the screen being shown.
    pub fn refresh(&self) {
        match self.app.view.get().as_str() {
            "ports" => self.ports.refresh(),
            "network" => self.network.refresh(),
            "ssh" => self.ssh.refresh(),
            "startup" => self.startup.refresh(),
            "storage" => self.storage.refresh(),
            "docker" => self.docker.refresh(),
            "console" => self.console.refresh(),
            _ => {}
        }
    }

    pub fn visible_nav(&self) -> Vec<(&'static str, &'static str, &'static str)> {
        let docker = self.docker_installed.get();
        NAV.iter()
            .copied()
            .filter(|(id, _, _)| *id != "docker" || docker)
            .collect()
    }

    pub fn enabled_tools(&self) -> Vec<&'static Tool> {
        let settings = self.app.settings();
        TOOLS
            .iter()
            .filter(|tool| settings.tools.iter().any(|id| id == tool.id))
            .collect()
    }

    pub fn open_tool(&self, id: &'static str) {
        let app = self.app.clone();
        spawn(async move {
            if let Err(error) = background(move || commands::open_native_tool(id.into())).await {
                app.fail(error);
            }
        });
    }

    pub fn palette_items(&self) -> Vec<PaletteItem> {
        let query = self.palette_query.value().trim().to_lowercase();
        let views = self
            .visible_nav()
            .into_iter()
            .map(|(id, label, icon)| PaletteItem {
                label,
                icon,
                target: PaletteTarget::View(id),
            });
        let tools = self.enabled_tools().into_iter().map(|tool| PaletteItem {
            label: tool.label,
            icon: tool.icon,
            target: PaletteTarget::Tool(tool.id),
        });
        views
            .chain(tools)
            .filter(|item| query.is_empty() || item.label.to_lowercase().contains(&query))
            .collect()
    }

    pub fn run_palette_item(&self, item: PaletteItem) {
        self.palette_open.set(false);
        match item.target {
            PaletteTarget::View(id) => self.app.navigate(id),
            PaletteTarget::Tool(id) => self.open_tool(id),
        }
    }

    /// Saves an image of the window, which only Windows debug builds support.
    pub fn capture_screenshot(&self) {
        #[cfg(windows)]
        if let Some(window) = platform::main_window() {
            match commands::capture_app_screenshot(window, Some(self.app.view.get())) {
                Ok(path) => self.app.notify(format!("Screenshot saved: {path}")),
                Err(error) => self.app.fail(error),
            }
        }
    }

    pub fn close_overlays(&self) {
        self.palette_open.set(false);
        self.settings_dialog.close();
        self.app.confirm.set(None);
        self.app.menu.set(None);
    }
}
