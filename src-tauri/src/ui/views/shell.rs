//! The window: title bar, sidebar, status bar, overlays and the current screen.

use super::{common::*, console, dashboard, docker, network, performance, ports, processes};
use super::{settings_dialog, ssh, startup, storage, system};
use crate::ui::{
    fmt,
    kit::*,
    platform,
    theme::*,
    view_models::{Confirm, PrismLook, ShellViewModel},
};
use gaf::{BindError, View, ViewBuilder};
use std::rc::Rc;

const TITLE_HEIGHT: f32 = 48.;
/// The width Windows' caption buttons take at the top right.
const CAPTION_BUTTONS: f32 = 138.;

/// Prism's own look.
pub struct ShellView;

impl View<PrismLook> for ShellView {
    fn build(&self, view: &mut ViewBuilder<'_, PrismLook>) -> Result<(), BindError> {
        let vm = view.view_models()?.view_model::<ShellViewModel>();
        view.add(Surface::new("Prism", Rc::new(ShellScreen { vm })))?;
        Ok(())
    }
}

struct ShellScreen {
    vm: Rc<ShellViewModel>,
}

impl Screen for ShellScreen {
    fn render(&self, cx: &mut Cx) -> El {
        let vm = &self.vm;
        let app = &vm.app;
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
            .child(title_bar(vm, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(sidebar(vm))
                            .child(splitter(vm))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .child(content(vm, cx)),
                            ),
                    )
                    .child(footer(vm)),
            );
        if app.menu.get().is_some() {
            let app = app.clone();
            root = root.child(
                div()
                    .id("menu-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(move |_, _| {
                        app.menu.set(None);
                    }),
            );
        }
        if vm.palette_open.get() {
            root = root.child(palette(vm));
        }
        if vm.settings_dialog.open.get() {
            root = root.child(settings_dialog::view(&vm.settings_dialog, cx));
        }
        if let Some(confirm) = app.confirm.get() {
            root = root.child(confirm_dialog(vm, &confirm));
        }
        if let Some(overlay) = storage::overlay(&vm.storage) {
            root = root.child(overlay);
        }
        if let Some(toast) = toast(vm) {
            root = root.child(toast);
        }
        root
    }

    fn key(&self, key: &KeyPress, cx: &mut Cx) -> bool {
        let vm = &self.vm;
        if vm.app.view.get() == "console"
            && !vm.palette_open.get()
            && !vm.settings_dialog.open.get()
            && vm.console.key(key, cx)
        {
            return true;
        }
        if key.control && key.key == "k" {
            let open = !vm.palette_open.get();
            vm.palette_open.set(open);
            if open {
                vm.palette_query.set_value("");
                cx.focus_input(&vm.palette_query);
            } else {
                cx.blur();
            }
            true
        } else if key.key == "escape" {
            vm.close_overlays();
            cx.blur();
            true
        } else if cfg!(all(windows, debug_assertions))
            && key.control
            && key.shift
            && key.key == "s"
        {
            vm.capture_screenshot();
            true
        } else {
            false
        }
    }
}

fn content(vm: &Rc<ShellViewModel>, cx: &mut Cx) -> El {
    match vm.app.view.get().as_str() {
        "processes" => processes::view(&vm.processes, cx),
        "performance" => performance::view(&vm.performance, cx),
        "storage" => storage::view(&vm.storage, cx),
        "ports" => ports::view(&vm.ports, cx),
        "network" => network::view(&vm.network, cx),
        "docker" => docker::view(&vm.docker, cx),
        "ssh" => ssh::view(&vm.ssh, cx),
        "startup" => startup::view(&vm.startup, cx),
        "system" => system::view(&vm.system, cx),
        "console" => console::view(&vm.console, cx),
        _ => dashboard::view(&vm.dashboard, cx),
    }
}

fn title_bar(vm: &Rc<ShellViewModel>, cx: &Cx) -> El {
    let search_width = 460f32.min(cx.width() - 430.).max(200.);
    let mac = cfg!(target_os = "macos");
    let shortcut = if mac { "⌘ K" } else { "Ctrl K" };
    let soft = alpha(0xffffff, 0.1);
    let action = |id: &str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .h_full()
            .w(px(46.))
            .cursor_pointer()
            .hover(move |style| style.bg(soft))
    };
    let logo = match embedded("img/logo.png", 20.) {
        Some(image) => img(image).size(px(20.)),
        None => div(),
    };
    let settings = vm.settings_dialog.clone();
    let mut bar = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(TITLE_HEIGHT))
        .border_b_1()
        .border_color(border())
        .bg(alpha(0x060e16, 0.82));
    if !mac {
        bar = bar.child(
            div()
                .absolute()
                .left(px(8.))
                .top_0()
                .flex()
                .items_center()
                .gap(px(4.))
                .h_full()
                .when_some(embedded("img/app-icon.png", 28.), |row, image| {
                    row.child(img(image).size(px(28.)).rounded(px(5.)))
                })
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .child("Prism"),
                ),
        );
    }
    bar.child(
        div()
            .id("title-search")
            .occlude()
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
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(input(&vm.processes.search).h_full().w_full()),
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
            .top_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .h_full()
            .child(
                div()
                    .flex()
                    .h_full()
                    .child(
                        action("matrix-republic")
                            .child(logo)
                            .on_click(|_, _| platform::open_url("https://matrixrepublic.net/")),
                    )
                    .child(
                        action("sponsor")
                            .child(icon_view("github", 14., rgb(0xb8c4cf)))
                            .on_click(|_, _| {
                                platform::open_url("https://github.com/sponsors/AndrewLang")
                            }),
                    )
                    .child(
                        action("settings")
                            .child(icon_view("gear", 14., rgb(0xb8c4cf)))
                            .on_click(move |_, _| settings.open()),
                    ),
            )
            .child(div().w(px(if mac { 8. } else { CAPTION_BUTTONS - 10. })).flex_none()),
    )
}

fn nav_item(id: &str, icon_name: &str, label: &str, active: bool) -> El {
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
        .text_color(if active {
            rgb(0x2aa4ff)
        } else {
            rgb(0xc6d2dd)
        })
        .when(active, |item| item.bg(active_background()))
        .when(!active, |item| {
            item.hover(|style| style.bg(alpha(0xffffff, 0.06)))
        })
        .child(
            div()
                .flex()
                .justify_center()
                .w(px(24.))
                .child(icon_view(icon_name, 16., rgb(0x1d9bff))),
        )
        .child(label)
}

fn section_label(label: &str) -> El {
    div()
        .px(px(8.))
        .pb(px(8.))
        .text_size(px(11.))
        .text_color(rgb(0x7f91a4))
        .child(label)
}

fn sidebar(vm: &Rc<ShellViewModel>) -> El {
    let active_view = vm.app.view.get();
    let snapshot = vm.monitor.snapshot();
    let name = snapshot
        .as_ref()
        .and_then(|s| s.windows_info.device_name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "My Workstation".into());
    let uptime = snapshot
        .as_ref()
        .map(|s| fmt::duration(s.cpu_info.uptime_seconds))
        .unwrap_or_else(|| "Loading...".into());
    let overview = vm
        .visible_nav()
        .into_iter()
        .map(|(id, label, icon_name)| {
            let vm = vm.clone();
            nav_item(&format!("nav-{id}"), icon_name, label, active_view == id).on_click(
                move |_, _| {
                    let current = vm.app.view.get() == id;
                    vm.app.navigate(id);
                    if current {
                        vm.refresh();
                    }
                },
            )
        });
    let tools = vm.enabled_tools().into_iter().map(|tool| {
        let vm = vm.clone();
        let id = tool.id;
        nav_item(&format!("tool-{id}"), tool.icon, tool.label, false)
            .on_click(move |_, _| vm.open_tool(id))
    });
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(vm.app.settings().sidebar_width))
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
                .flex_shrink_0()
                .gap(px(4.))
                .child(section_label("OVERVIEW"))
                .children(overview),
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
                .child(section_label("TOOLS"))
                .children(tools),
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

fn splitter(vm: &Rc<ShellViewModel>) -> El {
    let app = vm.app.clone();
    div()
        .id("sidebar-splitter")
        .relative()
        .w(px(4.))
        .h_full()
        .flex_none()
        .cursor_col_resize()
        .hover(|style| style.bg(alpha(BLUE, 0.35)))
        .on_drag(move |drag, _| {
            let width = drag.x.clamp(120., 280.);
            app.update_settings(|settings| settings.sidebar_width = width);
            if drag.phase == DragPhase::End {
                app.save_settings();
            }
        })
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(2.))
                .h_full()
                .w(px(1.))
                .bg(border()),
        )
}

fn footer(vm: &Rc<ShellViewModel>) -> El {
    let monitor = &vm.monitor;
    let percents = monitor.metric_percents();
    let details = monitor.metric_details();
    let total = monitor
        .snapshot()
        .map(|s| s.total_processes)
        .unwrap_or_default();
    let item = |value: String| div().ml(px(22.)).child(value);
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
                .when_some(monitor.system_drive(), |row, drive| {
                    let color = if drive.low() { RED } else { 0xa8b5c2 };
                    row.child(icon_view("device-hdd", 12., rgb(color)))
                        .child(div().text_color(rgb(color)).child(drive.summary()))
                }),
        )
        .child(item(format!("Processes: {total}")))
        .child(item(format!("CPU: {:.0}%", percents[0])))
        .child(item(format!("Memory: {:.0}%", percents[2])))
        .child(item(format!("Disk: {}", details[3])))
        .child(item(format!("Network: {}", details[4])))
        .child(item(format!("Local IP: {}", monitor.local_ip())))
}

fn palette(vm: &Rc<ShellViewModel>) -> El {
    let items = vm.palette_items();
    let submit = vm.clone();
    vm.palette_query.on_submit(move |cx| {
        if let Some(item) = submit.palette_items().into_iter().next() {
            submit.run_palette_item(item);
            cx.blur();
        }
    });
    let close = vm.clone();
    let rows = items.iter().enumerate().map(|(index, item)| {
        let vm = vm.clone();
        let item = *item;
        div()
            .id(format!("palette-item-{index}"))
            .flex()
            .flex_none()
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
                    .child(icon_view(item.icon, 14., rgb(0x1d9bff))),
            )
            .child(item.label)
            .on_click(move |_, cx| {
                vm.run_palette_item(item);
                cx.blur();
            })
    });
    div()
        .id("palette-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .on_mouse_down(move |_, cx| {
            close.close_overlays();
            cx.blur();
        })
        .child(
            popup()
                .id("palette")
                .absolute()
                .top(px(56.))
                .left_0()
                .right_0()
                .mx_auto()
                .w(px(560.))
                .overflow_hidden()
                .on_mouse_down(|_, _| {})
                .child(
                    div()
                        .h(px(48.))
                        .px(px(16.))
                        .border_b_1()
                        .border_color(border())
                        .child(input(&vm.palette_query).h_full().w_full()),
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
                        .children(rows),
                ),
        )
}

fn confirm_dialog(vm: &Rc<ShellViewModel>, confirm: &crate::ui::mvvm::Shared<Confirm>) -> El {
    let color = confirm.color;
    let cancel = vm.app.clone();
    let close = vm.app.clone();
    let accept = vm.app.clone();
    let accepted = confirm.clone();
    let detail = confirm.detail.clone();
    dialog_backdrop().child(
        popup()
            .w(px(420.))
            .child(dialog_header(confirm.heading, move |_, _| {
                close.confirm.set(None);
            }))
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
                                    .child(icon_view(confirm.icon, 14., rgb(color))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .gap(px(4.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xf1f6fb))
                                            .child(confirm.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_color(rgb(0x9aacba))
                                            .child(confirm.message.clone()),
                                    )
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
                                    .on_click(move |_, _| {
                                        cancel.confirm.set(None);
                                    }),
                            )
                            .child(
                                button("confirm-ok", None, &confirm.label)
                                    .h(px(32.))
                                    .px(px(16.))
                                    .rounded(px(6.))
                                    .border_color(alpha(color, 0.65))
                                    .bg(alpha(color, 0.18))
                                    .text_color(rgb(color))
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(move |_, cx| {
                                        accept.confirm.set(None);
                                        (accepted.action)(cx);
                                    }),
                            ),
                    ),
            ),
    )
}

fn toast(vm: &Rc<ShellViewModel>) -> Option<El> {
    let (message, color) = match (vm.app.error.get(), vm.app.notice.get()) {
        (Some(error), _) => (error, RED),
        (None, Some(notice)) => (notice, GREEN),
        (None, None) => return None,
    };
    let app = vm.app.clone();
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
                    if color == RED {
                        "exclamation-circle"
                    } else {
                        "check-circle-fill"
                    },
                    14.,
                    rgb(color),
                ))
                .child(div().min_w_0().child(message))
                .on_click(move |_, _| {
                    app.error.set(None);
                    app.notice.set(None);
                }),
        ),
    )
}
