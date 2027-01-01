use super::*;
use crate::ui::theme::*;
use gpui_component::input::{Input, InputState};

pub struct Column {
    label: &'static str,
    width: f32,
    min: f32,
    resizable: bool,
}

const COLUMNS: [Column; 11] = [
    Column { label: "", width: 32., min: 32., resizable: false },
    Column { label: "Name", width: 230., min: 150., resizable: true },
    Column { label: "Type", width: 132., min: 104., resizable: true },
    Column { label: "CPU", width: 72., min: 60., resizable: true },
    Column { label: "GPU", width: 72., min: 60., resizable: true },
    Column { label: "Memory", width: 104., min: 82., resizable: true },
    Column { label: "Disk", width: 102., min: 82., resizable: true },
    Column { label: "Network", width: 104., min: 82., resizable: true },
    Column { label: "PID", width: 72., min: 56., resizable: true },
    Column { label: "User", width: 92., min: 72., resizable: true },
    Column { label: "", width: 36., min: 36., resizable: false },
];

const TABS: [&str; 5] = ["All", "Apps", "Background", "Windows", "System"];

pub enum Row {
    Section {
        label: &'static str,
        count: usize,
    },
    Group {
        key: String,
        name: String,
        publisher: String,
        count: usize,
        kind: &'static str,
        cpu: String,
        gpu: String,
        memory: String,
        pid: String,
        pids: Vec<u32>,
        expanded: bool,
        icon: Option<String>,
    },
    Process {
        pid: u32,
        name: String,
        publisher: String,
        kind: &'static str,
        cpu: String,
        gpu: String,
        memory: String,
        disk: String,
        user: String,
        icon: Option<String>,
    },
}

pub struct State {
    pub filter: Entity<InputState>,
    pub tab: usize,
    pub rows: Vec<Row>,
    pub counts: [usize; 5],
    pub collapsed: HashSet<String>,
    pub selected: Option<u32>,
    pub details_open: bool,
    pub view_options: bool,
    pub widths: Vec<f32>,
    pub resizing: Option<(usize, f32, f32)>,
    order: HashMap<u32, usize>,
    scroll: UniformListScrollHandle,
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<Prism>) -> Self {
        Self {
            filter: cx.new(|cx| InputState::new(window, cx).placeholder("Filter processes...")),
            tab: 0,
            rows: vec![],
            counts: [0; 5],
            collapsed: HashSet::new(),
            selected: None,
            details_open: true,
            view_options: false,
            widths: COLUMNS.iter().map(|column| column.width).collect(),
            resizing: None,
            order: HashMap::new(),
            scroll: UniformListScrollHandle::new(),
        }
    }
}

fn category(info: &ProcessInfo) -> usize {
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

fn is_system_account(info: &ProcessInfo) -> bool {
    let user = info.user.to_lowercase();
    user == "system" || user.contains("local service") || user.contains("network service")
}

fn kind_label(category: usize) -> &'static str {
    match category {
        1 => "App",
        2 => "Background process",
        _ => "Windows process",
    }
}

impl Prism {
    pub(super) fn rebuild_processes(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            self.processes.rows.clear();
            return;
        };
        let known: HashSet<u32> = snapshot.processes.iter().map(|row| row.info.pid).collect();
        self.processes.order.retain(|pid, _| known.contains(pid));
        let mut next = self.processes.order.values().copied().max().map_or(0, |value| value + 1);
        for row in &snapshot.processes {
            self.processes.order.entry(row.info.pid).or_insert_with(|| {
                next += 1;
                next - 1
            });
        }
        let filter = self.filter_text.trim().to_lowercase();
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
        rows.sort_by_key(|row| self.processes.order.get(&row.info.pid).copied().unwrap_or(usize::MAX));
        let mut counts = [rows.len(), 0, 0, 0, 0];
        for row in &rows {
            counts[category(&row.info)] += 1;
            if is_system_account(&row.info) {
                counts[4] += 1;
            }
        }
        let tab = self.processes.tab;
        let rows: Vec<&ProcessRow> = rows
            .into_iter()
            .filter(|row| match tab {
                0 => true,
                4 => is_system_account(&row.info),
                tab => category(&row.info) == tab,
            })
            .collect();
        let mut groups: Vec<(String, Vec<&ProcessRow>)> = vec![];
        let mut positions: HashMap<&str, usize> = HashMap::new();
        for row in &rows {
            let position = *positions.entry(row.info.name.as_str()).or_insert_with(|| {
                groups.push((row.info.name.clone(), vec![]));
                groups.len() - 1
            });
            groups[position].1.push(row);
        }
        let mut sections: [Vec<(String, Vec<&ProcessRow>, usize)>; 3] = Default::default();
        for (name, members) in groups {
            let kind = if members.iter().any(|r| category(&r.info) == 1) {
                1
            } else if members.iter().any(|r| category(&r.info) == 2) {
                2
            } else {
                3
            };
            sections[kind - 1].push((name, members, kind));
        }
        let mut output = vec![];
        for (index, label) in ["Apps", "Background processes", "Windows processes"].into_iter().enumerate() {
            let count: usize = sections[index].iter().map(|group| group.1.len()).sum();
            if count == 0 {
                continue;
            }
            output.push(Row::Section { label, count });
            for (name, members, kind) in &sections[index] {
                let key = format!("{index}:{name}");
                let expanded = !self.processes.collapsed.contains(&key);
                let cpu: f32 = members.iter().map(|r| r.metrics.cpu_percent).sum();
                let gpu: f32 = members.iter().map(|r| r.metrics.gpu_percent).sum();
                let memory: u64 = members.iter().map(|r| r.metrics.memory_bytes).sum();
                let first = members[0];
                output.push(Row::Group {
                    key,
                    name: name.clone(),
                    publisher: if first.info.publisher.is_empty() {
                        if first.info.path.is_empty() { "Unknown publisher".into() } else { first.info.path.clone() }
                    } else {
                        first.info.publisher.clone()
                    },
                    count: members.len(),
                    kind: kind_label(*kind),
                    cpu: format!("{cpu:.1}%"),
                    gpu: format!("{gpu:.1}%"),
                    memory: fmt::bytes_precise(memory),
                    pid: if members.len() == 1 { first.info.pid.to_string() } else { "--".into() },
                    pids: members.iter().map(|r| r.info.pid).collect(),
                    expanded,
                    icon: members.iter().find_map(|r| r.info.icon_data_url.clone()),
                });
                if expanded {
                    for row in members {
                        output.push(Row::Process {
                            pid: row.info.pid,
                            name: row.info.name.clone(),
                            publisher: if row.info.publisher.is_empty() {
                                if row.info.path.is_empty() { "Unknown publisher".into() } else { row.info.path.clone() }
                            } else {
                                row.info.publisher.clone()
                            },
                            kind: kind_label(category(&row.info)),
                            cpu: format!("{:.1}%", row.metrics.cpu_percent),
                            gpu: format!("{:.1}%", row.metrics.gpu_percent),
                            memory: fmt::bytes_precise(row.metrics.memory_bytes),
                            disk: fmt::bytes_rate(row.metrics.disk_read_bytes + row.metrics.disk_written_bytes),
                            user: if row.info.user.is_empty() { "system".into() } else { row.info.user.clone() },
                            icon: row.info.icon_data_url.clone(),
                        });
                    }
                }
            }
        }
        self.processes.rows = output;
        self.processes.counts = counts;
    }

    pub(super) fn drag_columns(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if let Some((index, start, width)) = self.processes.resizing {
            let minimum = COLUMNS[index].min;
            self.processes.widths[index] =
                (width + f32::from(event.position.x) - start).max(minimum);
            cx.notify();
        }
    }

    fn select_process(&mut self, pid: u32, cx: &mut Context<Self>) {
        self.processes.selected = Some(pid);
        self.processes.details_open = true;
        cx.notify();
    }

    fn selected_process(&self) -> Option<&ProcessRow> {
        let pid = self.processes.selected?;
        self.snapshot.as_ref()?.processes.iter().find(|row| row.info.pid == pid)
    }

    fn cell(&self, index: usize) -> Div {
        let width = self.processes.widths[index];
        let mut cell = div()
            .flex()
            .items_center()
            .h_full()
            .min_w(px(COLUMNS[index].min))
            .overflow_hidden()
            .whitespace_nowrap();
        if index == 0 || index == COLUMNS.len() - 1 {
            cell = cell.justify_center();
        } else {
            cell = cell.px(px(12.));
        }
        cell.style().flex_grow = Some(width);
        cell.style().flex_shrink = Some(1.);
        cell.style().flex_basis = Some(px(width).into());
        cell
    }

    fn checkbox(checked: bool) -> Div {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(14.))
            .rounded(px(3.))
            .border_1()
            .border_color(if checked { rgb(BLUE) } else { rgb(0x7c8b99) })
            .bg(if checked { rgb(BLUE) } else { rgb(0x1a2733) })
            .when(checked, |box_| box_.child(icon_view("check", 12., rgb(0xffffff))))
    }

    fn name_cell(
        &self,
        index: usize,
        icon: Option<&String>,
        name: &str,
        subtitle: String,
        lead: Option<Stateful<Div>>,
        indent: f32,
    ) -> Div {
        let image = icon.and_then(|url| self.icon_image(url));
        self.cell(index).pl(px(12. + indent)).child(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .min_w_0()
                .children(lead)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(21.))
                        .child(match image {
                            Some(image) => img(image).size(px(18.)).into_any_element(),
                            None => icon_view("window", 13., rgb(0x9fb0c0)).into_any_element(),
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(name.to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(0x8fa0b0))
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(subtitle),
                        ),
                ),
        )
    }

    fn render_process_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let base = div()
            .id(("process-row", index))
            .flex()
            .items_center()
            .h(px(39.))
            .w_full()
            .border_b_1()
            .border_color(alpha(0x7a99b5, 0.09))
            .text_color(rgb(0xcbd7e2));
        match &self.processes.rows[index] {
            Row::Section { label, count } => base
                .bg(alpha(0x0a1621, 0.96))
                .border_color(alpha(0x7a99b5, 0.13))
                .px(px(12.))
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xd6e2ee))
                        .child(*label)
                        .child(
                            div()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(MUTED))
                                .child(count.to_string()),
                        ),
                )
                .into_any_element(),
            Row::Group {
                key,
                name,
                publisher,
                count,
                kind,
                cpu,
                gpu,
                memory,
                pid,
                pids,
                expanded,
                icon,
            } => {
                let selected = self
                    .processes
                    .selected
                    .is_some_and(|selected| pids.contains(&selected));
                let first = pids[0];
                let toggle_key = key.clone();
                let chevron = div()
                    .id(("group-toggle", index))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(21.))
                    .cursor_pointer()
                    .child(icon_view(
                        if *expanded { "chevron-down" } else { "chevron-right" },
                        12.,
                        rgb(0x97a7b6),
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.processes.collapsed.remove(&toggle_key) {
                            this.processes.collapsed.insert(toggle_key.clone());
                        }
                        this.rebuild_processes();
                        cx.notify();
                        cx.stop_propagation();
                    }));
                base.bg(if selected {
                    linear_gradient(
                        90.,
                        linear_color_stop(alpha(BLUE, 0.2), 0.),
                        linear_color_stop(alpha(BLUE, 0.08), 1.),
                    )
                } else {
                    alpha(0x0a1621, 0.48).into()
                })
                .child(self.cell(0).child(Self::checkbox(selected)))
                .child(
                    self.name_cell(
                        1,
                        icon.as_ref(),
                        name,
                        format!(
                            "{publisher} · {count} process{}",
                            if *count == 1 { "" } else { "es" }
                        ),
                        Some(chevron),
                        0.,
                    )
                    .cursor_pointer(),
                )
                .child(self.cell(2).child(*kind))
                .child(self.cell(3).text_color(rgb(0x249dff)).child(cpu.clone()))
                .child(self.cell(4).text_color(rgb(0x249dff)).child(gpu.clone()))
                .child(self.cell(5).text_color(rgb(0x249dff)).child(memory.clone()))
                .child(self.cell(6))
                .child(self.cell(7))
                .child(self.cell(8).child(pid.clone()))
                .child(self.cell(9))
                .child(
                    self.cell(10)
                        .child(icon_view("three-dots-vertical", 12., rgb(0x97a7b6))),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select_process(first, cx)))
                .into_any_element()
            }
            Row::Process {
                pid,
                name,
                publisher,
                kind,
                cpu,
                gpu,
                memory,
                disk,
                user,
                icon,
            } => {
                let selected = self.processes.selected == Some(*pid);
                let pid = *pid;
                base.when(selected, |row| row.bg(selected_row_background()))
                    .child(self.cell(0).child(Self::checkbox(selected)))
                    .child(
                        self.name_cell(1, icon.as_ref(), name, publisher.clone(), None, 36.)
                            .cursor_pointer(),
                    )
                    .child(self.cell(2).child(*kind))
                    .child(self.cell(3).text_color(rgb(0x249dff)).child(cpu.clone()))
                    .child(self.cell(4).text_color(rgb(0x249dff)).child(gpu.clone()))
                    .child(self.cell(5).text_color(rgb(0x249dff)).child(memory.clone()))
                    .child(self.cell(6).child(disk.clone()))
                    .child(self.cell(7).child("0 Mbps"))
                    .child(self.cell(8).child(pid.to_string()))
                    .child(self.cell(9).child(user.clone()))
                    .child(
                        self.cell(10)
                            .child(icon_view("three-dots-vertical", 12., rgb(0x97a7b6))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.select_process(pid, cx)))
                    .into_any_element()
            }
        }
    }

    fn render_process_header(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_none()
            .h(px(38.))
            .w_full()
            .bg(alpha(0x0a1621, 0.98))
            .border_b_1()
            .border_color(alpha(0x7a99b5, 0.09))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(0xa8b4c1))
            .children(COLUMNS.iter().enumerate().map(|(index, column)| {
                self.cell(index)
                    .relative()
                    .child(column.label)
                    .when(column.resizable, |cell| {
                        cell.child(
                            div()
                                .id(("resize-column", index))
                                .absolute()
                                .top_0()
                                .right_0()
                                .h_full()
                                .w(px(4.))
                                .cursor_col_resize()
                                .hover(|style| style.bg(rgb(BLUE)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.processes.resizing = Some((
                                            index,
                                            event.position.x.into(),
                                            this.processes.widths[index],
                                        ));
                                        cx.stop_propagation();
                                    }),
                                ),
                        )
                    })
            }))
    }

    pub(super) fn render_processes(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let percents = self.metric_percents();
        let details = self.metric_details();
        let selected = self.selected_process().cloned();
        let details_visible = self.processes.details_open && selected.is_some();
        let total = self.snapshot.as_ref().map(|s| s.total_processes).unwrap_or_default();
        let metric_card = |index: usize| {
            let labels = ["CPU", "GPU", "Memory", "Disk", "Network"];
            card()
                .flex_1()
                .min_w_0()
                .min_h(px(104.))
                .p(px(12.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(20.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w(relative(0.25))
                                .min_w_0()
                                .child(div().text_color(rgb(0xaab7c4)).child(labels[index]))
                                .child(
                                    div()
                                        .mt(px(4.))
                                        .text_size(px(24.))
                                        .line_height(px(24.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xe6f0fa))
                                        .child(format!("{:.0}%", percents[index])),
                                )
                                .child(
                                    div()
                                        .mt(px(4.))
                                        .text_size(px(11.))
                                        .text_color(rgb(0xaab7c4))
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .child(details[index].clone()),
                                ),
                        )
                        .child(
                            div().flex_1().min_w_0().h(px(64.)).child(
                                chart_box(&self.series(index), ACCENTS[index], (24., 16.), (8. / 48., 8. / 48.))
                                    .size_full(),
                            ),
                        ),
                )
        };
        let tab_button = |index: usize, cx: &mut Context<Self>| {
            tab_pill(
                ("process-tab", index),
                format!("{} ({})", TABS[index], self.processes.counts[index]),
                self.processes.tab == index,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.processes.tab = index;
                this.rebuild_processes();
                cx.notify();
            }))
        };
        let end_target = selected.as_ref().map(|row| (row.info.pid, row.info.name.clone()));
        let list = uniform_list(
            "process-grid",
            self.processes.rows.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range.map(|index| this.render_process_row(index, cx)).collect()
            }),
        )
        .track_scroll(self.processes.scroll.clone())
        .flex_1()
        .min_h_0();
        let main = card()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(9.))
                    .p(px(12.))
                    .border_b_1()
                    .border_color(border())
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(4.))
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Processes")
                            .child(
                                div()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(rgb(MUTED))
                                    .child(format!("({total})")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_none()
                                    .w(px(320.))
                                    .h(px(30.))
                                    .gap(px(8.))
                                    .px(px(10.))
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(border())
                                    .bg(alpha(0x0f1c28, 0.84))
                                    .text_color(rgb(MUTED))
                                    .child(icon_view("search", 13., rgb(MUTED)))
                                    .child(
                                        div().flex_1().min_w_0().h_full().child(
                                            Input::new(&self.processes.filter)
                                                .appearance(false)
                                                .bordered(false)
                                                .focus_bordered(false)
                                                .h_full(),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .child(
                                        button("view-options", Some("sliders"), "View Options")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.processes.view_options = !this.processes.view_options;
                                                cx.notify();
                                                cx.stop_propagation();
                                            })),
                                    )
                                    .when(self.processes.view_options, |holder| {
                                        holder.child(deferred(self.view_options_menu(cx)).with_priority(2))
                                    }),
                            )
                            .child(
                                danger_button(
                                    "end-process",
                                    Some("slash-circle"),
                                    "End Process",
                                    end_target.is_some(),
                                )
                                .on_click(cx.listener({
                                    let target = end_target.clone();
                                    move |this, _, _, cx| {
                                        if let Some((pid, name)) = &target {
                                            this.request_kill(*pid, name, cx);
                                            cx.notify();
                                        }
                                    }
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .children((0..TABS.len()).map(|index| tab_button(index, cx))),
                    ),
            )
            .child(self.render_process_header(cx))
            .child(list);
        div()
            .flex()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .px(px(10.))
            .py(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap(px(10.))
                    .child(div().flex().flex_none().gap(px(10.)).children((0..5).map(metric_card)))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .gap(px(10.))
                            .child(main)
                            .when(details_visible, |row| {
                                row.child(self.process_details(selected.as_ref().unwrap(), cx))
                            }),
                    ),
            )
            .into_any_element()
    }

    fn view_options_menu(&self, cx: &mut Context<Self>) -> Div {
        let item = |id: &'static str, icon_name: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(32.))
                .px(px(12.))
                .cursor_pointer()
                .text_color(rgb(0xcbd7e2))
                .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                .child(icon_view(icon_name, 12., rgb(0xcbd7e2)))
                .child(label)
        };
        div().absolute().right_0().top(px(36.)).child(
            popup()
                .flex()
                .flex_col()
                .min_w(px(164.))
                .py(px(4.))
                .overflow_hidden()
                .occlude()
                .child(item("expand-groups", "arrows-expand", "Expand all groups").on_click(
                    cx.listener(|this, _, _, cx| {
                        this.processes.collapsed.clear();
                        this.processes.view_options = false;
                        this.rebuild_processes();
                        cx.notify();
                    }),
                ))
                .child(item("collapse-groups", "arrows-collapse", "Collapse all groups").on_click(
                    cx.listener(|this, _, _, cx| {
                        let keys: Vec<String> = this
                            .processes
                            .rows
                            .iter()
                            .filter_map(|row| match row {
                                Row::Group { key, .. } => Some(key.clone()),
                                _ => None,
                            })
                            .collect();
                        this.processes.collapsed.extend(keys);
                        this.processes.view_options = false;
                        this.rebuild_processes();
                        cx.notify();
                    }),
                )),
        )
    }

    fn process_details(&self, process: &ProcessRow, cx: &mut Context<Self>) -> Stateful<Div> {
        let pid = process.info.pid;
        let name = process.info.name.clone();
        let path = process.info.path.clone();
        let reveal_path = path.clone();
        let image = process
            .info
            .icon_data_url
            .as_ref()
            .and_then(|url| self.icon_image(url));
        let action = |id: &'static str, icon_name: &'static str, label: &'static str, enabled: bool| {
            button(id, Some(icon_name), label)
                .w_full()
                .h(px(30.))
                .when(!enabled, |button| button.opacity(0.55).cursor_default())
        };
        let percents = self.metric_percents();
        let details = self.metric_details();
        let bars = ["CPU", "GPU", "Memory", "Disk", "Network"];
        let rows = [
            ("PID", process.info.pid.to_string()),
            ("User", if process.info.user.is_empty() { "system".into() } else { process.info.user.clone() }),
            (
                "Publisher",
                if process.info.publisher.is_empty() {
                    if process.info.path.is_empty() { "Unknown publisher".into() } else { process.info.path.clone() }
                } else {
                    process.info.publisher.clone()
                },
            ),
            ("CPU", format!("{:.1}%", process.metrics.cpu_percent)),
            ("Memory", fmt::bytes_precise(process.metrics.memory_bytes)),
            (
                "Disk",
                fmt::bytes_rate(process.metrics.disk_read_bytes + process.metrics.disk_written_bytes),
            ),
            ("Network", "0 Mbps".into()),
        ];
        card()
            .id("process-details")
            .w(px(286.))
            .flex_none()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .child(match image {
                                Some(image) => img(image).size(px(24.)).into_any_element(),
                                None => icon_view("window", 18., rgb(0x9fb0c0)).into_any_element(),
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .font_weight(FontWeight::BOLD)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .id("process-details-close")
                            .cursor_pointer()
                            .child(icon_view("x-lg", 12., rgb(0x9aacba)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.processes.details_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .my(px(13.))
                    .child(
                        action("open-location", "folder2-open", "Open Process Location", !path.is_empty())
                            .on_click(move |_, _, cx| {
                                if !reveal_path.is_empty() {
                                    cx.reveal_path(std::path::Path::new(&reveal_path));
                                }
                            }),
                    )
                    .child(
                        action("details-end", "slash-circle", "End Process", true).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.request_kill(pid, &name, cx);
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .border_b_1()
                    .border_color(border())
                    .child(underline_tab("details-overview", "Overview", true))
                    .child(underline_tab("details-note", "Note", false)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(13.))
                    .py(px(14.))
                    .mb(px(14.))
                    .border_b_1()
                    .border_color(border())
                    .children(rows.into_iter().map(|(label, value)| {
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(
                                div()
                                    .w(px(76.))
                                    .flex_none()
                                    .text_color(rgb(0xa4b3c1))
                                    .child(label),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(value),
                            )
                    })),
            )
            .child(heading("Resource Usage"))
            .child(
                div().flex().flex_col().gap(px(12.)).mt(px(14.)).children(
                    (0..5).map(|index| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .text_color(rgb(ACCENTS[index]))
                            .child(div().w(px(72.)).flex_none().child(bars[index]))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(54.))
                                    .h(px(5.))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(alpha(0x7892aa, 0.14))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((percents[index] / 100.).clamp(0., 1.)))
                                            .rounded_full()
                                            .bg(rgb(ACCENTS[index])),
                                    ),
                            )
                            .child(
                                div()
                                    .w(px(76.))
                                    .flex_none()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_right()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xcbd7e2))
                                    .child(details[index].clone()),
                            )
                    }),
                ),
            )
    }
}
