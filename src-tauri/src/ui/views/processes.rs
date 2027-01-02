use crate::{
    models::{ProcessInfo, ProcessRow},
    ui::{
        fmt, kit::*, platform, theme::*, view_models::ProcessesViewModel,
        views::common::filter_input,
    },
};
use std::{collections::HashSet, path::Path, rc::Rc};

const TABS: [&str; 5] = ["All", "Apps", "Background", "Windows", "System"];
const SECTIONS: [&str; 3] = ["Apps", "Background processes", "Windows processes"];
const METRICS: [&str; 5] = ["CPU", "GPU", "Memory", "Disk", "Network"];
const ROW_HEIGHT: f32 = 39.;

type Groups = [(usize, Vec<ProcessRow>)];

/// One line of the table: indices refer to the groups and their members.
enum Line {
    Section { kind: usize, count: usize },
    Group(usize),
    Process(usize, usize),
}

pub fn view(vm: &Rc<ProcessesViewModel>, _cx: &mut Cx) -> El {
    let selected = vm.selected_process();
    let details = selected.as_ref().filter(|_| !vm.details_closed.get());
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
                .child(metric_cards(vm))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .gap(px(10.))
                        .child(table(vm, selected.as_ref()))
                        .when_some(details, |row, process| {
                            row.child(process_details(vm, process))
                        }),
                ),
        )
}

fn metric_cards(vm: &Rc<ProcessesViewModel>) -> El {
    let percents = vm.monitor.metric_percents();
    let details = vm.monitor.metric_details();
    let cards = (0..5).map(|index| {
        card().flex_1().min_w_0().min_h(px(104.)).p(px(12.)).child(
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
                        .child(div().text_color(rgb(0xaab7c4)).child(METRICS[index]))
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
                        chart_box(
                            &vm.monitor.series(index),
                            ACCENTS[index],
                            (24., 16.),
                            (8. / 48., 8. / 48.),
                        )
                        .size_full(),
                    ),
                ),
        )
    });
    div().flex().flex_none().gap(px(10.)).children(cards)
}

fn table(vm: &Rc<ProcessesViewModel>, selected: Option<&ProcessRow>) -> El {
    let total = vm
        .monitor
        .snapshot()
        .map(|snapshot| snapshot.total_processes)
        .unwrap_or_default();
    let counts = vm.counts.get();
    let active = vm.tab.get();
    let tabs = (0..TABS.len()).map(|index| {
        let vm = vm.clone();
        tab_pill(
            format!("process-tab-{index}"),
            format!("{} ({})", TABS[index], counts[index]),
            active == index,
        )
        .on_click(move |_, _| {
            vm.tab.set(index);
        })
    });
    let view_options = {
        let toggle = vm.clone();
        div()
            .relative()
            .flex_none()
            .child(
                button("view-options", Some("sliders"), "View Options")
                    .on_click(move |_, _| toggle.toggle_view_options()),
            )
            .when(vm.is_view_options_open(), |holder| {
                holder.child(view_options_menu(vm))
            })
    };
    let end_target = selected.map(|row| (row.info.pid, row.info.name.clone()));
    let end = {
        let vm = vm.clone();
        danger_button(
            "end-process",
            Some("slash-circle"),
            "End Process",
            end_target.is_some(),
        )
        .on_click(move |_, _| {
            if let Some((pid, name)) = &end_target {
                vm.request_kill(*pid, name);
            }
        })
    };
    let toolbar = div()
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
                        .font_weight(FontWeight::Regular)
                        .text_color(rgb(MUTED))
                        .child(format!("({total})")),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(filter_input(&vm.filter, Some(320.), 30.))
                .child(view_options)
                .child(end),
        )
        .child(div().flex().gap(px(8.)).children(tabs));

    let widths = vm.widths.get();
    let groups = vm.groups.get();
    let collapsed = vm.collapsed.get();
    let lines = lines(&groups, &collapsed);
    let selected = vm.selected.get();
    let rows = vm.clone();
    let list = uniform_list("process-grid", lines.len(), ROW_HEIGHT, move |range| {
        range
            .map(|index| match lines[index] {
                Line::Section { kind, count } => section_row(kind, count),
                Line::Group(group) => {
                    let (kind, members) = &groups[group];
                    let key = ProcessesViewModel::group_key(*kind, &members[0].info.name);
                    let expanded = !collapsed.contains(&key);
                    group_row(&rows, &widths, selected, *kind, members, key, expanded)
                }
                Line::Process(group, member) => {
                    process_row(&rows, &widths, selected, &groups[group].1[member])
                }
            })
            .collect()
    })
    .flex_1()
    .min_h_0();

    card()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .child(toolbar)
        .child(header(vm, &widths))
        .child(list)
}

fn lines(groups: &Groups, collapsed: &HashSet<String>) -> Vec<Line> {
    let mut lines = vec![];
    for kind in 1..=SECTIONS.len() {
        let members = || {
            groups
                .iter()
                .enumerate()
                .filter(move |(_, group)| group.0 == kind)
        };
        let count = members().map(|(_, group)| group.1.len()).sum();
        if count == 0 {
            continue;
        }
        lines.push(Line::Section { kind, count });
        for (index, (_, processes)) in members() {
            lines.push(Line::Group(index));
            let key = ProcessesViewModel::group_key(kind, &processes[0].info.name);
            if !collapsed.contains(&key) {
                lines.extend((0..processes.len()).map(|member| Line::Process(index, member)));
            }
        }
    }
    lines
}

fn view_options_menu(vm: &Rc<ProcessesViewModel>) -> El {
    let item = |id: &str, icon_name: &str, label: &str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(32.))
            .px(px(12.))
            .cursor_pointer()
            .whitespace_nowrap()
            .text_color(rgb(0xcbd7e2))
            .hover(|style| style.bg(alpha(0xffffff, 0.06)))
            .child(icon_view(icon_name, 12., rgb(0xcbd7e2)))
            .child(label)
    };
    let expand = vm.clone();
    let collapse = vm.clone();
    div().absolute().right_0().top(px(36.)).deferred().child(
        popup()
            .flex()
            .flex_col()
            .min_w(px(164.))
            .py(px(4.))
            .overflow_hidden()
            .child(
                item("expand-groups", "arrows-expand", "Expand all groups")
                    .on_click(move |_, _| expand.expand_all()),
            )
            .child(
                item("collapse-groups", "arrows-collapse", "Collapse all groups")
                    .on_click(move |_, _| collapse.collapse_all()),
            ),
    )
}

fn cell(widths: &[f32; 11], index: usize) -> El {
    let cell = div()
        .flex()
        .items_center()
        .h_full()
        .min_w(px(ProcessesViewModel::COLUMNS[index].2))
        .overflow_hidden()
        .whitespace_nowrap()
        .flex_weight(widths[index]);
    if index == 0 || index == widths.len() - 1 {
        cell.justify_center()
    } else {
        cell.px(px(12.))
    }
}

fn header(vm: &Rc<ProcessesViewModel>, widths: &[f32; 11]) -> El {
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
        .children(ProcessesViewModel::COLUMNS.iter().enumerate().map(
            |(index, &(label, _, _, resizable))| {
                cell(widths, index)
                    .relative()
                    .child(label)
                    .when(resizable, |cell| {
                        let vm = vm.clone();
                        cell.child(
                            div()
                                .id(format!("resize-column-{index}"))
                                .absolute()
                                .top_0()
                                .right_0()
                                .h_full()
                                .w(px(4.))
                                .cursor_col_resize()
                                .hover(|style| style.bg(rgb(BLUE)))
                                .on_drag(move |drag, _| match drag.phase {
                                    DragPhase::Start => vm.begin_resize(index),
                                    DragPhase::Move | DragPhase::End => {
                                        vm.resize_column(index, drag.x - drag.start_x)
                                    }
                                }),
                        )
                    })
            },
        ))
}

fn row_base() -> El {
    div()
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .w_full()
        .border_b_1()
        .border_color(alpha(0x7a99b5, 0.09))
        .text_color(rgb(0xcbd7e2))
}

fn section_row(kind: usize, count: usize) -> El {
    row_base()
        .bg(alpha(0x0a1621, 0.96))
        .border_color(alpha(0x7a99b5, 0.13))
        .px(px(12.))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xd6e2ee))
                .child(SECTIONS[kind - 1])
                .child(
                    div()
                        .font_weight(FontWeight::Regular)
                        .text_color(rgb(MUTED))
                        .child(count.to_string()),
                ),
        )
}

fn group_row(
    vm: &Rc<ProcessesViewModel>,
    widths: &[f32; 11],
    selected: Option<u32>,
    kind: usize,
    members: &[ProcessRow],
    key: String,
    expanded: bool,
) -> El {
    let first = &members[0].info;
    let count = members.len();
    let selected = members.iter().any(|row| selected == Some(row.info.pid));
    let cpu: f32 = members.iter().map(|row| row.metrics.cpu_percent).sum();
    let gpu: f32 = members.iter().map(|row| row.metrics.gpu_percent).sum();
    let memory: u64 = members.iter().map(|row| row.metrics.memory_bytes).sum();
    let pid = if count == 1 {
        first.pid.to_string()
    } else {
        "--".into()
    };
    let icon = members
        .iter()
        .find_map(|row| row.info.icon_data_url.as_ref());
    let subtitle = format!(
        "{} · {count} process{}",
        publisher(first),
        if count == 1 { "" } else { "es" }
    );
    let toggle = vm.clone();
    let chevron = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(21.))
        .cursor_pointer()
        .child(icon_view(
            if expanded {
                "chevron-down"
            } else {
                "chevron-right"
            },
            12.,
            rgb(0x97a7b6),
        ))
        .on_click(move |_, _| toggle.toggle_group(&key));
    let background = if selected {
        linear_gradient(
            90.,
            linear_color_stop(alpha(BLUE, 0.2), 0.),
            linear_color_stop(alpha(BLUE, 0.08), 1.),
        )
    } else {
        alpha(0x0a1621, 0.48).into()
    };
    let select = vm.clone();
    let first_pid = first.pid;
    let value =
        |index: usize, value: String| cell(widths, index).text_color(rgb(0x249dff)).child(value);
    row_base()
        .bg(background)
        .child(cell(widths, 0).child(checkbox(selected)))
        .child(
            name_cell(vm, widths, icon, &first.name, subtitle, Some(chevron), 0.).cursor_pointer(),
        )
        .child(cell(widths, 2).child(kind_label(kind)))
        .child(value(3, format!("{cpu:.1}%")))
        .child(value(4, format!("{gpu:.1}%")))
        .child(value(5, fmt::bytes_precise(memory)))
        .child(cell(widths, 6))
        .child(cell(widths, 7))
        .child(cell(widths, 8).child(pid))
        .child(cell(widths, 9))
        .child(menu_cell(widths))
        .on_click(move |_, _| select.select(first_pid))
}

fn process_row(
    vm: &Rc<ProcessesViewModel>,
    widths: &[f32; 11],
    selected: Option<u32>,
    row: &ProcessRow,
) -> El {
    let info = &row.info;
    let metrics = &row.metrics;
    let pid = info.pid;
    let selected = selected == Some(pid);
    let select = vm.clone();
    let value =
        |index: usize, value: String| cell(widths, index).text_color(rgb(0x249dff)).child(value);
    row_base()
        .when(selected, |line| line.bg(selected_row_background()))
        .child(cell(widths, 0).child(checkbox(selected)))
        .child(
            name_cell(
                vm,
                widths,
                info.icon_data_url.as_ref(),
                &info.name,
                publisher(info),
                None,
                36.,
            )
            .cursor_pointer(),
        )
        .child(cell(widths, 2).child(kind_label(ProcessesViewModel::category(info))))
        .child(value(3, format!("{:.1}%", metrics.cpu_percent)))
        .child(value(4, format!("{:.1}%", metrics.gpu_percent)))
        .child(value(5, fmt::bytes_precise(metrics.memory_bytes)))
        .child(cell(widths, 6).child(disk_rate(row)))
        .child(cell(widths, 7).child("0 Mbps"))
        .child(cell(widths, 8).child(pid.to_string()))
        .child(cell(widths, 9).child(user(info)))
        .child(menu_cell(widths))
        .on_click(move |_, _| select.select(pid))
}

fn menu_cell(widths: &[f32; 11]) -> El {
    cell(widths, 10).child(icon_view("three-dots-vertical", 12., rgb(0x97a7b6)))
}

fn checkbox(checked: bool) -> El {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(14.))
        .rounded(px(3.))
        .border_1()
        .border_color(if checked { rgb(BLUE) } else { rgb(0x7c8b99) })
        .bg(if checked { rgb(BLUE) } else { rgb(0x1a2733) })
        .when(checked, |mark| {
            mark.child(icon_view("check", 12., rgb(0xffffff)))
        })
}

fn name_cell(
    vm: &ProcessesViewModel,
    widths: &[f32; 11],
    icon: Option<&String>,
    name: &str,
    subtitle: String,
    lead: Option<El>,
    indent: f32,
) -> El {
    let image = icon.and_then(|url| vm.monitor.icon(url));
    cell(widths, 1).pl(px(12. + indent)).child(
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
                        Some(image) => img(image).size(px(18.)),
                        None => icon_view("window", 13., rgb(0x9fb0c0)),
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
                            .child(name),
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

fn kind_label(category: usize) -> &'static str {
    match category {
        1 => "App",
        2 => "Background process",
        _ => "Windows process",
    }
}

fn publisher(info: &ProcessInfo) -> String {
    if !info.publisher.is_empty() {
        info.publisher.clone()
    } else if !info.path.is_empty() {
        info.path.clone()
    } else {
        "Unknown publisher".into()
    }
}

fn user(info: &ProcessInfo) -> String {
    if info.user.is_empty() {
        "system".into()
    } else {
        info.user.clone()
    }
}

fn disk_rate(row: &ProcessRow) -> String {
    fmt::bytes_rate(row.metrics.disk_read_bytes + row.metrics.disk_written_bytes)
}

fn process_details(vm: &Rc<ProcessesViewModel>, process: &ProcessRow) -> El {
    let info = &process.info;
    let pid = info.pid;
    let name = info.name.clone();
    let path = info.path.clone();
    let image = info
        .icon_data_url
        .as_ref()
        .and_then(|url| vm.monitor.icon(url));
    let action = |id: &str, icon_name: &str, label: &str, enabled: bool| {
        button(id, Some(icon_name), label)
            .w_full()
            .h(px(30.))
            .when(!enabled, |button| button.opacity(0.55).cursor_default())
    };
    let percents = vm.monitor.metric_percents();
    let details = vm.monitor.metric_details();
    let rows = [
        ("PID", pid.to_string()),
        ("User", user(info)),
        ("Publisher", publisher(info)),
        ("CPU", format!("{:.1}%", process.metrics.cpu_percent)),
        ("Memory", fmt::bytes_precise(process.metrics.memory_bytes)),
        ("Disk", disk_rate(process)),
        ("Network", "0 Mbps".into()),
    ];
    let close = vm.clone();
    let kill = vm.clone();
    let title = div()
        .flex()
        .flex_shrink_0()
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
                    Some(image) => img(image).size(px(24.)),
                    None => icon_view("window", 18., rgb(0x9fb0c0)),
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
                .on_click(move |_, _| {
                    close.details_closed.set(true);
                }),
        );
    let actions = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(8.))
        .my(px(13.))
        .child(
            action(
                "open-location",
                "folder2-open",
                "Open Process Location",
                !path.is_empty(),
            )
            .on_click(move |_, _| {
                if !path.is_empty() {
                    platform::reveal_path(Path::new(&path));
                }
            }),
        )
        .child(
            action("details-end", "slash-circle", "End Process", true)
                .on_click(move |_, _| kill.request_kill(pid, &name)),
        );
    let tabs = div()
        .flex()
        .flex_shrink_0()
        .gap(px(14.))
        .border_b_1()
        .border_color(border())
        .child(underline_tab("details-overview", "Overview", true))
        .child(underline_tab("details-note", "Note", false));
    let properties = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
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
        }));
    let usage = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(12.))
        .mt(px(14.))
        .children((0..5).map(|index| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .text_color(rgb(ACCENTS[index]))
                .child(div().w(px(72.)).flex_none().child(METRICS[index]))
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
        }));
    card()
        .id("process-details")
        .w(px(286.))
        .flex_none()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(13.))
        .child(title)
        .child(actions)
        .child(tabs)
        .child(properties)
        .child(heading("Resource Usage").flex_shrink_0())
        .child(usage)
}
