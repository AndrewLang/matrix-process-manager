mod common;
mod console;
mod dashboard;
mod docker;
mod performance;
mod processes;
mod scans;
mod settings_dialog;
mod shell;
mod startup;
mod storage;
mod system;

use super::fmt;
use super::settings::Settings;
use crate::models::*;
use crate::{commands, AppState};
use base64::Engine;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};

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

pub const TOOLS: [Tool; 6] = [
    Tool { id: "taskManager", label: if cfg!(target_os = "macos") { "Activity Monitor" } else { "Task Manager" }, icon: "window-stack" },
    Tool { id: "systemSettings", label: if cfg!(target_os = "macos") { "System Settings" } else { "System Setting" }, icon: "sliders" },
    Tool { id: "diskManager", label: if cfg!(target_os = "macos") { "Disk Utility" } else { "Disk Manager" }, icon: "device-hdd" },
    Tool { id: "terminal", label: "Terminal", icon: "terminal" },
    Tool { id: "envVariables", label: if cfg!(target_os = "macos") { "Environment" } else { "Env Variables" }, icon: "braces" },
    Tool { id: "snippingTool", label: if cfg!(target_os = "macos") { "Screenshot" } else { "Snipping Tool" }, icon: "scissors" },
];

#[derive(Clone)]
pub enum ConfirmAction {
    Kill(u32),
    CleanTargets,
    CleanInsight(String),
    RemoveContainer(String),
    RemoveImage(String),
}

pub struct Confirm {
    pub heading: &'static str,
    pub title: String,
    pub message: String,
    pub detail: Option<String>,
    pub label: String,
    pub icon: &'static str,
    pub color: u32,
    pub action: ConfirmAction,
}

pub struct AdapterSample {
    pub gpus: Vec<GpuAdapterUsage>,
    pub disks: Vec<DiskDriveUsage>,
    pub networks: Vec<NetworkAdapterUsage>,
}

pub struct Prism {
    backend: Arc<AppState>,
    settings: Settings,
    snapshot: Option<ProcessSnapshot>,
    history: VecDeque<[f32; 5]>,
    adapter_history: VecDeque<AdapterSample>,
    busy: usize,
    error: Option<String>,
    notice: Option<String>,
    filter_text: String,
    search: Entity<InputState>,
    palette_open: bool,
    palette_query: Entity<InputState>,
    settings_open: bool,
    confirm: Option<Confirm>,
    docker_installed: bool,
    resizing_sidebar: bool,
    icons: HashMap<String, Arc<Image>>,
    focus: FocusHandle,
    processes: processes::State,
    dashboard: dashboard::State,
    performance: performance::State,
    ports: scans::PortsState,
    network: scans::NetworkState,
    ssh: scans::SshState,
    startup: startup::State,
    storage: storage::State,
    docker: docker::State,
    console: console::State,
    settings_dialog: settings_dialog::State,
    docker_logs_text: String,
    pending_command: Option<String>,
    message: String,
    menu: Option<&'static str>,
    _tray: Option<tray_icon::TrayIcon>,
    _subscriptions: Vec<Subscription>,
}

impl Prism {
    pub fn new(
        backend: Arc<AppState>,
        mut settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if !NAV.iter().any(|(id, _, _)| *id == settings.active_view) {
            settings.active_view = "dashboard".into();
        }
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search processes, PID, publisher..."));
        let palette_query = cx.new(|cx| InputState::new(window, cx).placeholder("Search commands..."));
        let processes = processes::State::new(window, cx);
        let ports = scans::PortsState::new(window, cx);
        let network = scans::NetworkState::new(window, cx);
        let ssh = scans::SshState::new(window, cx);
        let startup = startup::State::new(window, cx);
        let docker = docker::State::new(window, cx);
        let settings_dialog = settings_dialog::State::new(&settings);
        let console = console::State::new(&settings, window, cx);
        let mut subscriptions = vec![
            scans::subscribe_query(&ports.query, window, cx, scans::store_ports_query),
            scans::subscribe_query(&network.query, window, cx, scans::store_network_query),
            scans::subscribe_query(&startup.query, window, cx, startup::store_query),
            scans::subscribe_query(&docker.filter, window, cx, docker::store_filter),
            console::subscribe(&console.command, window, cx),
            scans::subscribe_query(&docker.image_filter, window, cx, docker::store_image_filter),
            scans::subscribe_query(&docker.registry_filter, window, cx, docker::store_registry_filter),
        ];
        subscriptions.push(cx.subscribe_in(&search, window, |this, input, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                let text = input.read(cx).value().to_string();
                this.set_filter(text, Some(input.clone()), window, cx);
            }
        }));
        subscriptions.push(cx.subscribe_in(
            &processes.filter,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.set_filter(text, Some(input.clone()), window, cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &palette_query,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    if let Some(item) = this.palette_items(cx).into_iter().next() {
                        this.run_palette_item(item, window, cx);
                    }
                }
                cx.notify();
            },
        ));
        let mut this = Self {
            backend,
            settings,
            snapshot: None,
            history: VecDeque::new(),
            adapter_history: VecDeque::new(),
            busy: 0,
            error: None,
            notice: None,
            filter_text: String::new(),
            search,
            palette_open: false,
            palette_query,
            settings_open: false,
            confirm: None,
            docker_installed: false,
            resizing_sidebar: false,
            icons: HashMap::new(),
            focus: cx.focus_handle(),
            processes,
            dashboard: dashboard::State::default(),
            performance: performance::State::default(),
            ports,
            network,
            ssh,
            startup,
            storage: storage::State::default(),
            docker,
            settings_dialog,
            console,
            docker_logs_text: String::new(),
            pending_command: None,
            message: String::new(),
            menu: None,
            _tray: None,
            _subscriptions: subscriptions,
        };
        this.start_monitor(cx);
        cx.spawn_in(window, async move |view, cx| loop {
            cx.background_executor().timer(Duration::from_millis(60)).await;
            if view
                .update_in(cx, |this, window, cx| {
                    this.receive_output(cx);
                    if this.indexing_due() {
                        this.run_indexing(cx);
                    }
                    while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                        if matches!(event, tray_icon::TrayIconEvent::Click { .. }) {
                            if let Err(error) = super::platform::restore(window, cx) {
                                this.fail(CommandError::settings_failed(error.to_string()));
                            }
                        }
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
        match super::platform::tray() {
            Ok(tray) => this._tray = Some(tray),
            Err(error) => this.fail(CommandError::settings_failed(format!(
                "System tray is unavailable: {error}"
            ))),
        }
        window.focus(&this.focus);
        if this.settings.indexing_schedule != "manual" {
            this.run_indexing(cx);
        }
        this.job(
            cx,
            |_| commands::get_docker_availability(None),
            |this, availability, _| this.docker_installed = availability.installed,
        );
        this.refresh(cx);
        this
    }

    fn start_monitor(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        cx.spawn(async move |view, cx| loop {
            let backend = backend.clone();
            let result = cx
                .background_executor()
                .spawn(async move { commands::get_process_snapshot(&backend) })
                .await;
            let interval = view.update(cx, |this, cx| {
                match result {
                    Ok(snapshot) => this.apply_snapshot(snapshot, cx),
                    Err(error) => this.fail(error),
                }
                cx.notify();
                this.settings.update_interval_ms
            });
            let Ok(mut interval) = interval else { break };
            while interval == 0 {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                match view.update(cx, |this, _| this.settings.update_interval_ms) {
                    Ok(value) => interval = value,
                    Err(_) => return,
                }
            }
            cx.background_executor().timer(Duration::from_millis(interval)).await;
        })
        .detach();
    }

    fn apply_snapshot(&mut self, snapshot: ProcessSnapshot, cx: &mut Context<Self>) {
        self.history.push_back([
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
        self.adapter_history.push_back(AdapterSample {
            gpus: snapshot.gpu_adapters.clone(),
            disks: snapshot.disk_drives.clone(),
            networks: snapshot.network_adapters.clone(),
        });
        if self.history.len() > 60 {
            self.history.pop_front();
            self.adapter_history.pop_front();
        }
        self.snapshot = Some(snapshot);
        self.rebuild(cx);
    }

    fn rebuild(&mut self, _cx: &App) {
        self.decode_icons();
        self.rebuild_processes();
    }

    fn decode_icons(&mut self) {
        let Some(snapshot) = &self.snapshot else { return };
        let seen: HashSet<String> = snapshot
            .processes
            .iter()
            .filter_map(|p| p.info.icon_data_url.clone())
            .collect();
        self.icons.retain(|url, _| seen.contains(url));
        for url in seen {
            if self.icons.contains_key(&url) {
                continue;
            }
            let decoded = url
                .strip_prefix("data:image/png;base64,")
                .ok_or_else(|| "unsupported icon format".to_string())
                .and_then(|encoded| {
                    base64::engine::general_purpose::STANDARD
                        .decode(encoded)
                        .map_err(|error| error.to_string())
                });
            match decoded {
                Ok(bytes) => {
                    self.icons.insert(url, Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                }
                Err(error) => eprintln!("Could not decode application icon: {error}"),
            }
        }
    }

    fn set_filter(
        &mut self,
        text: String,
        source: Option<Entity<InputState>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.filter_text == text {
            return;
        }
        self.filter_text = text.clone();
        for input in [self.search.clone(), self.processes.filter.clone()] {
            if source.as_ref() != Some(&input) {
                input.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
            }
        }
        self.rebuild_processes();
        cx.notify();
    }

    fn fail(&mut self, error: CommandError) {
        eprintln!("{}: {}", error.code, error.message);
        self.error = Some(format!("{}: {}", error.code, error.message));
    }

    fn job<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(Arc<AppState>) -> Result<T, CommandError> + Send + 'static,
        apply: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.busy += 1;
        self.job_result(cx, work, move |this, result, cx| {
            this.busy -= 1;
            match result {
                Ok(value) => apply(this, value, cx),
                Err(error) => this.fail(error),
            }
        });
    }

    fn job_result<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(Arc<AppState>) -> Result<T, CommandError> + Send + 'static,
        apply: impl FnOnce(&mut Self, Result<T, CommandError>, &mut Context<Self>) + 'static,
    ) {
        let state = self.backend.clone();
        let task = cx.background_executor().spawn(async move { work(state) });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                apply(this, result, cx);
                this.rebuild(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn save(&mut self) -> bool {
        if let Err(error) = self.settings.save() {
            self.fail(CommandError::settings_failed(error.to_string()));
            return false;
        }
        true
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.message.clear();
        match self.settings.active_view.as_str() {
            "ports" => self.load_ports(cx),
            "network" => self.load_network(cx),
            "ssh" => self.load_ssh(cx),
            "startup" => self.load_startup(cx),
            "storage" => self.load_storage(cx),
            "docker" => self.load_docker(cx),
            "console" => {
                if self.console.sessions.is_empty() {
                    self.start_terminal(cx);
                }
            }
            _ => {}
        }
    }

    fn navigate(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.active_view = id.into();
        self.palette_open = false;
        window.focus(&self.focus);
        self.save();
        self.refresh(cx);
        cx.notify();
    }

    fn open_tool(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.job(cx, move |_| commands::open_native_tool(id.into()), |_, _, _| {});
    }

    fn kill_process(&mut self, pid: u32, cx: &mut Context<Self>) {
        self.job(
            cx,
            move |_| commands::terminate_process(pid),
            move |this, _, _| {
                this.notice = Some("Process terminated".into());
                if this.processes.selected == Some(pid) {
                    this.processes.selected = None;
                }
            },
        );
    }

    fn request_kill(&mut self, pid: u32, name: &str, cx: &mut Context<Self>) {
        if self.settings.confirm_before_killing_processes {
            self.confirm = Some(Confirm {
                heading: "End process",
                title: format!("End {name}?"),
                message: format!(
                    "This will terminate PID {pid} immediately. Unsaved work in this process may be lost."
                ),
                detail: None,
                label: "End Process".into(),
                icon: "exclamation-triangle",
                color: 0xff4b43,
                action: ConfirmAction::Kill(pid),
            });
        } else {
            self.kill_process(pid, cx);
        }
    }

    fn run_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(confirm) = self.confirm.take() else { return };
        match confirm.action {
            ConfirmAction::Kill(pid) => self.kill_process(pid, cx),
            ConfirmAction::CleanTargets => self.clean_targets(cx),
            ConfirmAction::CleanInsight(id) => self.clean_insight(id, cx),
            ConfirmAction::RemoveContainer(id) => self.remove_container(id, cx),
            ConfirmAction::RemoveImage(id) => self.remove_image(id, cx),
        }
    }

    fn local_ip(&self) -> String {
        let Some(snapshot) = &self.snapshot else {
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
                "virtual", "vmware", "hyper-v", "bluetooth", "loopback", "tunnel", "tap", "vpn",
                "vethernet", "wsl",
            ]
            .iter()
            .any(|pattern| details.contains(pattern));
            (if adapter.ipv4_addresses.iter().any(usable) { 10_000 } else { 0 })
                + traffic
                + (adapter.utilization_percent * 100.).round() as i64
                + if adapter.link_speed_bits_per_sec.unwrap_or(0) > 0 { 1000 } else { 0 }
                + if preferred { 400 } else { 0 }
                - if penalized { 600 } else { 0 }
        };
        let mut adapters: Vec<_> = snapshot.network_adapters.iter().collect();
        adapters.sort_by_key(|adapter| std::cmp::Reverse(priority(adapter)));
        adapters
            .iter()
            .find_map(|adapter| adapter.ipv4_addresses.iter().find(|a| usable(a)).cloned())
            .unwrap_or_else(|| "Unavailable".into())
    }

    fn metric_percents(&self) -> [f32; 5] {
        self.history.back().copied().unwrap_or_default()
    }

    fn metric_details(&self) -> [String; 5] {
        let Some(snapshot) = &self.snapshot else {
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

    fn series(&self, index: usize) -> Vec<f32> {
        self.history.iter().map(|sample| sample[index]).collect()
    }

    fn persist_window(&mut self, window: &Window) {
        let bounds = window.bounds();
        let width: f32 = bounds.size.width.into();
        let height: f32 = bounds.size.height.into();
        let maximized = window.is_maximized();
        let x = f32::from(bounds.origin.x);
        let y = f32::from(bounds.origin.y);
        if width >= 980.
            && height >= 640.
            && (self.settings.window_maximized != maximized
                || !maximized
                    && (self.settings.window_width != width
                        || self.settings.window_height != height
                        || self.settings.window_x != Some(x)
                        || self.settings.window_y != Some(y)))
        {
            if !maximized {
                self.settings.window_width = width;
                self.settings.window_height = height;
                self.settings.window_x = Some(x);
                self.settings.window_y = Some(y);
            }
            self.settings.window_maximized = maximized;
            self.save();
        }
    }
}

pub fn port_key(port: &PortUsage) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        port.protocol,
        port.local_address,
        port.local_port,
        port.remote_address.as_deref().unwrap_or(""),
        port.remote_port.unwrap_or_default(),
        port.pid.unwrap_or_default()
    )
}

impl Render for Prism {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.persist_window(window);
        self.render_shell(window, cx)
    }
}
