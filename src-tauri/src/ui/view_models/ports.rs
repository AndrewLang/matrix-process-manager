use super::AppViewModel;
use crate::{
    commands,
    models::{PortScan, PortUsage},
    ui::{
        kit::TextInput,
        mvvm::{background, spawn, Shared},
        platform,
    },
};
use gaf::{view_model, Signal, Subscription};
use std::{cell::RefCell, cmp::Ordering, collections::HashSet, rc::Rc};

/// A data grid row: the text of each column, which is also what it sorts by.
#[derive(Clone)]
pub struct GridRow {
    pub key: String,
    pub cells: Vec<String>,
    /// Whether a network device answered, for its state icon.
    pub online: bool,
}

/// The sorting, selection and column widths of a data grid.
pub struct GridState {
    /// Widths of resized columns; empty until one is dragged.
    pub widths: Signal<Vec<f32>>,
    /// The sorted column and whether it is descending.
    pub sort: Signal<Option<(usize, bool)>>,
    pub rows: Signal<Shared<Vec<GridRow>>>,
    pub selected: Signal<String>,
}

impl Default for GridState {
    fn default() -> Self {
        Self {
            widths: Signal::default(),
            sort: Signal::new(Some((0, false))),
            rows: Signal::default(),
            selected: Signal::default(),
        }
    }
}

impl GridState {
    /// Replaces the rows, selecting the first if the selection is gone.
    pub fn set_rows(&self, mut rows: Vec<GridRow>) {
        self.sort_rows(&mut rows);
        let selected = self.selected.get();
        if !rows.iter().any(|row| row.key == selected) {
            self.selected
                .set(rows.first().map(|row| row.key.clone()).unwrap_or_default());
        }
        self.rows.set(Shared::new(rows));
    }

    /// Cycles `column` through ascending, descending and unsorted.
    pub fn toggle_sort(&self, column: usize) {
        self.sort.set(match self.sort.get() {
            Some((current, false)) if current == column => Some((column, true)),
            Some((current, true)) if current == column => None,
            _ => Some((column, false)),
        });
        let mut rows = self.rows.get().to_vec();
        self.sort_rows(&mut rows);
        self.rows.set(Shared::new(rows));
    }

    fn sort_rows(&self, rows: &mut [GridRow]) {
        let Some((column, descending)) = self.sort.get() else {
            return;
        };
        rows.sort_by(|a, b| {
            let (left, right) = (&a.cells[column], &b.cells[column]);
            let order = match (left.parse::<f64>(), right.parse::<f64>()) {
                (Ok(l), Ok(r)) => l.partial_cmp(&r).unwrap_or(Ordering::Equal),
                _ => left.to_lowercase().cmp(&right.to_lowercase()),
            };
            if descending {
                order.reverse()
            } else {
                order
            }
        });
    }
}

#[derive(Default)]
pub struct PortSummary {
    pub listening: usize,
    pub established: usize,
    pub apps: usize,
    pub public: usize,
}

fn port_key(port: &PortUsage) -> String {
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

fn is_listening(port: &PortUsage) -> bool {
    matches!(
        port.state.to_lowercase().as_str(),
        "listen" | "listening" | "open"
    )
}

#[view_model]
pub struct PortsViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    pub scan: Signal<Option<Shared<PortScan>>>,
    pub loading: Signal<bool>,
    pub error: Signal<String>,
    #[init(TextInput::new("Search port, process, PID, address..."))]
    pub query: Rc<TextInput>,
    /// All, TCP or UDP.
    pub protocol: Signal<usize>,
    /// All, listening or established.
    pub state: Signal<usize>,
    pub grid: Rc<GridState>,
    subscription: RefCell<Option<Subscription<String>>>,
}

#[view_model]
impl PortsViewModel {
    #[initialize]
    fn start(&self) {
        let this = self.__gaf.this().expect("the view model is alive");
        let weak = Rc::downgrade(&this);
        let subscription = self.query.text().subscribe(move |_| {
            if let Some(vm) = weak.upgrade() {
                vm.rebuild();
            }
        });
        *self.subscription.borrow_mut() = Some(subscription);
    }
}

impl PortsViewModel {
    pub fn refresh(self: &Rc<Self>) {
        self.app.message.set(String::new());
        self.load();
    }

    pub fn load(self: &Rc<Self>) {
        if self.loading.get() {
            return;
        }
        self.loading.set(true);
        self.error.set(String::new());
        self.app.message.set(String::new());
        let vm = self.clone();
        spawn(async move {
            let result = background(commands::get_port_scan).await;
            vm.loading.set(false);
            match result {
                Ok(scan) => {
                    vm.scan.set(Some(Shared::new(scan)));
                    vm.rebuild();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    pub fn set_protocol(&self, index: usize) {
        self.protocol.set(index);
        self.rebuild();
    }

    pub fn set_state(&self, index: usize) {
        self.state.set(index);
        self.rebuild();
    }

    pub fn select(&self, key: String) {
        self.grid.selected.set(key);
        self.app.message.set(String::new());
    }

    pub fn selected_port(&self) -> Option<PortUsage> {
        let key = self.grid.selected.get();
        self.scan
            .get()?
            .ports
            .iter()
            .find(|port| port_key(port) == key)
            .cloned()
    }

    pub fn summary(&self) -> PortSummary {
        let Some(scan) = self.scan.get() else {
            return PortSummary::default();
        };
        let apps: HashSet<(Option<u32>, &str)> = scan
            .ports
            .iter()
            .map(|p| (p.pid, p.process_name.as_str()))
            .collect();
        PortSummary {
            listening: scan.ports.iter().filter(|p| is_listening(p)).count(),
            established: scan
                .ports
                .iter()
                .filter(|p| p.state.eq_ignore_ascii_case("established"))
                .count(),
            apps: apps.len(),
            public: scan
                .ports
                .iter()
                .filter(|p| p.local_address == "All interfaces")
                .count(),
        }
    }

    pub fn endpoint(port: &PortUsage) -> String {
        format!("{}:{}", port.local_address, port.local_port)
    }

    pub fn remote_endpoint(port: &PortUsage) -> String {
        match (&port.remote_address, port.remote_port) {
            (Some(address), Some(remote))
                if remote != 0 && address != "0.0.0.0" && address != "::" =>
            {
                format!("{address}:{remote}")
            }
            _ => "-".into(),
        }
    }

    pub fn copy_endpoint(&self, port: &PortUsage) {
        platform::write_clipboard(&Self::endpoint(port));
        self.app.message.set("Endpoint copied.".into());
    }

    pub fn end_process(self: &Rc<Self>, pid: u32, name: String) {
        self.loading.set(true);
        let vm = self.clone();
        spawn(async move {
            let result = background(move || commands::terminate_process(pid)).await;
            vm.loading.set(false);
            match result {
                Ok(()) => {
                    vm.app.message.set(format!("{name} ended."));
                    vm.load();
                }
                Err(error) => {
                    vm.error.set(error.message);
                }
            }
        });
    }

    fn rebuild(&self) {
        let query = self.query.value().to_lowercase();
        let (protocol, state) = (self.protocol.get(), self.state.get());
        let rows = self
            .scan
            .get()
            .iter()
            .flat_map(|scan| scan.ports.iter())
            .filter(|port| match protocol {
                1 => port.protocol.eq_ignore_ascii_case("tcp"),
                2 => port.protocol.eq_ignore_ascii_case("udp"),
                _ => true,
            })
            .filter(|port| match state {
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
                key: port_key(port),
                cells: vec![
                    port.local_port.to_string(),
                    port.protocol.clone(),
                    port.local_address.clone(),
                    Self::remote_endpoint(port),
                    port.state.clone(),
                    port.process_name.clone(),
                    port.pid.map(|p| p.to_string()).unwrap_or_default(),
                ],
                online: false,
            })
            .collect();
        self.grid.set_rows(rows);
    }
}
