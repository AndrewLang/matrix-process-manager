//! The Command Center screen.

use crate::ui::{
    kit::*,
    theme::*,
    view_models::ConsoleViewModel,
    views::common::{mono_family, select},
};
use std::{cell::Cell, rc::Rc};

const PANELS: [&str; 2] = ["console-output-a", "console-output-b"];
const PADDING: f32 = 12.;

pub fn view(vm: &Rc<ConsoleViewModel>, cx: &mut Cx) -> El {
    vm.update_geometry(cx.width(), cx.height());
    let running = vm.running();
    if !running && cx.is_focused(&vm.command) {
        cx.blur();
    }
    if vm.refocus.replace(false) && running {
        cx.focus_input(&vm.command);
    }
    // Any focused text field takes the keyboard from the terminal.
    if cx.focused.is_some() {
        vm.terminal_focused.set(false);
    }
    let scroll = vm.scroll_pending.replace(false);
    let mut outputs = div()
        .flex()
        .flex_1()
        .min_h_0()
        .gap(px(8.))
        .child(output_panel(vm, 0, scroll, cx));
    if vm.split.get() {
        outputs = outputs.child(output_panel(vm, 1, scroll, cx));
    }
    vm.tab_bounds.borrow_mut().clear();
    let preview = vm.drag_preview();
    let unfocus = vm.clone();
    let measured = vm.clone();
    div()
        .id("console")
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .on_mouse_down(move |_, _| unfocus.terminal_focused.set(false))
        .child(
            canvas(move |_, bounds| {
                measured
                    .origin
                    .set((bounds.origin().x(), bounds.origin().y()));
            })
            .absolute()
            .inset_0(),
        )
        .child(header(vm, running))
        .child(toolbar(vm))
        .child(outputs)
        .child(input_row(vm, running))
        .when_some(preview, |root, (title, x, y)| {
            root.child(drag_preview(title, x, y))
        })
}

fn header(vm: &Rc<ConsoleViewModel>, running: bool) -> El {
    let chooser = vm.clone();
    let shells = select(
        &vm.app,
        "console-shell",
        vm.selected_shell_label(),
        &ConsoleViewModel::shell_labels(),
        32.,
        move |index, _| chooser.set_shell(index),
    )
    .when(running, |select| select.opacity(0.56));
    let toggle = vm.clone();
    let session_button = if running {
        button("console-stop", None, "Stop")
            .border_color(alpha(RED, 0.38))
            .bg(alpha(RED, 0.08))
            .text_color(rgb(RED))
            .on_click(move |_, _| toggle.stop_active())
    } else {
        button("console-start", None, "Start")
            .border_color(alpha(BLUE, 0.4))
            .bg(alpha(BLUE, 0.12))
            .text_color(rgb(0x1d9bff))
            .on_click(move |_, _| toggle.start_terminal())
    };
    card().flex_none().p(px(12.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(page_title(
                "Command Center",
                "Cross-platform terminal session with streamed output.",
            ))
            .child(
                div()
                    .ml_auto()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .bg(alpha(0xffffff, 0.06))
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(vm.status()),
            )
            .child(shells)
            .child(session_button.h(px(32.)).rounded(px(6.))),
    )
}

fn console_button(
    vm: &Rc<ConsoleViewModel>,
    id: &str,
    icon_name: Option<&str>,
    label: &str,
    action: fn(&ConsoleViewModel),
) -> El {
    let vm = vm.clone();
    let icon = match icon_name {
        Some(name) => icon_view(name, 12., rgb(0xdfe8f1)),
        None => div().size(px(12.)).flex_none(),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(if icon_name.is_some() { 6. } else { 0. }))
        .h(px(32.))
        .px(px(8.))
        .rounded(px(4.))
        .border_1()
        .border_color(border())
        .bg(alpha(0xffffff, 0.05))
        .text_color(rgb(0xdfe8f1))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(|style| style.bg(alpha(0xffffff, 0.09)))
        .child(icon)
        .child(label)
        .on_click(move |_, _| action(&vm))
}

fn toolbar(vm: &Rc<ConsoleViewModel>) -> El {
    let tabs = vm.tabs();
    let many = tabs.len() > 1;
    let tabs = div()
        .id("console-tabs")
        .flex()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .overflow_x_scroll()
        .children(tabs.into_iter().map(|tab| {
            let bounds_vm = vm.clone();
            let drag_vm = vm.clone();
            let select_vm = vm.clone();
            let close_vm = vm.clone();
            let bounds_id = tab.id.clone();
            let drag_id = tab.id.clone();
            let select_id = tab.id.clone();
            let close_id = tab.id.clone();
            div()
                .id(format!("console-tab-{}", tab.id))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(32.))
                .max_w(px(192.))
                .px(px(8.))
                .rounded(px(4.))
                .border_1()
                .cursor_pointer()
                .border_color(if tab.active {
                    alpha(BLUE, 0.35)
                } else {
                    alpha(0, 0.)
                })
                .bg(if tab.active {
                    alpha(BLUE, 0.12)
                } else {
                    alpha(0, 0.)
                })
                .text_color(rgb(0xcbd7e2))
                .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                .child(
                    canvas(move |_, bounds| {
                        bounds_vm.tab_bounds.borrow_mut().push((
                            bounds_id,
                            [
                                bounds.origin().x(),
                                bounds.origin().y(),
                                bounds.size().width(),
                                bounds.size().height(),
                            ],
                        ));
                    })
                    .absolute()
                    .inset_0(),
                )
                .child(icon_view("terminal", 13., rgb(0xcbd7e2)))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(tab.title),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(4.))
                        .rounded(px(4.))
                        .bg(alpha(0xffffff, 0.06))
                        .text_size(px(10.))
                        .text_color(rgb(MUTED))
                        .child("drag"),
                )
                .when(many, |element| {
                    element.child(
                        div()
                            .id(format!("console-tab-close-{close_id}"))
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded(px(4.))
                            .hover(|style| style.bg(alpha(0xffffff, 0.1)))
                            .child("×")
                            .on_click(move |_, _| close_vm.close_session(close_id.clone())),
                    )
                })
                .on_drag(move |drag, _| drag_vm.drag_tab(&drag_id, drag))
                .on_click(move |_, _| select_vm.select_session(&select_id))
        }));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x050b12, 0.7))
        .child(tabs)
        .child(console_button(
            vm,
            "console-duplicate",
            Some("copy"),
            "Duplicate",
            ConsoleViewModel::start_terminal,
        ))
        .child(console_button(
            vm,
            "console-split",
            Some("layout-split"),
            "Split",
            ConsoleViewModel::toggle_split,
        ))
        .child(console_button(
            vm,
            "console-command",
            Some("clipboard"),
            "Command",
            ConsoleViewModel::copy_command,
        ))
        .child(console_button(
            vm,
            "console-output",
            Some("clipboard-data"),
            "Output",
            ConsoleViewModel::copy_output,
        ))
        .child(console_button(
            vm,
            "console-export",
            Some("download"),
            "Export",
            ConsoleViewModel::export_session,
        ))
        .child(console_button(
            vm,
            "console-import",
            None,
            "Import",
            ConsoleViewModel::import_session,
        ))
        .child(console_button(
            vm,
            "console-clear",
            Some("eraser"),
            "Clear",
            ConsoleViewModel::clear_output,
        ))
}

fn output_panel(vm: &Rc<ConsoleViewModel>, index: usize, scroll: bool, cx: &mut Cx) -> El {
    let settings = vm.app.settings();
    let background = alpha(
        match settings.terminal_theme.as_str() {
            "midnight" => 0x0b1021,
            "slate" => 0x202c38,
            _ => 0x050b12,
        },
        f32::from(settings.terminal_opacity) / 100.,
    );
    let size = settings.terminal_font_size;
    let line_height = size * 1.625;
    let family = vm.font_family();
    let id = PANELS[index];
    let scroll_id = format!("{id}-scroll");
    if scroll && vm.follows(index) {
        cx.scroll_to_bottom(&scroll_id);
    }
    let output = vm.output();
    // The visible top and bottom of the panel, measured as it paints.
    let viewport = Rc::new(Cell::new((0., 0.)));
    let content = if output.lines.is_empty() {
        vm.record_scroll(index, 0., true);
        div()
            .h_full()
            .min_h(px(240.))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(MUTED))
            .child("Start a shell to begin.")
    } else {
        let vm = vm.clone();
        let viewport = viewport.clone();
        let lines = output.lines;
        let cursor = output.cursor;
        let cell = vm.cell_width();
        let height = lines.len() as f32 * line_height;
        canvas(move |painter, bounds| {
            let (left, top) = (bounds.origin().x(), bounds.origin().y());
            let (view_top, view_bottom) = viewport.get();
            let first = ((view_top - top) / line_height).floor().max(0.) as usize;
            for (row, line) in lines.iter().enumerate().skip(first) {
                let y = top + row as f32 * line_height;
                if y >= view_bottom {
                    break;
                }
                let mut x = left;
                for span in line {
                    let weight = if span.bold {
                        FontWeight::BOLD
                    } else {
                        FontWeight::Regular
                    };
                    let style = text_style(Some(family), weight);
                    painter.text(x, y, &span.text, size, line_height, style, rgb(span.color));
                    x += text_width(&span.text, size, style);
                }
            }
            if let Some((row, column)) = cursor {
                let (offset, width, thickness) = match settings.terminal_cursor_style.as_str() {
                    "underline" => (line_height - 2., cell, 2.),
                    "bar" => (0., 2., line_height),
                    _ => (0., cell, line_height),
                };
                painter.fill_rect(
                    rect(
                        left + f32::from(column) * cell,
                        top + row as f32 * line_height + offset,
                        width,
                        thickness,
                    ),
                    alpha(CYAN, 0.5),
                );
            }
            vm.record_scroll(
                index,
                view_top - top,
                top + height + PADDING <= view_bottom + 2.,
            );
        })
        .w_full()
        .h(px(height))
    };
    let focus = vm.clone();
    div()
        .id(id)
        .relative()
        .flex()
        .flex_col()
        .h_full()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(background)
        .child(
            canvas(move |_, bounds| {
                let top = bounds.origin().y();
                viewport.set((top, top + bounds.size().height()));
            })
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .id(scroll_id)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(PADDING))
                .font_family(family)
                .text_size(px(size))
                .line_height(px(line_height))
                .on_mouse_down(move |_, _| focus.terminal_focused.set(true))
                .child(content),
        )
}

fn input_row(vm: &Rc<ConsoleViewModel>, running: bool) -> El {
    let field = if running {
        input(&vm.command).h_full().w_full()
    } else {
        let value = vm.command.value();
        div()
            .flex()
            .items_center()
            .h_full()
            .px(px(12.))
            .text_size(px(14.))
            .text_color(rgb(MUTED))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(if value.is_empty() {
                vm.command.placeholder()
            } else {
                value
            })
    };
    div()
        .relative()
        .flex_none()
        .when_some(suggestion_popup(vm), |row, popup| row.child(popup))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_h(px(40.))
                .px(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(border())
                .bg(alpha(0x050b12, 0.96))
                .font_family(mono_family())
                .when(!running, |row| row.opacity(0.6))
                .child(div().text_color(rgb(GREEN)).child("$"))
                .child(div().flex_1().min_w_0().h(px(32.)).child(field))
                .when(vm.loading.get(), |row| {
                    row.child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child("searching"),
                    )
                }),
        )
}

fn one_line(value: impl IntoEl) -> El {
    div()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .child(value)
}

fn stat(label: &str, value: String) -> El {
    div()
        .flex_1()
        .min_w_0()
        .px(px(8.))
        .py(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(alpha(0xffffff, 0.08))
        .bg(alpha(0xffffff, 0.05))
        .child(
            div()
                .text_size(px(10.))
                .text_color(rgb(MUTED))
                .child(label.to_uppercase()),
        )
        .child(one_line(value).mt(px(2.)).text_color(rgb(0xe2edf6)))
}

fn section(title: &str, rows: Vec<(String, String, u32)>) -> El {
    div()
        .mt(px(12.))
        .child(
            div()
                .mb(px(6.))
                .text_size(px(10.))
                .text_color(rgb(MUTED))
                .child(title.to_uppercase()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(rows.into_iter().map(|(name, description, color)| {
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(4.))
                        .bg(alpha(0xffffff, 0.05))
                        .child(div().min_w(px(80.)).text_color(rgb(color)).child(name))
                        .child(one_line(description).min_w_0())
                })),
        )
}

fn suggestion_popup(vm: &Rc<ConsoleViewModel>) -> Option<El> {
    let suggestions = vm.suggestions.get();
    let selected = vm.selected.get().min(suggestions.len().saturating_sub(1));
    let active = suggestions.get(selected)?;
    let or_none = |description: &Option<String>| {
        description
            .clone()
            .unwrap_or_else(|| "No description".into())
    };
    let options: Vec<(String, String, u32)> = active
        .options
        .iter()
        .map(|o| {
            let mut name = o.name.clone();
            if let Some(short) = &o.short_name {
                name = format!("{short}, {name}");
            }
            if o.takes_value {
                name.push_str(" <value>");
            }
            (name, or_none(&o.description), 0x8cc8ff)
        })
        .collect();
    let arguments: Vec<(String, String, u32)> = active
        .arguments
        .iter()
        .map(|a| {
            let name = format!("{}{}", a.name, if a.required { " *" } else { "" });
            (name, or_none(&a.description), 0xffd166)
        })
        .collect();
    let rows = suggestions.iter().enumerate().map(|(index, suggestion)| {
        let vm = vm.clone();
        let icon_name = suggestion
            .icon
            .trim_start_matches("bi ")
            .trim_start_matches("bi-");
        div()
            .id(format!("suggestion-{index}"))
            .flex()
            .flex_none()
            .gap(px(8.))
            .px(px(10.))
            .py(px(8.))
            .cursor_pointer()
            .when(index == selected, |row| row.bg(alpha(0xffffff, 0.1)))
            .hover(|style| style.bg(alpha(0xffffff, 0.08)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.1))
                    .bg(alpha(0xffffff, 0.06))
                    .child(icon_view(icon_name, 11., rgb(0x8cc8ff))),
            )
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                one_line(suggestion.label.clone())
                                    .min_w_0()
                                    .text_color(rgb(0xe2edf6)),
                            )
                            .when(suggestion.frequently_used, |row| {
                                row.child(badge("frequent", 0x67df9b))
                            })
                            .when(suggestion.recently_used, |row| {
                                row.child(badge("recent", 0x8cc8ff))
                            }),
                    )
                    .child(
                        one_line(
                            suggestion
                                .description
                                .clone()
                                .unwrap_or_else(|| suggestion.command_line.clone()),
                        )
                        .mt(px(2.))
                        .text_size(px(11.))
                        .text_color(rgb(MUTED)),
                    ),
            )
            .on_click(move |_, cx| vm.accept_suggestion(index, cx))
    });
    let detail = div()
        .id("suggestion-detail")
        .flex_1()
        .min_w_0()
        .overflow_y_scroll()
        .p(px(12.))
        .text_size(px(11.))
        .text_color(rgb(MUTED))
        .child(
            one_line(active.command_line.clone())
                .text_size(px(12.))
                .text_color(rgb(0xe2edf6)),
        )
        .child(
            div().mt(px(4.)).child(
                active
                    .description
                    .clone()
                    .unwrap_or_else(|| "No description indexed".into()),
            ),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .mt(px(12.))
                .child(stat("Usage", active.usage_count.to_string()))
                .child(stat(
                    "Option",
                    active
                        .options
                        .first()
                        .map_or_else(|| "-".into(), |o| o.name.clone()),
                ))
                .child(stat(
                    "Argument",
                    active
                        .arguments
                        .first()
                        .map_or_else(|| "-".into(), |a| a.name.clone()),
                )),
        )
        .when(!options.is_empty(), |panel| {
            panel.child(section("Options", options))
        })
        .when(!arguments.is_empty(), |panel| {
            panel.child(section("Arguments", arguments))
        })
        .child(section(
            "Example",
            vec![(
                active
                    .examples
                    .first()
                    .map_or_else(|| active.command_line.clone(), |e| e.command_line.clone()),
                String::new(),
                0xe2edf6,
            )],
        ));
    Some(
        div().absolute().bottom(px(48.)).left_0().right_0().child(
            div()
                .flex()
                .max_h(px(400.))
                .overflow_hidden()
                .rounded(px(6.))
                .border_1()
                .border_color(border())
                .bg(alpha(0x060e16, 0.98))
                .font_family(mono_family())
                .occlude()
                .child(
                    div()
                        .id("suggestion-list")
                        .flex()
                        .flex_col()
                        .w(relative(0.48))
                        .overflow_y_scroll()
                        .border_r_1()
                        .border_color(border())
                        .py(px(4.))
                        .children(rows),
                )
                .child(detail),
        ),
    )
}

fn drag_preview(title: String, x: f32, y: f32) -> El {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .deferred()
        .px(px(10.))
        .py(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(alpha(BLUE, 0.35))
        .bg(alpha(0x0a1621, 0.98))
        .text_color(rgb(0xcbd7e2))
        .child(title)
}
