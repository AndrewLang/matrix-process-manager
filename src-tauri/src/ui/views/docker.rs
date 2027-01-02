use crate::{
    models::{DockerContainer, DockerDashboard},
    ui::{
        kit::*,
        platform,
        theme::*,
        view_models::{Confirm, DockerViewModel},
        views::common::*,
    },
};
use std::rc::Rc;

const TABS: [&str; 4] = ["Containers", "Images", "Registry", "Remote"];
const CONTAINER_COLUMNS: [(&str, f32); 8] = [
    ("", 40.),
    ("", 40.),
    ("", 40.),
    ("Name", 260.),
    ("Container ID", 150.),
    ("Port(s)", 220.),
    ("Image", 220.),
    ("Actions", 100.),
];

enum Row {
    Group {
        name: String,
        ids: Vec<String>,
        running: bool,
    },
    Container {
        index: usize,
        child: bool,
    },
}

fn port_links(ports: &str) -> Vec<(String, Option<String>)> {
    ports
        .split(',')
        .map(str::trim)
        .filter(|entry| {
            !entry.is_empty() && !entry.starts_with(":::") && !entry.starts_with("[::]")
        })
        .map(|entry| {
            let url = entry.split("->").next().and_then(|host| {
                (entry.contains("->") && entry.ends_with("/tcp"))
                    .then(|| host.rsplit(':').next())
                    .flatten()
                    .filter(|port| port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty())
                    .map(|port| format!("http://localhost:{port}"))
            });
            (entry.to_string(), url)
        })
        .collect()
}

/// Compose groups first, then the standalone containers.
fn container_rows(vm: &DockerViewModel, containers: &[DockerContainer]) -> Vec<Row> {
    let filter = vm.filter.value().trim().to_lowercase();
    let only_running = vm.only_running.get();
    let collapsed = vm.collapsed.get();
    let visible: Vec<usize> = containers
        .iter()
        .enumerate()
        .filter(|(_, c)| !only_running || c.running)
        .filter(|(_, c)| {
            filter.is_empty()
                || [&c.name, &c.id, &c.image, &c.ports, &c.state, &c.status]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&filter))
                || c.parent_name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&filter)
        })
        .map(|(index, _)| index)
        .collect();
    let mut rows = vec![];
    let mut parents: Vec<&String> = vec![];
    for index in &visible {
        if let Some(parent) = &containers[*index].parent_name {
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
    }
    for parent in parents {
        let members: Vec<usize> = visible
            .iter()
            .copied()
            .filter(|i| containers[*i].parent_name.as_ref() == Some(parent))
            .collect();
        rows.push(Row::Group {
            name: parent.clone(),
            ids: members.iter().map(|i| containers[*i].id.clone()).collect(),
            running: members.iter().any(|i| containers[*i].running),
        });
        if !collapsed.contains(parent) {
            rows.extend(
                members
                    .into_iter()
                    .map(|index| Row::Container { index, child: true }),
            );
        }
    }
    rows.extend(
        visible
            .into_iter()
            .filter(|i| containers[*i].parent_name.is_none())
            .map(|index| Row::Container {
                index,
                child: false,
            }),
    );
    rows
}

fn docker_cell(width: f32) -> El {
    div()
        .flex()
        .items_center()
        .h_full()
        .px(px(12.))
        .overflow_hidden()
        .whitespace_nowrap()
        .flex_weight(width)
}

fn check(checked: bool) -> El {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(16.))
        .rounded(px(3.))
        .border_1()
        .border_color(rgb(0x7ea1bb))
        .when(checked, |mark| {
            mark.bg(rgb(0x2d9cff))
                .child(icon_view("check", 12., rgb(0xffffff)))
        })
}

/// The cell holding a row's checkbox; pressing it leaves the row alone.
fn check_cell(vm: &Rc<DockerViewModel>, position: usize, ids: Vec<String>, checked: bool) -> El {
    let vm = vm.clone();
    docker_cell(40.)
        .id(format!("docker-check-{position}"))
        .justify_center()
        .child(check(checked))
        .on_mouse_down(move |_, _| vm.set_checked(&ids, !checked))
        .on_click(|_, _| {})
}

fn action_button(id: String, name: &str, enabled: bool, acting: bool) -> El {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.))
        .rounded(px(4.))
        .cursor_pointer()
        .hover(|style| style.bg(alpha(0xffffff, 0.08)))
        .when(!enabled || acting, |button| {
            button.opacity(0.4).cursor_default()
        })
        .child(icon_view(name, 17., rgb(0x2d9cff)))
}

fn run_action(
    vm: &Rc<DockerViewModel>,
    ids: Vec<String>,
    action: &'static str,
) -> impl Fn(&Event, &mut Cx) + 'static {
    let vm = vm.clone();
    move |_, _| vm.container_action(ids.clone(), action)
}

fn container_row(
    vm: &Rc<DockerViewModel>,
    dashboard: Option<&DockerDashboard>,
    row: &Row,
    position: usize,
) -> El {
    let base = div()
        .id(format!("docker-row-{position}"))
        .flex()
        .items_center()
        .h(px(44.))
        .w_full()
        .cursor_pointer()
        .border_t_1()
        .border_color(alpha(0xffffff, 0.08))
        .hover(|style| style.bg(alpha(0xffffff, 0.05)))
        .text_color(rgb(0xcbd7e2));
    let acting = vm.acting.get();
    let dot = |running: bool| {
        icon_view(
            if running { "circle-fill" } else { "circle" },
            12.,
            rgb(if running { 0x00b8a9 } else { 0x7ea1bb }),
        )
    };
    match row {
        Row::Group { name, ids, running } => {
            let expanded = !vm.collapsed.get().contains(name);
            let checked = vm.checked.get();
            let all_checked = ids.iter().all(|id| checked.contains(id));
            let running = *running;
            let toggle = vm.clone();
            let key = name.clone();
            base.child(check_cell(vm, position, ids.clone(), all_checked))
                .child(docker_cell(40.).justify_center().child(icon_view(
                    if expanded {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    12.,
                    rgb(0x2d9cff),
                )))
                .child(docker_cell(40.).justify_center().child(dot(running)))
                .child(
                    docker_cell(260.)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(13.))
                        .child(name.clone()),
                )
                .child(docker_cell(150.).child("-"))
                .child(docker_cell(220.))
                .child(docker_cell(220.))
                .child(
                    docker_cell(100.)
                        .gap(px(8.))
                        .child(
                            action_button(
                                format!("group-start-{position}"),
                                "play-fill",
                                !running,
                                acting,
                            )
                            .on_click(run_action(
                                vm,
                                ids.clone(),
                                "start",
                            )),
                        )
                        .child(
                            action_button(
                                format!("group-restart-{position}"),
                                "arrow-clockwise",
                                running,
                                acting,
                            )
                            .on_click(run_action(
                                vm,
                                ids.clone(),
                                "restart",
                            )),
                        ),
                )
                .on_click(move |_, _| toggle.toggle_group(&key))
        }
        Row::Container { index, child } => {
            let Some(container) = dashboard.and_then(|d| d.containers.get(*index)) else {
                return div();
            };
            let id = container.id.clone();
            let selected = vm.selected_container.get().as_deref() == Some(container.id.as_str());
            let checked = vm.checked.get().contains(&container.id);
            let running = container.running;
            let logs = vm.clone();
            let log_id = container.id.clone();
            let log_name = container.name.clone();
            let select = vm.clone();
            base.when(selected, |row| row.bg(alpha(BLUE, 0.08)))
                .child(check_cell(vm, position, vec![id.clone()], checked))
                .child(docker_cell(40.))
                .child(docker_cell(40.).justify_center().child(dot(running)))
                .child(
                    docker_cell(260.)
                        .gap(px(8.))
                        .when(*child, |cell| cell.pl(px(36.)))
                        .child(
                            text(&container.name)
                                .id(format!("container-name-{position}"))
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .text_color(rgb(0xe6f0fa))
                                .cursor_pointer()
                                .hover(|style| style.text_color(rgb(0x67bdff)))
                                .on_click(move |_, _| {
                                    logs.show_logs(log_id.clone(), log_name.clone())
                                }),
                        )
                        .when_some(container.service_name.clone(), |cell, service| {
                            cell.child(
                                div()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(4.))
                                    .text_size(px(10.))
                                    .text_color(rgb(MUTED))
                                    .bg(alpha(0xffffff, 0.06))
                                    .child(service),
                            )
                        }),
                )
                .child(
                    docker_cell(150.)
                        .font_family(mono_family())
                        .text_color(rgb(0xdce7f0))
                        .child(container.id.clone()),
                )
                .child(
                    docker_cell(220.)
                        .font_family(mono_family())
                        .text_color(rgb(0x2d9cff))
                        .child(div().flex().flex_col().gap(px(2.)).children(
                            port_links(&container.ports).into_iter().enumerate().map(
                                |(i, (label, url))| {
                                    let element =
                                        text(label).id(format!("port-link-{position}-{i}"));
                                    match url {
                                        Some(url) => element
                                            .cursor_pointer()
                                            .hover(|style| style.text_color(rgb(0x67bdff)))
                                            .on_click(move |_, _| platform::open_url(&url)),
                                        None => element.text_color(rgb(MUTED)),
                                    }
                                },
                            ),
                        )),
                )
                .child(
                    docker_cell(220.).text_color(rgb(0x2d9cff)).child(
                        div()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(container.image.clone()),
                    ),
                )
                .child(
                    docker_cell(100.)
                        .gap(px(8.))
                        .child(
                            action_button(
                                format!("container-start-{position}"),
                                "play-fill",
                                !running,
                                acting,
                            )
                            .on_click(run_action(
                                vm,
                                vec![id.clone()],
                                "start",
                            )),
                        )
                        .child(
                            action_button(
                                format!("container-restart-{position}"),
                                "arrow-clockwise",
                                running,
                                acting,
                            )
                            .on_click(run_action(
                                vm,
                                vec![id.clone()],
                                "restart",
                            )),
                        ),
                )
                .on_click(move |_, _| {
                    select.selected_container.set(Some(id.clone()));
                })
        }
    }
}

fn table_head(columns: &[(&'static str, f32)]) -> El {
    div()
        .flex()
        .flex_none()
        .h(px(38.))
        .bg(alpha(0x0a1621, 0.98))
        .text_color(rgb(MUTED))
        .font_weight(FontWeight::MEDIUM)
        .children(
            columns
                .iter()
                .map(|(label, width)| docker_cell(*width).child(*label)),
        )
}

fn data_table(
    header: &[(&'static str, f32)],
    rows: Vec<(String, Vec<String>)>,
    selected: Option<String>,
    empty: &'static str,
    on_select: impl Fn(String) + Clone + 'static,
) -> El {
    let body: Vec<El> = rows
        .into_iter()
        .enumerate()
        .map(|(index, (key, cells))| {
            let on_select = on_select.clone();
            let active = selected.as_deref() == Some(key.as_str());
            div()
                .id(format!("docker-table-row-{index}"))
                .flex()
                .items_center()
                .h(px(39.))
                .cursor_pointer()
                .border_t_1()
                .border_color(alpha(0xffffff, 0.06))
                .text_color(rgb(0xcbd7e2))
                .when(active, |row| row.bg(alpha(BLUE, 0.08)))
                .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                .children(cells.into_iter().enumerate().map(|(column, value)| {
                    docker_cell(header[column].1)
                        .when(column == 1 || column == 2, |cell| {
                            cell.font_family(mono_family())
                        })
                        .child(div().overflow_hidden().text_ellipsis().child(value))
                }))
                .on_click(move |_, _| on_select(key.clone()))
        })
        .collect();
    div()
        .id("docker-table")
        .flex()
        .flex_col()
        .size_full()
        .overflow_y_scroll()
        .child(table_head(header))
        .when(body.is_empty(), |table| {
            table.child(
                div()
                    .py(px(40.))
                    .flex()
                    .justify_center()
                    .text_color(rgb(MUTED))
                    .child(empty),
            )
        })
        .children(body)
}

fn logs_panel(vm: &Rc<DockerViewModel>, name: String) -> El {
    let close = vm.clone();
    div()
        .flex()
        .flex_col()
        .flex_none()
        .max_h(px(320.))
        .border_t_1()
        .border_color(border())
        .bg(alpha(0x08121d, 0.72))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(8.))
                .border_b_1()
                .border_color(alpha(0xffffff, 0.08))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xe6f0fa))
                        .child("Recent Logs"),
                )
                .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(name))
                .child(
                    div()
                        .id("close-logs")
                        .ml_auto()
                        .cursor_pointer()
                        .child(icon_view("x-lg", 12., rgb(MUTED)))
                        .on_click(move |_, _| {
                            close.logs.set(None);
                        }),
                ),
        )
        .child(
            div()
                .id("docker-logs")
                .min_h(px(128.))
                .overflow_y_scroll()
                .p(px(12.))
                .bg(rgb(0x050b12))
                .font_family(mono_family())
                .text_size(px(11.))
                .line_height(px(20.))
                .text_color(rgb(0xdce7f0))
                .child(if vm.logs_loading.get() {
                    "Loading logs...".to_string()
                } else {
                    vm.logs_text.get()
                }),
        )
}

pub fn view(vm: &Rc<DockerViewModel>, _cx: &mut Cx) -> El {
    let loading = vm.loading.get();
    let dashboard = vm.dashboard.get();
    let containers = dashboard
        .as_ref()
        .map(|d| d.containers.as_slice())
        .unwrap_or_default();
    let images = dashboard
        .as_ref()
        .map(|d| d.images.as_slice())
        .unwrap_or_default();
    let running = containers.iter().filter(|c| c.running).count();
    let is_running = dashboard.as_ref().is_some_and(|d| d.running);
    let stats = vec![
        stat_card(
            "Engine",
            if is_running { "Running" } else { "Offline" },
            if is_running { GREEN } else { ORANGE },
            dashboard
                .as_ref()
                .and_then(|d| {
                    d.server_version
                        .clone()
                        .map(|v| format!("Server {v}"))
                        .or(d.version.clone())
                })
                .unwrap_or_else(|| "Docker CLI".into()),
            24.,
        ),
        stat_card(
            "Containers",
            containers.len().to_string(),
            0xe6f0fa,
            format!("{running} running, {} stopped", containers.len() - running),
            24.,
        ),
        stat_card(
            "Images",
            images.len().to_string(),
            BLUE,
            "Local image cache",
            24.,
        ),
        stat_card(
            "Docker CLI",
            if dashboard.as_ref().is_some_and(|d| d.installed) {
                "Installed"
            } else {
                "Missing"
            },
            0xe6f0fa,
            dashboard
                .as_ref()
                .and_then(|d| d.version.clone())
                .unwrap_or_else(|| "Not detected".into()),
            18.,
        ),
    ];
    let refresh = refresh_button("docker-refresh", loading, "Loading").on_click({
        let vm = vm.clone();
        move |_, _| vm.load()
    });
    let tab = vm.tab.get();
    let subtitle = [
        "Containers from docker ps -a",
        "Images from docker images",
        "Private registry repositories and tags",
        "Remote Docker over SSH",
    ][tab];
    let tabs = div().flex().gap(px(4.)).children((0..4).map(|index| {
        let vm = vm.clone();
        underline_tab(format!("docker-tab-{index}"), TABS[index], tab == index)
            .h(px(32.))
            .px(px(12.))
            .on_click(move |_, _| {
                vm.tab.set(index);
            })
    }));
    let host = vm.host.get();
    let rows = container_rows(vm, containers);
    let total = containers.len();
    let shown = rows
        .iter()
        .filter(|r| matches!(r, Row::Container { .. }))
        .count();
    let controls = top_controls(vm, tab, loading, host.as_deref(), shown, total);
    let body = match tab {
        0 | 3 if tab == 0 || host.is_some() => {
            let list = if rows.is_empty() {
                div()
                    .py(px(40.))
                    .flex()
                    .justify_center()
                    .text_color(rgb(MUTED))
                    .child(if loading {
                        "Loading containers..."
                    } else {
                        "No Docker containers found."
                    })
            } else {
                let count = rows.len();
                let vm = vm.clone();
                let dashboard = dashboard.clone();
                uniform_list("docker-rows", count, 44., move |range| {
                    range
                        .map(|i| container_row(&vm, dashboard.as_deref(), &rows[i], i))
                        .collect()
                })
                .flex_1()
                .min_h_0()
            };
            let logs = vm.logs.get().map(|(_, name)| logs_panel(vm, name));
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(table_head(&CONTAINER_COLUMNS))
                .child(list)
                .children(logs)
        }
        1 => {
            let filter = vm.image_filter.value().trim().to_lowercase();
            let image_rows = images
                .iter()
                .filter(|i| {
                    filter.is_empty()
                        || [&i.repository, &i.tag, &i.id, &i.size]
                            .iter()
                            .any(|v| v.to_lowercase().contains(&filter))
                })
                .map(|i| {
                    (
                        i.id.clone(),
                        vec![
                            i.repository.clone(),
                            i.tag.clone(),
                            i.id.clone(),
                            i.size.clone(),
                            i.created.clone(),
                        ],
                    )
                })
                .collect();
            let select = vm.clone();
            data_table(
                &[
                    ("Repository", 240.),
                    ("Tag", 140.),
                    ("Image ID", 160.),
                    ("Size", 120.),
                    ("Created", 200.),
                ],
                image_rows,
                vm.selected_image.get(),
                "No Docker images found.",
                move |key| {
                    select.selected_image.set(Some(key));
                },
            )
        }
        2 => {
            let filter = vm.registry_filter.value().trim().to_lowercase();
            let registry_rows = vm
                .registry_images
                .get()
                .iter()
                .filter(|i| {
                    filter.is_empty()
                        || i.repository.to_lowercase().contains(&filter)
                        || i.tags.iter().any(|t| t.to_lowercase().contains(&filter))
                })
                .map(|i| {
                    (
                        i.repository.clone(),
                        vec![i.repository.clone(), i.tags.join(", ")],
                    )
                })
                .collect();
            let select = vm.clone();
            data_table(
                &[("Repository", 320.), ("Tags", 420.)],
                registry_rows,
                vm.selected_registry.get(),
                "No registry images loaded.",
                move |key| {
                    select.selected_registry.set(Some(key));
                },
            )
        }
        _ => div()
            .flex()
            .justify_center()
            .p(px(24.))
            .text_color(rgb(MUTED))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .max_w(px(420.))
                    .child(icon_view("hdd-network", 28., rgb(0x2d9cff)))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xe6f0fa))
                            .child("Remote Docker Target"),
                    )
                    .child("Enter an SSH target above to list containers on a remote host."),
            ),
    };
    let top = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .child(heading("Docker Resources"))
                        .child(div().text_color(rgb(MUTED)).child(subtitle)),
                )
                .child(tabs),
        )
        .child(controls);
    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .child(page_header(
            "Docker",
            "Containers, images, and Docker engine status",
            &vm.app.message.get(),
            &vm.error.get(),
            refresh,
            stats,
        ))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .child(list_card(top, body))
                .child(aside(vm, tab)),
        )
}

fn top_controls(
    vm: &Rc<DockerViewModel>,
    tab: usize,
    loading: bool,
    host: Option<&str>,
    shown: usize,
    total: usize,
) -> El {
    match tab {
        0 => {
            let only_running = vm.only_running.get();
            let toggle = vm.clone();
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .child(filter_input(&vm.filter, Some(420.), 36.))
                .child(
                    div()
                        .id("docker-only-running")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(32.))
                        .cursor_pointer()
                        .text_color(rgb(0xe6f0fa))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .w(px(36.))
                                .h(px(20.))
                                .rounded_full()
                                .px(px(2.))
                                .bg(if only_running {
                                    rgb(0x1596ff)
                                } else {
                                    rgb(0x4b5965)
                                })
                                .when(only_running, |track| track.justify_end())
                                .child(div().size(px(16.)).rounded_full().bg(rgb(0xffffff))),
                        )
                        .child("Only show running containers")
                        .on_click(move |_, _| {
                            toggle.only_running.set(!toggle.only_running.get());
                        }),
                )
                .child(
                    div()
                        .ml_auto()
                        .text_color(rgb(MUTED))
                        .child(format!("{shown} / {total}")),
                )
        }
        1 => div()
            .flex()
            .child(filter_input(&vm.image_filter, None, 32.)),
        2 => {
            let list = vm.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .child(form_input(&vm.registry_url).h(px(32.))),
                        )
                        .child(div().w(px(160.)).child(form_input(&vm.registry_user)))
                        .child(div().w(px(160.)).child(form_input(&vm.registry_password)))
                        .child(
                            button(
                                "registry-list",
                                Some("cloud-arrow-down"),
                                if vm.registry_loading.get() {
                                    "Loading"
                                } else {
                                    "List"
                                },
                            )
                            .h(px(32.))
                            .on_click(move |_, _| list.list_registry()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(filter_input(&vm.registry_filter, None, 32.))
                        .child(
                            div()
                                .text_color(rgb(MUTED))
                                .child(format!("{} images", vm.registry_images.get().len())),
                        ),
                )
        }
        _ => {
            let connect = vm.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_color(rgb(MUTED))
                        .child(icon_view("hdd-network", 15., rgb(MUTED)))
                        .child("Current command")
                        .child(
                            div()
                                .font_family(mono_family())
                                .text_color(rgb(0x7ea1bb))
                                .child(
                                    host.map(|h| format!("ssh {h} docker ps"))
                                        .unwrap_or_else(|| "Enter a remote target".into()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(div().flex_1().child(form_input(&vm.host_input)))
                        .child(
                            button(
                                "docker-connect",
                                Some("terminal"),
                                if loading { "Connecting" } else { "Connect" },
                            )
                            .h(px(32.))
                            .on_click(move |_, _| connect.connect_host()),
                        ),
                )
        }
    }
}

fn aside(vm: &Rc<DockerViewModel>, tab: usize) -> El {
    let dashboard = vm.dashboard.get();
    let (title, subtitle) = match tab {
        0 | 3 => (
            "Container Actions",
            if tab == 3 {
                "Choose where Docker operations run."
            } else {
                "Inspect and manage selected Docker resources."
            },
        ),
        1 => (
            "Image Details",
            "Inspect and manage selected Docker resources.",
        ),
        _ => (
            "Registry Image Details",
            "Inspect private registry repositories and tags.",
        ),
    };
    let acting = vm.acting.get();
    let body = match tab {
        0 | 3 => {
            let selected = vm.selected_container.get();
            let container = dashboard.as_ref().and_then(|d| {
                d.containers
                    .iter()
                    .find(|c| Some(&c.id) == selected.as_ref())
            });
            match container {
                None => div().child(empty_hint("Select a container.")),
                Some(container) => container_details(vm, container, acting),
            }
        }
        1 => {
            let selected = vm.selected_image.get();
            let image = dashboard
                .as_ref()
                .and_then(|d| d.images.iter().find(|i| Some(&i.id) == selected.as_ref()));
            match image {
                None => div().child(empty_hint("Select an image.")),
                Some(image) => {
                    let id = image.id.clone();
                    let name = format!("{}:{}", image.repository, image.tag);
                    let vm = vm.clone();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(details_list(
                            88.,
                            vec![
                                ("Repository", image.repository.clone(), false),
                                ("Tag", image.tag.clone(), false),
                                ("Image ID", image.id.clone(), true),
                                ("Size", image.size.clone(), false),
                                ("Created", image.created.clone(), false),
                            ],
                        ))
                        .child(
                            aside_button("image-remove", "trash3", "Remove image", !acting, true)
                                .on_click(move |_, _| {
                                    let id = id.clone();
                                    let remove = vm.clone();
                                    vm.app.ask(Confirm {
                                        heading: "Remove image",
                                        title: format!("Remove {name}?"),
                                        message: "The image will be deleted from the Docker host."
                                            .into(),
                                        detail: None,
                                        label: "Remove".into(),
                                        icon: "trash3",
                                        color: 0xff4b43,
                                        action: Box::new(move |_| remove.remove_image(id.clone())),
                                    });
                                }),
                        )
                }
            }
        }
        _ => {
            let selected = vm.selected_registry.get();
            let images = vm.registry_images.get();
            match images
                .iter()
                .find(|i| Some(&i.repository) == selected.as_ref())
            {
                None => div().child(empty_hint("Select a registry image.")),
                Some(image) => div().flex().flex_col().gap(px(12.)).child(details_list(
                    88.,
                    vec![
                        ("Repository", image.repository.clone(), false),
                        ("Tags", image.tags.join(", "), false),
                    ],
                )),
            }
        }
    };
    aside_card(330., title, subtitle, body)
}

fn container_details(vm: &Rc<DockerViewModel>, container: &DockerContainer, acting: bool) -> El {
    let id = container.id.clone();
    let remove_name = container.name.clone();
    let running = container.running;
    let remove_vm = vm.clone();
    let remove_id = id.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(summary_box(
            "Selected Container",
            &container.name,
            &container.image,
            18.,
        ))
        .child(details_list(
            78.,
            vec![
                ("State", container.state.clone(), false),
                (
                    "Parent",
                    container
                        .parent_name
                        .clone()
                        .unwrap_or_else(|| "Standalone".into()),
                    false,
                ),
                (
                    "Service",
                    container.service_name.clone().unwrap_or_else(|| "-".into()),
                    false,
                ),
                ("Status", container.status.clone(), false),
                ("Ports", container.ports.clone(), true),
                ("ID", container.id.clone(), true),
            ],
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    aside_button(
                        "docker-start",
                        "play-fill",
                        "Start",
                        !running && !acting,
                        false,
                    )
                    .on_click(run_action(vm, vec![id.clone()], "start")),
                )
                .child(
                    aside_button(
                        "docker-stop",
                        "stop-fill",
                        "Stop",
                        running && !acting,
                        false,
                    )
                    .on_click(run_action(vm, vec![id.clone()], "stop")),
                )
                .child(
                    aside_button(
                        "docker-restart",
                        "arrow-clockwise",
                        "Restart",
                        running && !acting,
                        false,
                    )
                    .on_click(run_action(vm, vec![id], "restart")),
                )
                .child(
                    aside_button("docker-remove", "trash3", "Remove container", !acting, true)
                        .on_click(move |_, _| {
                            let id = remove_id.clone();
                            let remove = remove_vm.clone();
                            remove_vm.app.ask(Confirm {
                                heading: "Remove container",
                                title: format!("Remove {remove_name}?"),
                                message: "The container and its writable layer will be deleted."
                                    .into(),
                                detail: None,
                                label: "Remove".into(),
                                icon: "trash3",
                                color: 0xff4b43,
                                action: Box::new(move |_| remove.remove_container(id.clone())),
                            });
                        }),
                ),
        )
}
