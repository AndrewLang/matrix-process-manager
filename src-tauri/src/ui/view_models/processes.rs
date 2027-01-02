use super::{AppViewModel, Confirm, MonitorViewModel};
use crate::{
    commands,
    models::{ProcessInfo, ProcessRow},
    ui::{
        kit::TextInput,
        mvvm::{background, spawn, Shared},
    },
};
use gaf::{view_model, Signal, Subscription};
use std::{
    cell::{Cell, RefCell},
    cmp::Ordering,
    collections::{HashMap, HashSet},
    rc::Rc,
    slice,
};

const VIEW_OPTIONS_MENU: &str = "process-view-options";

/// Same-named processes with their category, ordered by category.
pub type Groups = Vec<(usize, Vec<ProcessRow>)>;

#[view_model]
pub struct ProcessesViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    pub monitor: Rc<MonitorViewModel>,
    /// The title bar's search box, which filters the process list.
    #[init(TextInput::new("Search processes, PID, publisher..."))]
    pub search: Rc<TextInput>,
    /// The page's own filter box, kept equal to `search`.
    #[init(TextInput::new("Filter processes..."))]
    pub filter: Rc<TextInput>,
    pub tab: Signal<usize>,
    /// Same-named processes with their category, ordered by category.
    pub groups: Signal<Shared<Groups>>,
    /// The number of processes each filter tab shows.
    pub counts: Signal<[usize; 5]>,
    pub collapsed: Signal<Shared<HashSet<String>>>,
    pub selected: Signal<Option<u32>>,
    pub details_closed: Signal<bool>,
    /// The sorted column, as in `COLUMNS`, and whether it is descending.
    pub sort: Signal<Option<(usize, bool)>>,
    #[init(Signal::new(ProcessesViewModel::COLUMNS.map(|column| column.1)))]
    pub widths: Signal<[f32; 11]>,
    resize_from: Cell<f32>,
    /// When each process was first seen, so rows keep their places.
    order: RefCell<HashMap<u32, usize>>,
    subscriptions: RefCell<Vec<Subscription<String>>>,
}

#[view_model]
impl ProcessesViewModel {
    #[initialize]
    fn sync_filters(&self) {
        let mirror = |source: &Rc<TextInput>, target: &Rc<TextInput>| {
            let target = target.clone();
            source.text().subscribe(move |value| {
                // Setting an equal value would still move the caret.
                if target.value() != value {
                    target.set_value(value);
                }
            })
        };
        *self.subscriptions.borrow_mut() = vec![
            mirror(&self.search, &self.filter),
            mirror(&self.filter, &self.search),
        ];
    }

    #[effect]
    fn rebuild(&self) {
        let filter = self.search.value().trim().to_lowercase();
        let tab = self.tab.get();
        let Some(snapshot) = self.monitor.snapshot() else {
            self.groups.set(Shared::default());
            return;
        };
        let mut order = self.order.borrow_mut();
        let known: HashSet<u32> = snapshot.processes.iter().map(|row| row.info.pid).collect();
        order.retain(|pid, _| known.contains(pid));
        let mut next = order.values().copied().max().map_or(0, |value| value + 1);
        for row in &snapshot.processes {
            order.entry(row.info.pid).or_insert_with(|| {
                next += 1;
                next - 1
            });
        }
        let mut rows: Vec<&ProcessRow> = snapshot
            .processes
            .iter()
            .filter(|row| {
                filter.is_empty()
                    || row.info.name.to_lowercase().contains(&filter)
                    || row.info.publisher.to_lowercase().contains(&filter)
                    || row.info.pid.to_string().contains(&filter)
                    || row.info.status.to_lowercase().contains(&filter)
                    || row.info.user.to_lowercase().contains(&filter)
            })
            .collect();
        rows.sort_by_key(|row| order.get(&row.info.pid).copied().unwrap_or(usize::MAX));
        let mut counts = [rows.len(), 0, 0, 0, 0];
        for row in &rows {
            counts[Self::category(&row.info)] += 1;
            if is_system_account(&row.info) {
                counts[4] += 1;
            }
        }
        let mut groups: Vec<(usize, Vec<ProcessRow>)> = vec![];
        let mut positions: HashMap<&str, usize> = HashMap::new();
        for row in rows.into_iter().filter(|row| match tab {
            0 => true,
            4 => is_system_account(&row.info),
            tab => Self::category(&row.info) == tab,
        }) {
            let position = *positions.entry(row.info.name.as_str()).or_insert_with(|| {
                groups.push((3, vec![]));
                groups.len() - 1
            });
            let (kind, members) = &mut groups[position];
            *kind = (*kind).min(Self::category(&row.info));
            members.push(row.clone());
        }
        groups.sort_by_key(|(kind, _)| *kind);
        if let Some((column, descending)) = self.sort.get() {
            let order = |a: &[ProcessRow], b: &[ProcessRow]| {
                let order = sort_value(a, column).compare(&sort_value(b, column));
                if descending {
                    order.reverse()
                } else {
                    order
                }
            };
            for (_, members) in &mut groups {
                members.sort_by(|a, b| order(slice::from_ref(a), slice::from_ref(b)));
            }
            groups.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| order(&a.1, &b.1)));
        }
        self.counts.set(counts);
        self.groups.set(Shared::new(groups));
    }
}

impl ProcessesViewModel {
    /// Label, width, minimum width and whether it can be resized.
    pub const COLUMNS: [(&'static str, f32, f32, bool); 11] = [
        ("", 32., 32., false),
        ("Name", 230., 150., true),
        ("Type", 132., 104., true),
        ("CPU", 72., 60., true),
        ("GPU", 72., 60., true),
        ("Memory", 104., 82., true),
        ("Disk", 102., 82., true),
        ("Network", 104., 82., true),
        ("PID", 72., 56., true),
        ("User", 92., 72., true),
        ("", 36., 36., false),
    ];

    /// 1 for an app, 2 for a background process and 3 for a Windows process.
    pub fn category(info: &ProcessInfo) -> usize {
        if info.has_visible_window {
            return 1;
        }
        let name = info.name.to_lowercase();
        let windows = info.publisher.to_lowercase().contains("microsoft")
            || info.path.to_lowercase().contains("\\windows\\");
        if windows
            && [
                "windows", "explorer", "dwm", "shell", "search", "start", "runtime", "system",
                "registry", "font", "spool", "audio", "defender",
            ]
            .iter()
            .any(|pattern| name.contains(pattern))
        {
            3
        } else {
            2
        }
    }

    pub fn group_key(kind: usize, name: &str) -> String {
        format!("{}:{name}", kind - 1)
    }

    pub fn toggle_group(&self, key: &str) {
        let mut collapsed = (*self.collapsed.get()).clone();
        if !collapsed.remove(key) {
            collapsed.insert(key.to_owned());
        }
        self.collapsed.set(Shared::new(collapsed));
    }

    pub fn is_view_options_open(&self) -> bool {
        self.app.is_menu_open(VIEW_OPTIONS_MENU)
    }

    pub fn toggle_view_options(&self) {
        self.app.toggle_menu(VIEW_OPTIONS_MENU);
    }

    pub fn expand_all(&self) {
        self.collapsed.set(Shared::default());
        self.app.menu.set(None);
    }

    pub fn collapse_all(&self) {
        let mut collapsed = (*self.collapsed.get()).clone();
        collapsed.extend(
            self.groups
                .get()
                .iter()
                .map(|(kind, members)| Self::group_key(*kind, &members[0].info.name)),
        );
        self.collapsed.set(Shared::new(collapsed));
        self.app.menu.set(None);
    }

    pub fn select(&self, pid: u32) {
        self.selected.set(Some(pid));
        self.details_closed.set(false);
    }

    pub fn selected_process(&self) -> Option<ProcessRow> {
        let pid = self.selected.get()?;
        let snapshot = self.monitor.snapshot()?;
        snapshot
            .processes
            .iter()
            .find(|row| row.info.pid == pid)
            .cloned()
    }

    pub fn begin_resize(&self, column: usize) {
        self.resize_from.set(self.widths.get()[column]);
    }

    /// Widens `column` by `delta` from its width when the resize began.
    pub fn resize_column(&self, column: usize, delta: f32) {
        let mut widths = self.widths.get();
        widths[column] = (self.resize_from.get() + delta).max(Self::COLUMNS[column].2);
        self.widths.set(widths);
    }

    /// Ends the process, asking first when the settings say so.
    pub fn request_kill(self: &Rc<Self>, pid: u32, name: &str) {
        if !self.app.settings().confirm_before_killing_processes {
            self.kill(pid);
            return;
        }
        let vm = self.clone();
        self.app.ask(Confirm {
            heading: "End process",
            title: format!("End {name}?"),
            message: format!(
                "This will terminate PID {pid} immediately. Unsaved work in this process may be lost."
            ),
            detail: None,
            label: "End Process".into(),
            icon: "exclamation-triangle",
            color: 0xff4b43,
            action: Box::new(move |_| vm.kill(pid)),
        });
    }

    fn kill(&self, pid: u32) {
        let app = self.app.clone();
        let selected = self.selected.clone();
        spawn(async move {
            match background(move || commands::terminate_process(pid)).await {
                Ok(()) => {
                    app.notify("Process terminated");
                    if selected.get() == Some(pid) {
                        selected.set(None);
                    }
                }
                Err(error) => app.fail(error),
            }
        });
    }
}

/// What a group of processes, as shown in `column`, sorts by.
#[derive(PartialEq, PartialOrd)]
enum SortValue {
    Number(f64),
    Text(String),
}

impl SortValue {
    fn compare(&self, other: &Self) -> Ordering {
        self.partial_cmp(other).unwrap_or(Ordering::Equal)
    }
}

fn sort_value(rows: &[ProcessRow], column: usize) -> SortValue {
    let sum = |value: fn(&ProcessRow) -> f64| SortValue::Number(rows.iter().map(value).sum());
    let first = &rows[0].info;
    match column {
        1 => SortValue::Text(first.name.to_lowercase()),
        2 => SortValue::Number(ProcessesViewModel::category(first) as f64),
        3 => sum(|row| f64::from(row.metrics.cpu_percent)),
        4 => sum(|row| f64::from(row.metrics.gpu_percent)),
        5 => sum(|row| row.metrics.memory_bytes as f64),
        6 => sum(|row| (row.metrics.disk_read_bytes + row.metrics.disk_written_bytes) as f64),
        8 => SortValue::Number(f64::from(first.pid)),
        9 => SortValue::Text(first.user.to_lowercase()),
        _ => SortValue::Number(0.),
    }
}

fn is_system_account(info: &ProcessInfo) -> bool {
    let user = info.user.to_lowercase();
    user == "system" || user.contains("local service") || user.contains("network service")
}
