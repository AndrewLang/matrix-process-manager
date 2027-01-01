use super::common::*;
use super::*;
use crate::ui::theme::*;
use gpui_component::input::{InputEvent, InputState};

const PORT_COLUMNS: [GridColumn; 7] = [
    GridColumn { label: "Port", width: 92., min: 80., right: false },
    GridColumn { label: "Protocol", width: 96., min: 82., right: false },
    GridColumn { label: "Local Address", width: 170., min: 128., right: false },
    GridColumn { label: "Remote", width: 190., min: 132., right: false },
    GridColumn { label: "State", width: 122., min: 92., right: false },
    GridColumn { label: "App", width: 190., min: 130., right: false },
    GridColumn { label: "PID", width: 88., min: 72., right: true },
];

const NETWORK_COLUMNS: [GridColumn; 6] = [
    GridColumn { label: "IP Address", width: 160., min: 120., right: false },
    GridColumn { label: "Host", width: 180., min: 120., right: false },
    GridColumn { label: "MAC Address", width: 180., min: 130., right: false },
    GridColumn { label: "Interface", width: 190., min: 130., right: false },
    GridColumn { label: "State", width: 120., min: 90., right: false },
    GridColumn { label: "Source", width: 150., min: 110., right: false },
];

const SSH_COLUMNS: [GridColumn; 5] = [
    GridColumn { label: "Name", width: 190., min: 130., right: false },
    GridColumn { label: "Type", width: 120., min: 90., right: false },
    GridColumn { label: "Comment", width: 220., min: 140., right: false },
    GridColumn { label: "Fingerprint", width: 360., min: 220., right: false },
    GridColumn { label: "Status", width: 120., min: 96., right: false },
];

pub struct PortsState {
    pub scan: Option<PortScan>,
    pub loading: bool,
    pub error: String,
    pub query: Entity<InputState>,
    pub text: String,
    pub protocol: usize,
    pub state: usize,
    pub grid: Grid,
}

pub struct NetworkState {
    pub scan: Option<NetworkDeviceScan>,
    pub loading: bool,
    pub error: String,
    pub query: Entity<InputState>,
    pub text: String,
    pub filter: usize,
    pub grid: Grid,
}

pub struct SshState {
    pub keys: Vec<SshKeyInfo>,
    pub loading: bool,
    pub generating: bool,
    pub error: String,
    pub file_name: Entity<InputState>,
    pub comment: Entity<InputState>,
    pub key_type: usize,
    pub grid: Grid,
}

impl PortsState {
    pub fn new(window: &mut Window, cx: &mut Context<Prism>) -> Self {
        Self {
            scan: None,
            loading: false,
            error: String::new(),
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Search port, process, PID, address...")),
            protocol: 0,
            text: String::new(),
            state: 0,
            grid: Grid::new(&PORT_COLUMNS),
        }
    }
}

impl NetworkState {
    pub fn new(window: &mut Window, cx: &mut Context<Prism>) -> Self {
        Self {
            scan: None,
            loading: false,
            error: String::new(),
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Search IP, host, MAC, interface...")),
            filter: 0,
            text: String::new(),
            grid: Grid::new(&NETWORK_COLUMNS),
        }
    }
}

impl SshState {
    pub fn new(window: &mut Window, cx: &mut Context<Prism>) -> Self {
        Self {
            keys: vec![],
            loading: false,
            generating: false,
            error: String::new(),
            file_name: cx.new(|cx| InputState::new(window, cx).default_value("id_ed25519_workstation")),
            comment: cx.new(|cx| InputState::new(window, cx).default_value("prism@local")),
            key_type: 0,
            grid: Grid::new(&SSH_COLUMNS),
        }
    }
}

pub fn subscribe_query(
    input: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<Prism>,
    store: fn(&mut Prism, String),
) -> Subscription {
    cx.subscribe_in(input, window, move |this, input, event: &InputEvent, _, cx| {
        if matches!(event, InputEvent::Change) {
            store(this, input.read(cx).value().to_string());
            cx.notify();
        }
    })
}

pub fn store_ports_query(this: &mut Prism, text: String) {
    this.ports.text = text;
    this.rebuild_ports();
}

pub fn store_network_query(this: &mut Prism, text: String) {
    this.network.text = text;
    this.rebuild_network();
}

fn is_listening(port: &PortUsage) -> bool {
    matches!(port.state.to_lowercase().as_str(), "listen" | "listening" | "open")
}

fn remote_endpoint(port: &PortUsage) -> String {
    match (&port.remote_address, port.remote_port) {
        (Some(address), Some(remote)) if remote != 0 && address != "0.0.0.0" && address != "::" => {
            format!("{address}:{remote}")
        }
        _ => "-".into(),
    }
}

fn endpoint(port: &PortUsage) -> String {
    format!("{}:{}", port.local_address, port.local_port)
}

fn scanned_at(value: Option<&str>) -> String {
    value
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .map(|seconds| locale_time(seconds, false))
        .unwrap_or_else(|| "Not scanned".into())
}

impl Prism {
    pub(super) fn rebuild_ports(&mut self) {
        let query = self.ports.text.to_lowercase();
        let rows = self
            .ports
            .scan
            .iter()
            .flat_map(|scan| scan.ports.iter())
            .filter(|port| match self.ports.protocol {
                1 => port.protocol.eq_ignore_ascii_case("tcp"),
                2 => port.protocol.eq_ignore_ascii_case("udp"),
                _ => true,
            })
            .filter(|port| match self.ports.state {
                1 => is_listening(port),
                2 => port.state.eq_ignore_ascii_case("established"),
                _ => true,
            })
            .filter(|port| {
                query.is_empty()
                    || [
                        port.protocol.clone(),
                        port.local_address.clone(),
                        port.local_port.to_string(),
                        port.remote_address.clone().unwrap_or_default(),
                        port.remote_port.map(|p| p.to_string()).unwrap_or_default(),
                        port.state.clone(),
                        port.pid.map(|p| p.to_string()).unwrap_or_default(),
                        port.process_name.clone(),
                        port.process_path.clone().unwrap_or_default(),
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query))
            })
            .map(|port| GridRow {
                key: super::port_key(port),
                cells: vec![
                    GridCell::mono(port.local_port.to_string(), Some(0xe6f0fa)),
                    GridCell::text(port.protocol.clone()),
                    GridCell::mono(port.local_address.clone(), None),
                    GridCell::mono(remote_endpoint(port), Some(MUTED)),
                    GridCell::text(port.state.clone()),
                    GridCell::text(port.process_name.clone()),
                    GridCell::mono(port.pid.map(|p| p.to_string()).unwrap_or_default(), Some(MUTED)),
                ],
            })
            .collect();
        self.ports.grid.set_rows(rows);
    }

    pub(super) fn load_ports(&mut self, cx: &mut Context<Self>) {
        if self.ports.loading {
            return;
        }
        self.ports.loading = true;
        self.ports.error.clear();
        self.message.clear();
        self.job_result(cx, |_| commands::get_port_scan(), |this, result, _| {
            this.ports.loading = false;
            match result {
                Ok(scan) => {
                    this.ports.scan = Some(scan);
                    this.rebuild_ports();
                }
                Err(error) => this.ports.error = error.message,
            }
        });
    }

    fn selected_port(&self) -> Option<PortUsage> {
        let key = &self.ports.grid.selected;
        self.ports
            .scan
            .as_ref()?
            .ports
            .iter()
            .find(|port| &super::port_key(port) == key)
            .cloned()
    }

    pub(super) fn render_ports(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        let ports: &[PortUsage] = self.ports.scan.as_ref().map(|s| s.ports.as_slice()).unwrap_or(&[]);
        let listening = ports.iter().filter(|p| is_listening(p)).count();
        let established = ports.iter().filter(|p| p.state.eq_ignore_ascii_case("established")).count();
        let apps: HashSet<String> = ports
            .iter()
            .map(|p| format!("{}:{}", p.pid.map(|v| v.to_string()).unwrap_or_else(|| "none".into()), p.process_name))
            .collect();
        let public = ports.iter().filter(|p| p.local_address == "All interfaces").count();
        let stats = vec![
            stat_card("Used Ports", ports.len().to_string(), 0xe6f0fa, format!("Last scan {}", scanned_at(self.ports.scan.as_ref().map(|s| s.scanned_at.as_str()))), 24.),
            stat_card("Listening/Open", listening.to_string(), GREEN, "Local services and UDP endpoints".into(), 24.),
            stat_card("Established", established.to_string(), BLUE, "Active TCP connections".into(), 24.),
            stat_card("Public Bindings", public.to_string(), ORANGE, format!("{} owning apps", apps.len()), 24.),
        ];
        let loading = self.ports.loading;
        let refresh = refresh_button("ports-refresh", loading, "Scanning").on_click(cx.listener(|this, _, _, cx| {
            this.load_ports(cx);
            cx.notify();
        }));
        let protocol = self.select("ports-protocol", ["All protocols", "TCP", "UDP"][self.ports.protocol], &["All protocols", "TCP", "UDP"], 32., cx, |this, index, cx| {
            this.ports.protocol = index;
            this.menu = None;
            this.rebuild_ports();
            cx.notify();
        });
        let state = self.select(
            "ports-state",
            ["All states", "Listening/Open", "Established"][self.ports.state],
            &["All states", "Listening/Open", "Established"],
            32.,
            cx,
            |this, index, cx| {
                this.ports.state = index;
                this.menu = None;
                this.rebuild_ports();
                cx.notify();
            },
        );
        let top = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(filter_input(&self.ports.query, None, 32.))
                    .child(protocol)
                    .child(state),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(rgb(MUTED))
                    .when(loading, |row| row.child(spinner("ports-status-spinner", 12., 0x2d9cff)).child("Scanning ports..."))
                    .when(!loading, |row| row.child(format!("{} matching ports", self.ports.grid.rows.len()))),
            );
        let grid = self.render_grid(GridId::Ports, loading, "Scanning ports...", "No ports matched.", cx);
        let aside = match self.selected_port() {
            Some(port) => {
                let copy_text = endpoint(&port);
                let tcp = port.protocol == "TCP";
                let url = format!("http://localhost:{}", port.local_port);
                let location = port.process_path.clone();
                let location_enabled = location.is_some();
                let pid = port.pid;
                let name = port.process_name.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(summary_box("Endpoint", endpoint(&port), format!("{} / {}", port.protocol, port.state), 18.))
                    .child(details_list(
                        86.,
                        vec![
                            ("App", port.process_name.clone(), false),
                            ("PID", port.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".into()), false),
                            ("Remote", remote_endpoint(&port), true),
                            ("Path", port.process_path.clone().unwrap_or_else(|| "Unavailable".into()), false),
                        ],
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(aside_button("port-copy", "copy", "Copy endpoint", true, false).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                                    this.message = "Endpoint copied.".into();
                                    cx.notify();
                                }),
                            ))
                            .child(aside_button("port-open", "box-arrow-up-right", "Open localhost URL", tcp, false).on_click(
                                move |_, _, cx| {
                                    if tcp {
                                        cx.open_url(&url);
                                    }
                                },
                            ))
                            .child(aside_button("port-location", "folder2-open", "Open app location", location_enabled, false).on_click(
                                move |_, _, cx| {
                                    if let Some(path) = &location {
                                        cx.reveal_path(std::path::Path::new(path));
                                    }
                                },
                            ))
                            .child(
                                aside_button("port-end", "x-octagon", "End process", pid.is_some() && !loading, true).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(pid) = pid {
                                            this.kill_then_rescan(pid, &name, cx);
                                        }
                                    }),
                                ),
                            ),
                    )
            }
            None => div().child(empty_hint("Select a port.")),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .px(px(10.))
            .py(px(12.))
            .child(page_header(
                "Ports",
                "Used local ports and the apps that own them",
                &self.message,
                &self.ports.error,
                refresh,
                stats,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(10.))
                    .child(list_card(top, grid))
                    .child(aside_card(330., "Port Actions", "Inspect and act on the selected endpoint.", aside)),
            )
            .into_any_element()
    }

    fn kill_then_rescan(&mut self, pid: u32, name: &str, cx: &mut Context<Self>) {
        let name = name.to_string();
        self.ports.loading = true;
        self.job_result(cx, move |_| commands::terminate_process(pid), move |this, result, cx| {
            this.ports.loading = false;
            match result {
                Ok(()) => {
                    this.message = format!("{name} ended.");
                    this.load_ports(cx);
                }
                Err(error) => this.ports.error = error.message,
            }
        });
    }

    pub(super) fn rebuild_network(&mut self) {
        let query = self.network.text.to_lowercase();
        let rows = self
            .network
            .scan
            .iter()
            .flat_map(|scan| scan.devices.iter())
            .filter(|device| match self.network.filter {
                1 => device.reachable,
                2 => device.source == "Local adapter",
                _ => true,
            })
            .filter(|device| {
                query.is_empty()
                    || [
                        device.ip_address.clone(),
                        device.mac_address.clone().unwrap_or_default(),
                        device.hostname.clone().unwrap_or_default(),
                        device.interface_name.clone(),
                        device.state.clone(),
                        device.source.clone(),
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query))
            })
            .map(|device| GridRow {
                key: device.ip_address.clone(),
                cells: vec![
                    GridCell::mono(device.ip_address.clone(), Some(0xe6f0fa)),
                    GridCell::text(device.hostname.clone().unwrap_or_default()),
                    GridCell::mono(device.mac_address.clone().unwrap_or_default(), Some(MUTED)),
                    GridCell::text(device.interface_name.clone()),
                    GridCell {
                        text: device.state.clone(),
                        icon: Some(if device.reachable { ("circle-fill", 0x00b8a9) } else { ("circle", 0x7ea1bb) }),
                        ..Default::default()
                    },
                    GridCell::text(device.source.clone()),
                ],
            })
            .collect();
        self.network.grid.set_rows(rows);
    }

    pub(super) fn load_network(&mut self, cx: &mut Context<Self>) {
        if self.network.loading {
            return;
        }
        self.network.loading = true;
        self.network.error.clear();
        self.message.clear();
        self.job_result(cx, |_| commands::get_network_device_scan(), |this, result, _| {
            this.network.loading = false;
            match result {
                Ok(scan) => {
                    this.message = format!("{} network devices found.", scan.devices.len());
                    this.network.scan = Some(scan);
                    this.rebuild_network();
                }
                Err(error) => this.network.error = error.message,
            }
        });
    }

    pub(super) fn render_network(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        let devices: &[NetworkDevice] = self.network.scan.as_ref().map(|s| s.devices.as_slice()).unwrap_or(&[]);
        let reachable = devices.iter().filter(|d| d.reachable).count();
        let macs = devices.iter().filter(|d| d.mac_address.is_some()).count();
        let local = devices.iter().filter(|d| d.source == "Local adapter").count();
        let networks = self.network.scan.as_ref().map(|s| s.network_count).unwrap_or(0);
        let stats = vec![
            stat_card("Devices", devices.len().to_string(), 0xe6f0fa, format!("Last scan {}", scanned_at(self.network.scan.as_ref().map(|s| s.scanned_at.as_str()))), 24.),
            stat_card("Reachable", reachable.to_string(), GREEN, "Answered ping sweep".into(), 24.),
            stat_card("Known MACs", macs.to_string(), BLUE, "From neighbor cache".into(), 24.),
            stat_card("Networks", networks.to_string(), ORANGE, format!("{local} local adapters"), 24.),
        ];
        let loading = self.network.loading;
        let refresh = refresh_button("network-refresh", loading, "Scanning").on_click(cx.listener(|this, _, _, cx| {
            this.load_network(cx);
            cx.notify();
        }));
        let options = ["All devices", "Reachable", "Local adapters"];
        let filter = self.select("network-filter", options[self.network.filter], &options, 32., cx, |this, index, cx| {
            this.network.filter = index;
            this.menu = None;
            this.rebuild_network();
            cx.notify();
        });
        let top = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(filter_input(&self.network.query, None, 32.))
                    .child(filter),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(rgb(MUTED))
                    .when(loading, |row| row.child(spinner("network-status-spinner", 12., 0x2d9cff)).child("Scanning network devices..."))
                    .when(!loading, |row| row.child(format!("{} matching devices", self.network.grid.rows.len()))),
            );
        let grid = self.render_grid(GridId::Network, loading, "Scanning network devices...", "No network devices matched.", cx);
        let selected = self
            .network
            .scan
            .as_ref()
            .and_then(|scan| scan.devices.iter().find(|d| d.ip_address == self.network.grid.selected))
            .cloned();
        let aside = match selected {
            Some(device) => {
                let address = device.ip_address.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(summary_box(
                        "Address",
                        device.ip_address.clone(),
                        device.hostname.clone().unwrap_or_else(|| "Unknown host".into()),
                        18.,
                    ))
                    .child(details_list(
                        86.,
                        vec![
                            ("MAC", device.mac_address.clone().unwrap_or_else(|| "Unavailable".into()), true),
                            ("Interface", if device.interface_name.is_empty() { "-".into() } else { device.interface_name.clone() }, false),
                            ("State", device.state.clone(), false),
                            ("Source", device.source.clone(), false),
                        ],
                    ))
                    .child(aside_button("device-copy", "copy", "Copy IP address", true, false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                            this.message = "IP address copied.".into();
                            cx.notify();
                        }),
                    ))
            }
            None => div().child(empty_hint("Select a device.")),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .px(px(10.))
            .py(px(12.))
            .child(page_header(
                "Network Devices",
                "Devices discovered on the current local network",
                &self.message,
                &self.network.error,
                refresh,
                stats,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(10.))
                    .child(list_card(top, grid))
                    .child(aside_card(330., "Device Details", "Inspect the selected network device.", aside)),
            )
            .into_any_element()
    }

    pub(super) fn rebuild_ssh(&mut self) {
        let rows = self
            .ssh
            .keys
            .iter()
            .map(|key| GridRow {
                key: key.name.clone(),
                cells: vec![
                    GridCell::mono(key.name.clone(), Some(0xe6f0fa)),
                    GridCell::text(key.key_type.clone()),
                    GridCell::text(key.comment.clone().unwrap_or_default()),
                    GridCell::mono(key.fingerprint.clone().unwrap_or_default(), Some(MUTED)),
                    GridCell::text(if key.has_private_key { "Pair" } else { "Public only" }),
                ],
            })
            .collect();
        self.ssh.grid.set_rows(rows);
    }

    pub(super) fn load_ssh(&mut self, cx: &mut Context<Self>) {
        self.ssh.loading = true;
        self.ssh.error.clear();
        self.job_result(cx, |_| commands::list_ssh_keys(), |this, result, _| {
            this.ssh.loading = false;
            match result {
                Ok(keys) => {
                    this.ssh.keys = keys;
                    this.rebuild_ssh();
                }
                Err(error) => this.ssh.error = error.message,
            }
        });
    }

    fn generate_ssh(&mut self, cx: &mut Context<Self>) {
        let request = SshKeyGenerationRequest {
            file_name: self.ssh.file_name.read(cx).value().trim().into(),
            key_type: if self.ssh.key_type == 0 { "ed25519" } else { "rsa" }.into(),
            comment: self.ssh.comment.read(cx).value().trim().into(),
        };
        if request.file_name.is_empty() || request.comment.is_empty() {
            self.ssh.error = "File name and comment are required.".into();
            return;
        }
        self.ssh.generating = true;
        self.ssh.error.clear();
        self.message.clear();
        self.job_result(cx, move |_| commands::generate_ssh_key(request), |this, result, cx| {
            this.ssh.generating = false;
            match result {
                Ok(key) => {
                    this.message = format!("{} generated.", key.name);
                    this.ssh.grid.selected = key.name;
                    this.load_ssh(cx);
                }
                Err(error) => this.ssh.error = error.message,
            }
        });
    }

    pub(super) fn render_ssh(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        let keys = &self.ssh.keys;
        let pairs = keys.iter().filter(|k| k.has_private_key).count();
        let stats = vec![
            stat_card("Public Keys", keys.len().to_string(), 0xe6f0fa, "From your .ssh folder".into(), 24.),
            stat_card("Private Pairs", pairs.to_string(), GREEN, "Public and private key present".into(), 24.),
            stat_card("Public Only", (keys.len() - pairs).to_string(), ORANGE, "Missing private key beside .pub".into(), 24.),
        ];
        let loading = self.ssh.loading;
        let refresh = refresh_button("ssh-refresh", loading, "Loading").on_click(cx.listener(|this, _, _, cx| {
            this.load_ssh(cx);
            cx.notify();
        }));
        let top = div()
            .p(px(12.))
            .child(heading("Key List"))
            .child(div().text_color(rgb(MUTED)).child("Public keys found in your SSH directory."));
        let grid = self.render_grid(GridId::Ssh, loading, "Loading SSH keys...", "No public SSH keys found.", cx);
        let generating = self.ssh.generating;
        let key_type = self.select(
            "ssh-key-type",
            ["ed25519", "rsa 4096"][self.ssh.key_type],
            &["ed25519", "rsa 4096"],
            32.,
            cx,
            |this, index, cx| {
                this.ssh.key_type = index;
                this.menu = None;
                cx.notify();
            },
        );
        let label = |text: &'static str| div().text_color(rgb(MUTED)).child(text);
        let selected = self.ssh.keys.iter().find(|k| k.name == self.ssh.grid.selected).cloned();
        let selected_view = match selected {
            Some(key) => {
                let public_key = key.public_key.clone();
                let location = key.private_key_path.clone().unwrap_or_else(|| key.public_key_path.clone());
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(summary_box(
                        "Selected Key",
                        key.name.clone(),
                        format!(
                            "Modified {}",
                            key.modified_at
                                .as_deref()
                                .and_then(|v| v.parse::<u64>().ok())
                                .filter(|v| *v > 0)
                                .map(|v| locale_time(v, true))
                                .unwrap_or_else(|| "Unknown".into())
                        ),
                        18.,
                    ))
                    .child(details_list(
                        82.,
                        vec![
                            ("Type", key.key_type.clone(), false),
                            ("Comment", key.comment.clone().unwrap_or_else(|| "-".into()), false),
                            ("Public", key.public_key_path.clone(), false),
                            ("Private", key.private_key_path.clone().unwrap_or_else(|| "Unavailable".into()), false),
                        ],
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(aside_button("ssh-copy", "copy", "Copy public key", true, false).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(public_key.clone()));
                                    this.message = "Public key copied.".into();
                                    cx.notify();
                                }),
                            ))
                            .child(aside_button("ssh-location", "folder2-open", "Open key location", true, false).on_click(
                                move |_, _, cx| cx.reveal_path(std::path::Path::new(&location)),
                            )),
                    )
            }
            None => empty_hint("Select or generate a key.").h(px(200.)),
        };
        let aside = card()
            .flex_none()
            .w(px(360.))
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .p(px(12.))
                    .border_b_1()
                    .border_color(border())
                    .child(heading("Generate Key"))
                    .child(div().text_color(rgb(MUTED)).child("Creates a key pair in your .ssh folder.")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(12.))
                    .border_b_1()
                    .border_color(border())
                    .child(div().flex().flex_col().gap(px(6.)).child(label("File name")).child(form_input(&self.ssh.file_name)))
                    .child(div().flex().flex_col().gap(px(6.)).child(label("Key type")).child(div().child(key_type)))
                    .child(div().flex().flex_col().gap(px(6.)).child(label("Comment")).child(form_input(&self.ssh.comment)))
                    .child(
                        primary_button("ssh-generate", Some("plus-lg"), if generating { "Generating" } else { "Generate key" })
                            .h(px(32.))
                            .rounded(px(6.))
                            .when(generating, |button| button.opacity(0.55).cursor_default())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.ssh.generating {
                                    this.generate_ssh(cx);
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(div().id("ssh-selected").flex_1().min_h_0().overflow_y_scroll().p(px(12.)).child(selected_view));
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .px(px(10.))
            .py(px(12.))
            .child(page_header(
                "SSH Keys",
                "List keys, generate new keys, and copy public keys",
                &self.message,
                &self.ssh.error,
                refresh,
                stats,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(10.))
                    .child(list_card(top, grid))
                    .child(aside),
            )
            .into_any_element()
    }
}
