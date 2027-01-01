use super::common::*;
use super::*;
use crate::ui::theme::*;
use gpui_component::input::InputState;

const TABS: [&str; 4] = ["Containers", "Images", "Registry", "Remote"];

pub struct State {
    pub dashboard: Option<DockerDashboard>,
    pub loading: bool,
    pub error: String,
    pub tab: usize,
    pub host: Option<String>,
    pub host_input: Entity<InputState>,
    pub filter: Entity<InputState>,
    pub filter_text: String,
    pub only_running: bool,
    pub image_filter: Entity<InputState>,
    pub image_text: String,
    pub registry_url: Entity<InputState>,
    pub registry_user: Entity<InputState>,
    pub registry_password: Entity<InputState>,
    pub registry_filter: Entity<InputState>,
    pub registry_text: String,
    pub registry_images: Vec<DockerRegistryImage>,
    pub registry_loading: bool,
    pub selected_container: Option<String>,
    pub selected_image: Option<String>,
    pub selected_registry: Option<String>,
    pub collapsed: HashSet<String>,
    pub checked: HashSet<String>,
    pub logs: Option<(String, String)>,
    pub logs_loading: bool,
    pub acting: bool,
    scroll: UniformListScrollHandle,
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<Prism>) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Prism>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        Self {
            dashboard: None,
            loading: false,
            error: String::new(),
            tab: 0,
            host: None,
            host_input: input("Enter SSH target or IP, e.g. andy@192.168.7.175", window, cx),
            filter: input("Search", window, cx),
            filter_text: String::new(),
            only_running: false,
            image_filter: input("Filter by repository, tag, image id, size...", window, cx),
            image_text: String::new(),
            registry_url: input("https://registry.example.com", window, cx),
            registry_user: input("Username", window, cx),
            registry_password: cx.new(|cx| InputState::new(window, cx).placeholder("Password or token").masked(true)),
            registry_filter: input("Filter by repository or tag...", window, cx),
            registry_text: String::new(),
            registry_images: vec![],
            registry_loading: false,
            selected_container: None,
            selected_image: None,
            selected_registry: None,
            collapsed: HashSet::new(),
            checked: HashSet::new(),
            logs: None,
            logs_loading: false,
            acting: false,
            scroll: UniformListScrollHandle::new(),
        }
    }
}

pub fn store_filter(this: &mut Prism, text: String) {
    this.docker.filter_text = text;
}

pub fn store_image_filter(this: &mut Prism, text: String) {
    this.docker.image_text = text;
}

pub fn store_registry_filter(this: &mut Prism, text: String) {
    this.docker.registry_text = text;
}

enum Row {
    Group { key: String, name: String, ids: Vec<String>, running: bool },
    Container { index: usize, child: bool },
}

fn port_links(ports: &str) -> Vec<(String, Option<String>)> {
    ports
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty() && !entry.starts_with(":::") && !entry.starts_with("[::]"))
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

impl Prism {
    pub(super) fn load_docker(&mut self, cx: &mut Context<Self>) {
        self.docker.loading = true;
        self.docker.error.clear();
        let host = self.docker.host.clone();
        self.job_result(cx, move |_| commands::get_docker_dashboard(host), |this, result, _| {
            this.docker.loading = false;
            match result {
                Ok(dashboard) => {
                    if let Some(error) = &dashboard.error {
                        this.docker.error = error.clone();
                    }
                    this.docker.dashboard = Some(dashboard);
                }
                Err(error) => this.docker.error = error.message,
            }
        });
    }

    fn docker_action(&mut self, ids: Vec<String>, action: &'static str, cx: &mut Context<Self>) {
        if self.docker.acting || ids.is_empty() {
            return;
        }
        self.docker.acting = true;
        let host = self.docker.host.clone();
        self.job_result(
            cx,
            move |_| {
                for id in ids {
                    commands::run_docker_container_action(id, action.into(), host.clone())?;
                }
                Ok(())
            },
            move |this, result, cx| {
                this.docker.acting = false;
                match result {
                    Ok(()) => {
                        this.message = format!("Container {action} completed.");
                        this.load_docker(cx);
                    }
                    Err(error) => this.docker.error = error.message,
                }
            },
        );
    }

    pub(super) fn remove_container(&mut self, id: String, cx: &mut Context<Self>) {
        self.docker_action(vec![id], "remove", cx);
    }

    pub(super) fn remove_image(&mut self, id: String, cx: &mut Context<Self>) {
        self.docker.acting = true;
        let host = self.docker.host.clone();
        self.job_result(cx, move |_| commands::remove_docker_image(id, host), |this, result, cx| {
            this.docker.acting = false;
            match result {
                Ok(_) => {
                    this.message = "Image removed.".into();
                    this.load_docker(cx);
                }
                Err(error) => this.docker.error = error.message,
            }
        });
    }

    fn show_logs(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        self.docker.logs = Some((id.clone(), name));
        self.docker.logs_loading = true;
        self.docker_logs_text.clear();
        let host = self.docker.host.clone();
        self.job_result(cx, move |_| commands::get_docker_container_logs(id, host), |this, result, _| {
            this.docker.logs_loading = false;
            match result {
                Ok(text) => this.docker_logs_text = text,
                Err(error) => this.docker_logs_text = error.message,
            }
        });
    }

    fn list_registry(&mut self, cx: &mut Context<Self>) {
        let request = DockerRegistryRequest {
            registry: self.docker.registry_url.read(cx).value().trim().to_string(),
            username: self.docker.registry_user.read(cx).value().to_string(),
            password: self.docker.registry_password.read(cx).value().to_string(),
        };
        if request.registry.is_empty() {
            return;
        }
        self.docker.registry_loading = true;
        self.docker.error.clear();
        self.job_result(cx, move |_| commands::list_docker_registry_images(request), |this, result, _| {
            this.docker.registry_loading = false;
            match result {
                Ok(images) => this.docker.registry_images = images,
                Err(error) => this.docker.error = error.message,
            }
        });
    }

    fn connect_host(&mut self, cx: &mut Context<Self>) {
        let host = self.docker.host_input.read(cx).value().trim().to_string();
        self.docker.host = (!host.is_empty()).then_some(host);
        self.docker.selected_container = None;
        self.load_docker(cx);
    }

    fn container_rows(&self) -> Vec<Row> {
        let Some(dashboard) = &self.docker.dashboard else { return vec![] };
        let filter = self.docker.filter_text.trim().to_lowercase();
        let visible: Vec<usize> = dashboard
            .containers
            .iter()
            .enumerate()
            .filter(|(_, c)| !self.docker.only_running || c.running)
            .filter(|(_, c)| {
                filter.is_empty()
                    || [&c.name, &c.id, &c.image, &c.ports, &c.state, &c.status]
                        .iter()
                        .any(|value| value.to_lowercase().contains(&filter))
                    || c.parent_name.as_deref().unwrap_or("").to_lowercase().contains(&filter)
            })
            .map(|(index, _)| index)
            .collect();
        let mut rows = vec![];
        let mut parents: Vec<String> = vec![];
        for index in &visible {
            if let Some(parent) = &dashboard.containers[*index].parent_name {
                if !parents.contains(parent) {
                    parents.push(parent.clone());
                }
            }
        }
        for parent in parents {
            let members: Vec<usize> = visible
                .iter()
                .copied()
                .filter(|i| dashboard.containers[*i].parent_name.as_ref() == Some(&parent))
                .collect();
            rows.push(Row::Group {
                key: parent.clone(),
                name: parent.clone(),
                ids: members.iter().map(|i| dashboard.containers[*i].id.clone()).collect(),
                running: members.iter().any(|i| dashboard.containers[*i].running),
            });
            if !self.docker.collapsed.contains(&parent) {
                rows.extend(members.into_iter().map(|index| Row::Container { index, child: true }));
            }
        }
        rows.extend(
            visible
                .into_iter()
                .filter(|i| dashboard.containers[*i].parent_name.is_none())
                .map(|index| Row::Container { index, child: false }),
        );
        rows
    }

    fn docker_cell(&self, width: f32) -> Div {
        let mut cell = div().flex().items_center().h_full().px(px(12.)).overflow_hidden().whitespace_nowrap();
        cell.style().flex_grow = Some(width);
        cell.style().flex_shrink = Some(1.);
        cell.style().flex_basis = Some(px(width).into());
        cell
    }

    fn container_row(&self, row: &Row, position: usize, cx: &mut Context<Self>) -> AnyElement {
        let dashboard = self.docker.dashboard.as_ref();
        let base = div()
            .id(("docker-row", position))
            .flex()
            .items_center()
            .h(px(44.))
            .w_full()
            .cursor_pointer()
            .border_t_1()
            .border_color(alpha(0xffffff, 0.08))
            .hover(|style| style.bg(alpha(0xffffff, 0.05)))
            .text_color(rgb(0xcbd7e2));
        let acting = self.docker.acting;
        let dot = |running: bool| icon_view(if running { "circle-fill" } else { "circle" }, 12., rgb(if running { 0x00b8a9 } else { 0x7ea1bb }));
        let action_button = |id: (&'static str, usize), name: &'static str, enabled: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|style| style.bg(alpha(0xffffff, 0.08)))
                .when(!enabled || acting, |button| button.opacity(0.4).cursor_default())
                .child(icon_view(name, 17., rgb(0x2d9cff)))
        };
        match row {
            Row::Group { key, name, ids, running } => {
                let expanded = !self.docker.collapsed.contains(key);
                let toggle_key = key.clone();
                let start_ids = ids.clone();
                let restart_ids = ids.clone();
                let all_checked = ids.iter().all(|id| self.docker.checked.contains(id));
                let group_ids = ids.clone();
                let running = *running;
                base.child(self.docker_cell(40.).justify_center().child(Self::check(all_checked)).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if all_checked {
                            for id in &group_ids { this.docker.checked.remove(id); }
                        } else {
                            this.docker.checked.extend(group_ids.iter().cloned());
                        }
                        cx.notify();
                        cx.stop_propagation();
                    }),
                ))
                .child(self.docker_cell(40.).justify_center().child(icon_view(if expanded { "chevron-down" } else { "chevron-right" }, 12., rgb(0x2d9cff))))
                .child(self.docker_cell(40.).justify_center().child(dot(running)))
                .child(self.docker_cell(260.).font_weight(FontWeight::SEMIBOLD).text_size(px(13.)).child(name.clone()))
                .child(self.docker_cell(150.).child("-"))
                .child(self.docker_cell(220.))
                .child(self.docker_cell(220.))
                .child(
                    self.docker_cell(100.).gap(px(8.))
                        .child(action_button(("group-start", position), "play-fill", !running).on_click(cx.listener(move |this, _, _, cx| {
                            this.docker_action(start_ids.clone(), "start", cx);
                            cx.stop_propagation();
                        })))
                        .child(action_button(("group-restart", position), "arrow-clockwise", running).on_click(cx.listener(move |this, _, _, cx| {
                            this.docker_action(restart_ids.clone(), "restart", cx);
                            cx.stop_propagation();
                        }))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.docker.collapsed.remove(&toggle_key) {
                        this.docker.collapsed.insert(toggle_key.clone());
                    }
                    cx.notify();
                }))
                .into_any_element()
            }
            Row::Container { index, child } => {
                let Some(container) = dashboard.and_then(|d| d.containers.get(*index)) else {
                    return div().into_any_element();
                };
                let id = container.id.clone();
                let selected = self.docker.selected_container.as_deref() == Some(container.id.as_str());
                let checked = self.docker.checked.contains(&container.id);
                let log_id = container.id.clone();
                let log_name = container.name.clone();
                let check_id = container.id.clone();
                let start_id = container.id.clone();
                let restart_id = container.id.clone();
                let running = container.running;
                base.when(selected, |row| row.bg(alpha(BLUE, 0.08)))
                    .child(self.docker_cell(40.).justify_center().child(Self::check(checked)).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if !this.docker.checked.remove(&check_id) {
                                this.docker.checked.insert(check_id.clone());
                            }
                            cx.notify();
                            cx.stop_propagation();
                        }),
                    ))
                    .child(self.docker_cell(40.))
                    .child(self.docker_cell(40.).justify_center().child(dot(running)))
                    .child(
                        self.docker_cell(260.).gap(px(8.)).when(*child, |cell| cell.pl(px(36.))).child(
                            div()
                                .id(("container-name", position))
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .text_color(rgb(0xe6f0fa))
                                .cursor_pointer()
                                .hover(|style| style.text_color(rgb(0x67bdff)))
                                .child(container.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.show_logs(log_id.clone(), log_name.clone(), cx);
                                    cx.stop_propagation();
                                })),
                        )
                        .when_some(container.service_name.clone(), |cell, service| {
                            cell.child(div().px(px(6.)).py(px(2.)).rounded(px(4.)).text_size(px(10.)).text_color(rgb(MUTED)).bg(alpha(0xffffff, 0.06)).child(service))
                        }),
                    )
                    .child(self.docker_cell(150.).font_family(mono_family()).text_color(rgb(0xdce7f0)).child(container.id.clone()))
                    .child(
                        self.docker_cell(220.).font_family(mono_family()).text_color(rgb(0x2d9cff)).child(
                            div().flex().flex_col().gap(px(2.)).children(
                                port_links(&container.ports).into_iter().enumerate().map(|(i, (label, url))| {
                                    let element = div().id(("port-link", position * 16 + i)).child(label);
                                    match url {
                                        Some(url) => element
                                            .cursor_pointer()
                                            .hover(|style| style.text_color(rgb(0x67bdff)))
                                            .on_click(move |_, _, cx| {
                                                cx.open_url(&url);
                                                cx.stop_propagation();
                                            })
                                            .into_any_element(),
                                        None => element.text_color(rgb(MUTED)).into_any_element(),
                                    }
                                }),
                            ),
                        ),
                    )
                    .child(self.docker_cell(220.).text_color(rgb(0x2d9cff)).child(div().overflow_hidden().text_ellipsis().child(container.image.clone())))
                    .child(
                        self.docker_cell(100.).gap(px(8.))
                            .child(action_button(("container-start", position), "play-fill", !running).on_click(cx.listener(move |this, _, _, cx| {
                                this.docker_action(vec![start_id.clone()], "start", cx);
                                cx.stop_propagation();
                            })))
                            .child(action_button(("container-restart", position), "arrow-clockwise", running).on_click(cx.listener(move |this, _, _, cx| {
                                this.docker_action(vec![restart_id.clone()], "restart", cx);
                                cx.stop_propagation();
                            }))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.docker.selected_container = Some(id.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            }
        }
    }

    fn check(checked: bool) -> Div {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(16.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(0x7ea1bb))
            .when(checked, |box_| box_.bg(rgb(0x2d9cff)).child(icon_view("check", 12., rgb(0xffffff))))
    }

    fn data_table(
        &self,
        header: Vec<(&'static str, f32)>,
        rows: Vec<(String, Vec<String>)>,
        selected: Option<String>,
        empty: &'static str,
        on_select: impl Fn(&mut Self, String, &mut Context<Self>) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let head = div()
            .flex()
            .flex_none()
            .h(px(38.))
            .bg(alpha(0x0a1621, 0.98))
            .text_color(rgb(MUTED))
            .font_weight(FontWeight::MEDIUM)
            .children(header.iter().map(|(label, width)| self.docker_cell(*width).child(*label)));
        let body: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(index, (key, cells))| {
                let on_select = on_select.clone();
                let active = selected.as_deref() == Some(key.as_str());
                div()
                    .id(("docker-table-row", index))
                    .flex()
                    .items_center()
                    .h(px(39.))
                    .cursor_pointer()
                    .border_t_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .text_color(rgb(0xcbd7e2))
                    .when(active, |row| row.bg(alpha(BLUE, 0.08)))
                    .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                    .children(cells.into_iter().enumerate().map(|(column, text)| {
                        self.docker_cell(header[column].1)
                            .when(column == 1 || column == 2, |cell| cell.font_family(mono_family()))
                            .child(div().overflow_hidden().text_ellipsis().child(text))
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        on_select(this, key.clone(), cx);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .id("docker-table")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .child(head)
            .when(body.is_empty(), |table| {
                table.child(div().py(px(40.)).flex().justify_center().text_color(rgb(MUTED)).child(empty))
            })
            .children(body)
            .into_any_element()
    }

    pub(super) fn render_docker(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        let loading = self.docker.loading;
        let dashboard = self.docker.dashboard.clone();
        let containers = dashboard.as_ref().map(|d| d.containers.clone()).unwrap_or_default();
        let images = dashboard.as_ref().map(|d| d.images.clone()).unwrap_or_default();
        let running = containers.iter().filter(|c| c.running).count();
        let is_running = dashboard.as_ref().is_some_and(|d| d.running);
        let stats = vec![
            stat_card(
                "Engine",
                if is_running { "Running" } else { "Offline" }.into(),
                if is_running { GREEN } else { ORANGE },
                dashboard
                    .as_ref()
                    .and_then(|d| d.server_version.clone().map(|v| format!("Server {v}")).or(d.version.clone()))
                    .unwrap_or_else(|| "Docker CLI".into()),
                24.,
            ),
            stat_card("Containers", containers.len().to_string(), 0xe6f0fa, format!("{running} running, {} stopped", containers.len() - running), 24.),
            stat_card("Images", images.len().to_string(), BLUE, "Local image cache".into(), 24.),
            stat_card(
                "Docker CLI",
                if dashboard.as_ref().is_some_and(|d| d.installed) { "Installed" } else { "Missing" }.into(),
                0xe6f0fa,
                dashboard.as_ref().and_then(|d| d.version.clone()).unwrap_or_else(|| "Not detected".into()),
                18.,
            ),
        ];
        let refresh = refresh_button("docker-refresh", loading, "Loading").on_click(cx.listener(|this, _, _, cx| {
            this.load_docker(cx);
            cx.notify();
        }));
        let tab = self.docker.tab;
        let subtitle = ["Containers from docker ps -a", "Images from docker images", "Private registry repositories and tags", "Remote Docker over SSH"][tab];
        let tabs = div().flex().gap(px(4.)).children((0..4).map(|index| {
            underline_tab(("docker-tab", index), TABS[index], tab == index)
                .h(px(32.))
                .px(px(12.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.docker.tab = index;
                    cx.notify();
                }))
        }));
        let host = self.docker.host.clone();
        let only_running = self.docker.only_running;
        let rows = self.container_rows();
        let total = containers.len();
        let shown = rows.iter().filter(|r| matches!(r, Row::Container { .. })).count();
        let top_controls: Div = match tab {
            0 => div()
                .flex()
                .items_center()
                .gap(px(16.))
                .child(filter_input(&self.docker.filter, Some(420.), 36.))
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
                                .bg(if only_running { rgb(0x1596ff) } else { rgb(0x4b5965) })
                                .when(only_running, |track| track.justify_end())
                                .child(div().size(px(16.)).rounded_full().bg(rgb(0xffffff))),
                        )
                        .child("Only show running containers")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.docker.only_running = !this.docker.only_running;
                            cx.notify();
                        })),
                )
                .child(div().ml_auto().text_color(rgb(MUTED)).child(format!("{shown} / {total}"))),
            1 => div().child(filter_input(&self.docker.image_filter, None, 32.)),
            2 => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(div().flex_1().child(form_input(&self.docker.registry_url).h(px(32.))))
                        .child(div().w(px(160.)).child(form_input(&self.docker.registry_user)))
                        .child(div().w(px(160.)).child(form_input(&self.docker.registry_password)))
                        .child(
                            button("registry-list", Some("cloud-arrow-down"), if self.docker.registry_loading { "Loading" } else { "List" })
                                .h(px(32.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.list_registry(cx);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(filter_input(&self.docker.registry_filter, None, 32.))
                        .child(div().text_color(rgb(MUTED)).child(format!("{} images", self.docker.registry_images.len()))),
                ),
            _ => div()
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
                        .child(div().font_family(mono_family()).text_color(rgb(0x7ea1bb)).child(
                            host.as_ref().map(|h| format!("ssh {h} docker ps")).unwrap_or_else(|| "Enter a remote target".into()),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(div().flex_1().child(form_input(&self.docker.host_input)))
                        .child(
                            button("docker-connect", Some("terminal"), if loading { "Connecting" } else { "Connect" })
                                .h(px(32.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.connect_host(cx);
                                    cx.notify();
                                })),
                        ),
                ),
        };
        let image_filter = self.docker.image_text.trim().to_lowercase();
        let image_rows: Vec<(String, Vec<String>)> = images
            .iter()
            .filter(|i| {
                image_filter.is_empty()
                    || [&i.repository, &i.tag, &i.id, &i.size].iter().any(|v| v.to_lowercase().contains(&image_filter))
            })
            .map(|i| (i.id.clone(), vec![i.repository.clone(), i.tag.clone(), i.id.clone(), i.size.clone(), i.created.clone()]))
            .collect();
        let registry_filter = self.docker.registry_text.trim().to_lowercase();
        let registry_rows: Vec<(String, Vec<String>)> = self
            .docker
            .registry_images
            .iter()
            .filter(|i| registry_filter.is_empty() || i.repository.to_lowercase().contains(&registry_filter) || i.tags.iter().any(|t| t.to_lowercase().contains(&registry_filter)))
            .map(|i| (i.repository.clone(), vec![i.repository.clone(), i.tags.join(", ")]))
            .collect();
        let body: AnyElement = match tab {
            0 | 3 if tab == 0 || host.is_some() => {
                let header = [("", 40.), ("", 40.), ("", 40.), ("Name", 260.), ("Container ID", 150.), ("Port(s)", 220.), ("Image", 220.), ("Actions", 100.)];
                let head = div().flex().flex_none().h(px(38.)).bg(alpha(0x0a1621, 0.98)).text_color(rgb(MUTED)).font_weight(FontWeight::MEDIUM).children(
                    header.iter().map(|(label, width)| self.docker_cell(*width).child(*label)),
                );
                let list: AnyElement = if rows.is_empty() {
                    div()
                        .py(px(40.))
                        .flex()
                        .justify_center()
                        .text_color(rgb(MUTED))
                        .child(if loading { "Loading containers..." } else { "No Docker containers found." })
                        .into_any_element()
                } else {
                    let count = rows.len();
                    uniform_list(
                        "docker-rows",
                        count,
                        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                            let rows = this.container_rows();
                            range.map(|i| this.container_row(&rows[i], i, cx)).collect()
                        }),
                    )
                    .track_scroll(self.docker.scroll.clone())
                    .flex_1()
                    .min_h_0()
                    .into_any_element()
                };
                let logs = self.docker.logs.clone().map(|(_, name)| {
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
                                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xe6f0fa)).child("Recent Logs"))
                                .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(name))
                                .child(
                                    div()
                                        .id("close-logs")
                                        .ml_auto()
                                        .cursor_pointer()
                                        .child(icon_view("x-lg", 12., rgb(MUTED)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.docker.logs = None;
                                            cx.notify();
                                        })),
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
                                .child(if self.docker.logs_loading { "Loading logs...".to_string() } else { self.docker_logs_text.clone() }),
                        )
                });
                div().flex().flex_col().size_full().child(head).child(list).children(logs).into_any_element()
            }
            1 => self.data_table(
                vec![("Repository", 240.), ("Tag", 140.), ("Image ID", 160.), ("Size", 120.), ("Created", 200.)],
                image_rows,
                self.docker.selected_image.clone(),
                "No Docker images found.",
                |this, key, _| this.docker.selected_image = Some(key),
                cx,
            ),
            2 => self.data_table(
                vec![("Repository", 320.), ("Tags", 420.)],
                registry_rows,
                self.docker.selected_registry.clone(),
                "No registry images loaded.",
                |this, key, _| this.docker.selected_registry = Some(key),
                cx,
            ),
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
                        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xe6f0fa)).child("Remote Docker Target"))
                        .child("Enter an SSH target above to list containers on a remote host."),
                )
                .into_any_element(),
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
                    .child(div().child(heading("Docker Resources")).child(div().text_color(rgb(MUTED)).child(subtitle)))
                    .child(tabs),
            )
            .child(top_controls);
        let aside = self.docker_aside(cx);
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
                &self.message,
                &self.docker.error,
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
                    .child(aside),
            )
            .into_any_element()
    }

    fn docker_aside(&mut self, cx: &mut Context<Self>) -> Div {
        let tab = self.docker.tab;
        let dashboard = self.docker.dashboard.clone();
        let (title, subtitle) = match tab {
            0 | 3 => ("Container Actions", if tab == 3 { "Choose where Docker operations run." } else { "Inspect and manage selected Docker resources." }),
            1 => ("Image Details", "Inspect and manage selected Docker resources."),
            _ => ("Registry Image Details", "Inspect private registry repositories and tags."),
        };
        let acting = self.docker.acting;
        let body: Div = match tab {
            0 | 3 => {
                let container = dashboard
                    .as_ref()
                    .and_then(|d| d.containers.iter().find(|c| Some(&c.id) == self.docker.selected_container.as_ref()))
                    .cloned();
                match container {
                    None => div().child(empty_hint("Select a container.")),
                    Some(container) => {
                        let id = container.id.clone();
                        let (start, stop, restart, remove) = (id.clone(), id.clone(), id.clone(), id.clone());
                        let remove_name = container.name.clone();
                        let running = container.running;
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(summary_box("Selected Container", container.name.clone(), container.image.clone(), 18.))
                            .child(details_list(
                                78.,
                                vec![
                                    ("State", container.state.clone(), false),
                                    ("Parent", container.parent_name.clone().unwrap_or_else(|| "Standalone".into()), false),
                                    ("Service", container.service_name.clone().unwrap_or_else(|| "-".into()), false),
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
                                    .child(aside_button("docker-start", "play-fill", "Start", !running && !acting, false).on_click(
                                        cx.listener(move |this, _, _, cx| this.docker_action(vec![start.clone()], "start", cx)),
                                    ))
                                    .child(aside_button("docker-stop", "stop-fill", "Stop", running && !acting, false).on_click(
                                        cx.listener(move |this, _, _, cx| this.docker_action(vec![stop.clone()], "stop", cx)),
                                    ))
                                    .child(aside_button("docker-restart", "arrow-clockwise", "Restart", running && !acting, false).on_click(
                                        cx.listener(move |this, _, _, cx| this.docker_action(vec![restart.clone()], "restart", cx)),
                                    ))
                                    .child(aside_button("docker-remove", "trash3", "Remove container", !acting, true).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.confirm = Some(Confirm {
                                                heading: "Remove container",
                                                title: format!("Remove {remove_name}?"),
                                                message: "The container and its writable layer will be deleted.".into(),
                                                detail: None,
                                                label: "Remove".into(),
                                                icon: "trash3",
                                                color: 0xff4b43,
                                                action: ConfirmAction::RemoveContainer(remove.clone()),
                                            });
                                            cx.notify();
                                        }),
                                    )),
                            )
                    }
                }
            }
            1 => {
                let image = dashboard
                    .as_ref()
                    .and_then(|d| d.images.iter().find(|i| Some(&i.id) == self.docker.selected_image.as_ref()))
                    .cloned();
                match image {
                    None => div().child(empty_hint("Select an image.")),
                    Some(image) => {
                        let id = image.id.clone();
                        let name = format!("{}:{}", image.repository, image.tag);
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
                            .child(aside_button("image-remove", "trash3", "Remove image", !acting, true).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.confirm = Some(Confirm {
                                        heading: "Remove image",
                                        title: format!("Remove {name}?"),
                                        message: "The image will be deleted from the Docker host.".into(),
                                        detail: None,
                                        label: "Remove".into(),
                                        icon: "trash3",
                                        color: 0xff4b43,
                                        action: ConfirmAction::RemoveImage(id.clone()),
                                    });
                                    cx.notify();
                                }),
                            ))
                    }
                }
            }
            _ => match self.docker.registry_images.iter().find(|i| Some(&i.repository) == self.docker.selected_registry.as_ref()).cloned() {
                None => div().child(empty_hint("Select a registry image.")),
                Some(image) => div().flex().flex_col().gap(px(12.)).child(details_list(
                    88.,
                    vec![("Repository", image.repository.clone(), false), ("Tags", image.tags.join(", "), false)],
                )),
            },
        };
        aside_card(330., title, subtitle, body)
    }
}
