use super::*;
use crate::ui::theme::*;
use gpui_component::input::Input;

#[derive(Clone)]
pub enum PaletteTarget {
    View(&'static str),
    Tool(&'static str),
}

#[derive(Clone)]
pub struct PaletteItem {
    label: String,
    icon: &'static str,
    target: PaletteTarget,
}

impl Prism {
    pub(super) fn palette_items(&self, cx: &App) -> Vec<PaletteItem> {
        let query = self.palette_query.read(cx).value().trim().to_lowercase();
        let mut items: Vec<PaletteItem> = self
            .visible_nav()
            .into_iter()
            .map(|(id, label, icon)| PaletteItem {
                label: label.into(),
                icon,
                target: PaletteTarget::View(id),
            })
            .collect();
        items.extend(self.enabled_tools().into_iter().map(|tool| PaletteItem {
            label: tool.label.into(),
            icon: tool.icon,
            target: PaletteTarget::Tool(tool.id),
        }));
        if query.is_empty() {
            items
        } else {
            items
                .into_iter()
                .filter(|item| item.label.to_lowercase().contains(&query))
                .collect()
        }
    }

    pub(super) fn run_palette_item(
        &mut self,
        item: PaletteItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match item.target {
            PaletteTarget::View(id) => self.navigate(id, window, cx),
            PaletteTarget::Tool(id) => {
                self.palette_open = false;
                self.open_tool(id, cx);
            }
        }
        self.palette_open = false;
        window.focus(&self.focus);
        cx.notify();
    }

    fn visible_nav(&self) -> Vec<(&'static str, &'static str, &'static str)> {
        NAV.iter()
            .copied()
            .filter(|(id, _, _)| *id != "docker" || self.docker_installed)
            .collect()
    }

    fn enabled_tools(&self) -> Vec<&'static Tool> {
        TOOLS
            .iter()
            .filter(|tool| self.settings.tools.iter().any(|id| id == tool.id))
            .collect()
    }

    pub(super) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = !self.palette_open;
        if self.palette_open {
            self.palette_query
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.palette_query
                .update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.focus);
        }
        cx.notify();
    }

    pub(super) fn close_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.settings_open = false;
        self.confirm = None;
        self.processes.view_options = false;
        window.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn render_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let titlebar = self.render_titlebar(window, cx);
        let sidebar = self.render_sidebar(cx);
        let content = self.render_content(window, cx);
        let footer = self.render_footer();
        let mut root = div()
            .id("prism")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(window_background())
            .text_color(rgb(TEXT))
            .text_size(px(12.))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.console_key(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                let modifiers = &event.keystroke.modifiers;
                if (modifiers.control || modifiers.platform) && key == "k" {
                    this.toggle_palette(window, cx);
                    cx.stop_propagation();
                } else if key == "escape" {
                    this.close_overlays(window, cx);
                } else if key == "f6" {
                    this.capture_screenshot(window);
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.resizing_sidebar {
                    this.settings.sidebar_width = f32::from(event.position.x).clamp(120., 280.);
                    cx.notify();
                }
                this.drag_columns(event, cx);
                this.drag_grids(event, cx);
                this.drag_startup(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.save();
                    }
                    this.processes.resizing = None;
                    this.stop_grid_resize();
                    this.startup.resizing = None;
                }),
            )
            .child(titlebar)
            .child(
                // The focus handle stays off the titlebar's ancestors: a focusable ancestor
                // calls prevent_default on mouse down, which stops Windows from dragging the window.
                div()
                    .track_focus(&self.focus)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(sidebar)
                    .child(
                        div()
                            .id("sidebar-splitter")
                            .relative()
                            .w(px(4.))
                            .h_full()
                            .flex_none()
                            .cursor_col_resize()
                            .hover(|style| style.bg(alpha(BLUE, 0.35)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, _| this.resizing_sidebar = true),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(px(2.))
                                    .h_full()
                                    .w(px(1.))
                                    .bg(border()),
                            ),
                    )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .child(content),
                            ),
                    )
                    .child(footer),
            );
        if self.menu.is_some() {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            cx.notify();
                        }),
                    ),
            );
        }
        if self.palette_open {
            root = root.child(self.render_palette(cx));
        }
        if self.settings_open {
            root = root.child(self.render_settings_dialog(window, cx));
        }
        if self.confirm.is_some() {
            root = root.child(self.render_confirm(cx));
        }
        if self.storage.cleaning {
            root = root.child(self.render_cleaning_overlay());
        }
        if let Some(toast) = self.render_toast(cx) {
            root = root.child(toast);
        }
        root.into_any_element()
    }

    fn capture_screenshot(&mut self, window: &Window) {
        #[cfg(windows)]
        match super::super::platform::window_handle(window) {
            Ok(handle) => match commands::capture_app_screenshot(
                handle,
                Some(self.settings.active_view.clone()),
            ) {
                Ok(path) => self.notice = Some(format!("Screenshot saved: {path}")),
                Err(error) => self.fail(error),
            },
            Err(error) => self.fail(CommandError::screenshot_failed(error.to_string())),
        }
        #[cfg(not(windows))]
        {
            let _ = window;
            self.fail(CommandError::screenshot_failed(
                "Use the native Screenshot tool on this platform.",
            ));
        }
    }

    fn render_titlebar(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let width = f32::from(window.bounds().size.width);
        let search_width = 460f32.min(width - 430.).max(200.);
        let shortcut = if cfg!(target_os = "macos") { "⌘ K" } else { "Ctrl K" };
        let stop = |_: &MouseDownEvent, _: &mut Window, cx: &mut App| cx.stop_propagation();
        let action_button = |id: &'static str, hover: Hsla| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .h_full()
                .w(px(46.))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
        };
        let window_button = |id: &'static str, name: &'static str, hover: Hsla| {
            action_button(id, hover).child(icon_view(name, 13., rgb(0xc3ccd5)))
        };
        let soft = alpha(0xffffff, 0.1);
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(48.))
            .border_b_1()
            .border_color(border())
            .bg(alpha(0x060e16, 0.82))
            .window_control_area(WindowControlArea::Drag)
            .when(!cfg!(windows), |bar| {
                bar.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, event: &MouseDownEvent, window, _| {
                        if event.click_count == 2 {
                            window.zoom_window();
                        } else {
                            window.start_window_move();
                        }
                    }),
                )
            })
            .when(!cfg!(target_os = "macos"), |bar| {
                bar.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h_full()
                        .child(
                            img("img/app-icon.png")
                                .size(px(28.))
                                .rounded(px(5.)),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::BOLD)
                                .child("Prism"),
                        ),
                )
            })
            .child(
                div()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, stop)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .w(px(search_width))
                    .h(px(32.))
                    .mt(px(1.))
                    .pl(px(12.))
                    .pr(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(alpha(0x7a99b5, 0.24))
                    .bg(alpha(0x1c2b38, 0.72))
                    .text_color(rgb(0xaebdca))
                    .hover(|style| style.bg(alpha(0x233443, 0.78)))
                    .child(icon_view("search", 14., rgb(0xaebdca)))
                    .child(
                        div().flex_1().min_w_0().h_full().child(
                            Input::new(&self.search)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false)
                                .h_full(),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(20.))
                            .min_w(px(42.))
                            .px(px(8.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(alpha(0x7a99b5, 0.22))
                            .bg(alpha(0xffffff, 0.05))
                            .text_size(px(10.))
                            .text_color(rgb(0x9dacba))
                            .child(shortcut),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h_full()
                    .child(
                        div()
                            .occlude()
                            .flex()
                            .h_full()
                            .on_mouse_down(MouseButton::Left, stop)
                            .child(
                                action_button("matrix-republic", soft)
                                    .child(img("img/logo.png").size(px(20.)))
                                    .on_click(|_, _, cx| cx.open_url("https://matrixrepublic.net/")),
                            )
                            .child(
                                action_button("sponsor", soft)
                                    .child(icon_view("github", 14., rgb(0xb8c4cf)))
                                    .on_click(|_, _, cx| {
                                        cx.open_url("https://github.com/sponsors/AndrewLang")
                                    }),
                            )
                            .child(
                                action_button("settings", soft)
                                    .child(icon_view("gear", 14., rgb(0xb8c4cf)))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_settings(window, cx);
                                    })),
                            ),
                    )
                    .when(cfg!(target_os = "macos"), |bar| bar.child(div().w(px(8.))))
                    .when(!cfg!(target_os = "macos"), |bar| {
                        bar.child(
                            div()
                                .occlude()
                                .flex()
                                .h_full()
                                .on_mouse_down(MouseButton::Left, stop)
                                .child(window_button("minimize", "dash", soft).on_click(cx.listener(
                                    |this, _, window, cx| this.minimize(window, cx),
                                )))
                                .child(window_button("maximize", "square", soft).on_click(|_, window, _| {
                                    window.zoom_window()
                                }))
                                .child(
                                    window_button("close", "x-lg", rgb(0xc42b1c).into())
                                        .on_click(cx.listener(|this, _, window, _| {
                                            this.save();
                                            window.remove_window();
                                        })),
                                ),
                        )
                    }),
            )
    }

    fn minimize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.minimize_to_tray && self._tray.is_none() {
            self.error =
                Some("Cannot minimize to tray because the tray icon is unavailable.".into());
        } else if let Err(error) =
            super::super::platform::minimize(window, cx, self.settings.minimize_to_tray)
        {
            self.fail(CommandError::settings_failed(error.to_string()));
        }
        cx.notify();
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        let active_view = self.settings.active_view.clone();
        let item = |id: SharedString, icon_name: &'static str, label: &'static str, active: bool| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .h(px(36.))
                .px(px(10.))
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(14.))
                .text_color(if active { rgb(0x2aa4ff) } else { rgb(0xc6d2dd) })
                .when(active, |item| item.bg(active_background()))
                .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .w(px(24.))
                        .child(icon_view(icon_name, 16., rgb(0x1d9bff))),
                )
                .child(label)
        };
        let label = |text: &'static str| {
            div()
                .px(px(8.))
                .pb(px(8.))
                .text_size(px(11.))
                .text_color(rgb(0x7f91a4))
                .child(text)
        };
        let name = self
            .snapshot
            .as_ref()
            .and_then(|s| s.windows_info.device_name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "My Workstation".into());
        let uptime = self
            .snapshot
            .as_ref()
            .map(|s| fmt::duration(s.cpu_info.uptime_seconds))
            .unwrap_or_else(|| "Loading...".into());
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.settings.sidebar_width))
            .h_full()
            .min_h_0()
            .overflow_hidden()
            .px(px(12.))
            .pt(px(16.))
            .pb(px(12.))
            .bg(alpha(0x08131e, 0.72))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(label("OVERVIEW"))
                    .children(self.visible_nav().into_iter().map(|(id, text, icon_name)| {
                        item(
                            SharedString::from(format!("nav-{id}")),
                            icon_name,
                            text,
                            active_view == id,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.navigate(id, window, cx)
                        }))
                    })),
            )
            .child(
                div()
                    .mt(px(20.))
                    .pt(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .min_h_0()
                    .overflow_hidden()
                    .border_t_1()
                    .border_color(border())
                    .child(label("TOOLS"))
                    .children(self.enabled_tools().into_iter().map(|tool| {
                        let id = tool.id;
                        item(SharedString::from(format!("tool-{id}")), tool.icon, tool.label, false)
                            .on_click(cx.listener(move |this, _, _, cx| this.open_tool(id, cx)))
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(6.))
                    .px(px(12.))
                    .py(px(14.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border())
                    .bg(alpha(0x10202f, 0.82))
                    .child(icon_view("laptop", 20., rgb(0x65b8ff)))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT))
                            .child(name.to_uppercase()),
                    )
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .child(format!("Uptime: {uptime}")),
                    ),
            )
    }

    fn render_footer(&self) -> Div {
        let percents = self.metric_percents();
        let details = self.metric_details();
        let total = self
            .snapshot
            .as_ref()
            .map(|s| s.total_processes)
            .unwrap_or_default();
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(px(22.))
            .h(px(28.))
            .px(px(14.))
            .border_t_1()
            .border_color(border())
            .bg(alpha(0x07111b, 0.92))
            .text_color(rgb(0xa8b5c2))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .mr_auto()
                    .child(icon_view("check-circle-fill", 12., rgb(GREEN)))
                    .child("All systems operational"),
            )
            .child(div().ml(px(22.)).child(format!("Processes: {total}")))
            .child(div().ml(px(22.)).child(format!("CPU: {:.0}%", percents[0])))
            .child(div().ml(px(22.)).child(format!("Memory: {:.0}%", percents[2])))
            .child(div().ml(px(22.)).child(format!("Disk: {}", details[3])))
            .child(div().ml(px(22.)).child(format!("Network: {}", details[4])))
            .child(div().ml(px(22.)).child(format!("Local IP: {}", self.local_ip())))
    }

    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.settings.active_view.as_str() {
            "dashboard" => self.render_dashboard(cx),
            "processes" => self.render_processes(window, cx),
            "performance" => self.render_performance(window, cx),
            "ports" => self.render_ports(window, cx),
            "network" => self.render_network(window, cx),
            "ssh" => self.render_ssh(window, cx),
            "startup" => self.render_startup(window, cx),
            "storage" => self.render_storage(window, cx),
            "docker" => self.render_docker(window, cx),
            "console" => self.render_console(window, cx),
            "system" => self.render_system(window),
            other => div()
                .p(px(24.))
                .text_color(rgb(MUTED))
                .child(format!("{other} is being ported"))
                .into_any_element(),
        }
    }

    fn render_palette(&mut self, cx: &mut Context<Self>) -> Div {
        let items = self.palette_items(cx);
        div()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_overlays(window, cx)),
            )
            .child(
                popup()
                    .absolute()
                    .top(px(56.))
                    .left_0()
                    .right_0()
                    .mx_auto()
                    .w(px(560.))
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(48.))
                            .px(px(16.))
                            .border_b_1()
                            .border_color(border())
                            .child(
                                Input::new(&self.palette_query)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .h_full(),
                            ),
                    )
                    .child(
                        div()
                            .id("palette-items")
                            .flex()
                            .flex_col()
                            .max_h(px(320.))
                            .overflow_y_scroll()
                            .p(px(6.))
                            .when(items.is_empty(), |list| {
                                list.child(
                                    div()
                                        .px(px(12.))
                                        .py(px(20.))
                                        .flex()
                                        .justify_center()
                                        .text_color(rgb(MUTED))
                                        .child("No matching commands"),
                                )
                            })
                            .children(items.into_iter().enumerate().map(|(index, item)| {
                                let icon_name = item.icon;
                                let label = item.label.clone();
                                div()
                                    .id(("palette-item", index))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .h(px(40.))
                                    .px(px(12.))
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .text_size(px(13.))
                                    .text_color(rgb(0xcbd7e2))
                                    .hover(|style| style.bg(alpha(0xffffff, 0.08)))
                                    .child(
                                        div()
                                            .flex()
                                            .justify_center()
                                            .w(px(20.))
                                            .child(icon_view(icon_name, 14., rgb(0x1d9bff))),
                                    )
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.run_palette_item(item.clone(), window, cx)
                                    }))
                            })),
                    ),
            )
    }

    fn render_confirm(&mut self, cx: &mut Context<Self>) -> Div {
        let (heading_text, title, message, detail, label, icon_name, color) = self
            .confirm
            .as_ref()
            .map(|c| (c.heading, c.title.clone(), c.message.clone(), c.detail.clone(), c.label.clone(), c.icon, c.color))
            .unwrap_or(("", String::new(), String::new(), None, String::new(), "exclamation-triangle", RED));
        self.dialog_backdrop().child(
            popup()
                .w(px(420.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(self.dialog_header(heading_text, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(16.))
                        .p(px(16.))
                        .text_color(rgb(0xcbd7e2))
                        .child(
                            div()
                                .flex()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(36.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(alpha(color, 0.35))
                                        .bg(alpha(color, 0.12))
                                        .child(icon_view(icon_name, 14., rgb(color))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xf1f6fb))
                                                .child(title),
                                        )
                                        .child(div().text_color(rgb(0x9aacba)).child(message))
                                        .when_some(detail, |column, detail| {
                                            column.child(
                                                div()
                                                    .px(px(8.))
                                                    .py(px(4.))
                                                    .rounded(px(4.))
                                                    .border_1()
                                                    .border_color(alpha(0xffffff, 0.08))
                                                    .bg(alpha(0xffffff, 0.05))
                                                    .text_size(px(11.))
                                                    .text_color(rgb(MUTED))
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .child(detail),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(8.))
                                .pt(px(12.))
                                .border_t_1()
                                .border_color(border())
                                .child(
                                    button("confirm-cancel", None, "Cancel")
                                        .h(px(32.))
                                        .px(px(16.))
                                        .bg(alpha(0, 0.))
                                        .rounded(px(6.))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    button("confirm-ok", None, label)
                                        .h(px(32.))
                                        .px(px(16.))
                                        .rounded(px(6.))
                                        .border_color(alpha(color, 0.65))
                                        .bg(alpha(color, 0.18))
                                        .text_color(rgb(color))
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_confirmed(cx);
                                            cx.notify();
                                        })),
                                ),
                        ),
                ),
        )
    }

    pub(super) fn dialog_backdrop(&self) -> Div {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.))
            .bg(alpha(0x000000, 0.45))
            .occlude()
    }

    pub(super) fn dialog_header(&self, title: &str, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(44.))
            .px(px(14.))
            .border_b_1()
            .border_color(border())
            .child(heading(title.to_string()))
            .child(div().flex_1())
            .child(
                div()
                    .id("dialog-close")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(26.))
                    .cursor_pointer()
                    .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                    .child(icon_view("x-lg", 12., rgb(0x9aacba)))
                    .on_click(cx.listener(|this, _, window, cx| this.close_overlays(window, cx))),
            )
    }

    fn render_toast(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let (text, color) = if let Some(error) = &self.error {
            (error.clone(), RED)
        } else if let Some(notice) = &self.notice {
            (notice.clone(), GREEN)
        } else {
            return None;
        };
        Some(
            div().absolute().right(px(16.)).bottom(px(40.)).child(
                popup()
                    .id("toast")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .max_w(px(520.))
                    .px(px(14.))
                    .py(px(10.))
                    .cursor_pointer()
                    .border_color(alpha(color, 0.45))
                    .child(icon_view(
                        if color == RED { "exclamation-circle" } else { "check-circle-fill" },
                        14.,
                        rgb(color),
                    ))
                    .child(div().min_w_0().child(text))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.error = None;
                        this.notice = None;
                        cx.notify();
                    })),
            ),
        )
    }

    pub(super) fn select(
        &self,
        id: &'static str,
        current: &str,
        options: &[&'static str],
        height: f32,
        cx: &mut Context<Self>,
        on_select: impl Fn(&mut Self, usize, &mut Context<Self>) + Clone + 'static,
    ) -> Div {
        let open = self.menu == Some(id);
        let menu = div().absolute().left_0().top(px(height + 4.)).min_w_full().child(
            popup()
                .flex()
                .flex_col()
                .min_w(px(140.))
                .py(px(4.))
                .overflow_hidden()
                .occlude()
                .children(options.iter().enumerate().map(|(index, option)| {
                    let on_select = on_select.clone();
                    div()
                        .id((id, index))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(12.))
                        .cursor_pointer()
                        .whitespace_nowrap()
                        .text_color(if *option == current { rgb(0x2aa4ff) } else { rgb(0xcbd7e2) })
                        .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                        .child(*option)
                        .on_click(cx.listener(move |this, _, _, cx| on_select(this, index, cx)))
                })),
        );
        div()
            .relative()
            .flex_none()
            .child(
                div()
                    .id(id)
                    .relative()
                    .flex()
                    .items_center()
                    .h(px(height))
                    .pl(px(12.))
                    .pr(px(36.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if open { alpha(BLUE, 0.72) } else { border() })
                    .bg(alpha(0x0a1621, 0.86))
                    .text_color(rgb(0xdfe8f1))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .child(current.to_string())
                    .child(
                        div()
                            .absolute()
                            .right(px(11.))
                            .top_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .child(icon_view("chevron-down", 10., rgb(0x7ea1bb))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = if this.menu == Some(id) { None } else { Some(id) };
                        cx.notify();
                    })),
            )
            .when(open, |holder| holder.child(deferred(menu).with_priority(3)))
    }

    pub(super) fn icon_image(&self, url: &str) -> Option<Arc<Image>> {
        self.icons.get(url).cloned()
    }
}
