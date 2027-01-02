use crate::{
    models::StartupApp,
    ui::{kit::*, platform, theme::*, view_models::StartupViewModel, views::common::*},
};
use std::{ops::Range, path::Path, rc::Rc};

const ASIDE_WIDTH: f32 = 286.;
const COMMAND_HEIGHT: f32 = 104.;
const COMMAND_PADDING: (f32, f32) = (12., 4.);
const COMMAND_TEXT: f32 = 14.;
const COMMAND_LINE: f32 = 20.;
/// The aside's width less the borders and paddings around the command text.
const COMMAND_WIDTH: f32 = ASIDE_WIDTH - 2. - 24. - 2. - 2. * COMMAND_PADDING.0;

fn impact_color(impact: &str) -> u32 {
    match impact {
        "High" => RED,
        "Medium" => 0xff9a2e,
        _ => GREEN,
    }
}

fn cell(widths: &[f32], index: usize) -> El {
    let column = &StartupViewModel::COLUMNS[index];
    div()
        .flex()
        .items_center()
        .h_full()
        .px(px(8.))
        .min_w(px(column.min))
        .overflow_hidden()
        .whitespace_nowrap()
        .when(column.right, |cell| cell.justify_end())
        .flex_weight(widths[index])
}

fn startup_row(
    vm: &Rc<StartupViewModel>,
    app: &StartupApp,
    widths: &[f32],
    selected: bool,
    position: usize,
) -> El {
    let name = app.name.clone();
    let location = app.path.clone();
    let image = app
        .icon_data_url
        .as_ref()
        .and_then(|url| vm.monitor.icon(url));
    let enabled = app.status == "Enabled";
    let badge = |value: &str, color: u32, fill| {
        div()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(4.))
            .text_color(rgb(color))
            .bg(fill)
            .child(value)
    };
    let muted = |index: usize, value: &str| {
        cell(widths, index)
            .text_color(rgb(MUTED))
            .child(div().overflow_hidden().text_ellipsis().child(value))
    };
    let select = vm.clone();
    div()
        .id(format!("startup-row-{position}"))
        .flex()
        .items_center()
        .h(px(42.))
        .w_full()
        .cursor_pointer()
        .border_t_1()
        .border_color(alpha(0xffffff, 0.06))
        .text_color(rgb(0xcbd7e2))
        .when(selected, |row| row.bg(alpha(BLUE, 0.12)))
        .hover(|style| style.bg(alpha(0xffffff, 0.05)))
        .child(
            cell(widths, 0)
                .gap(px(8.))
                .child(match image {
                    Some(image) => img(image).size(px(18.)).flex_none(),
                    None => icon_view("app-indicator", 12., rgb(BLUE)),
                })
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(app.name.clone()),
                ),
        )
        .child(muted(1, &app.publisher))
        .child(cell(widths, 2).child(badge(
            &app.status,
            if enabled { GREEN } else { MUTED },
            if enabled {
                alpha(GREEN, 0.14)
            } else {
                alpha(0xffffff, 0.06)
            },
        )))
        .child(cell(widths, 3).child(badge(
            &app.impact,
            impact_color(&app.impact),
            alpha(impact_color(&app.impact), 0.14),
        )))
        .child(muted(4, &app.startup_type))
        .child(muted(5, &app.source))
        .child(
            cell(widths, 6).child(
                div()
                    .id(format!("startup-open-{position}"))
                    .flex()
                    .items_center()
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(border())
                    .text_color(rgb(BLUE))
                    .child("Open")
                    .on_click(move |_, _| platform::reveal_path(Path::new(&location))),
            ),
        )
        .on_click(move |_, _| select.select(name.clone()))
}

fn command_width(value: &str) -> f32 {
    text_width(value, COMMAND_TEXT, text_style(None, FontWeight::Regular))
}

/// Byte ranges of the command's visual lines, wrapped after spaces and path
/// separators, or inside a word that is wider than a line.
fn wrap(value: &str) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut base = 0;
    for paragraph in value.split('\n') {
        let mut start = 0;
        let mut end = 0;
        for word in paragraph.split_inclusive([' ', '\t', '\\', '/']) {
            let next = end + word.len();
            if end > start && command_width(paragraph[start..next].trim_end()) > COMMAND_WIDTH {
                lines.push(base + start..base + end);
                start = end;
            }
            if command_width(paragraph[start..next].trim_end()) > COMMAND_WIDTH {
                for (offset, character) in word.char_indices() {
                    let at = end + offset;
                    let after = at + character.len_utf8();
                    if at > start && command_width(&paragraph[start..after]) > COMMAND_WIDTH {
                        lines.push(base + start..base + at);
                        start = at;
                    }
                }
            }
            end = next;
        }
        lines.push(base + start..base + paragraph.len());
        base += paragraph.len() + 1;
    }
    lines
}

fn line_of(lines: &[Range<usize>], offset: usize) -> usize {
    lines
        .iter()
        .rposition(|line| line.start <= offset)
        .unwrap_or_default()
}

/// The byte offset under the window position (`x`, `y`).
fn offset_at(vm: &StartupViewModel, x: f32, y: f32) -> usize {
    let value = vm.command.value();
    let lines = wrap(&value);
    let (left, top) = vm.editor.content.get();
    let row = ((y - top - COMMAND_PADDING.1) / COMMAND_LINE).max(0.) as usize;
    let row = row.min(lines.len() - 1);
    let line = lines[row].clone();
    let content = &value[line.clone()];
    let x = x - left - COMMAND_PADDING.0;
    let mut previous = 0.;
    for (offset, character) in content.char_indices() {
        let width = command_width(&content[..offset + character.len_utf8()]);
        if x < (previous + width) / 2. {
            return line.start + offset;
        }
        previous = width;
    }
    // The end of a wrapped line is the start of the next, so stop before it.
    match content.chars().next_back() {
        Some(last)
            if lines
                .get(row + 1)
                .is_some_and(|next| next.start == line.end) =>
        {
            line.end - last.len_utf8()
        }
        _ => line.end,
    }
}

/// A soft-wrapping editor for the startup command.
fn command_editor(vm: &Rc<StartupViewModel>, editable: bool, cx: &mut Cx) -> El {
    if !editable && cx.is_focused(&vm.command) {
        cx.blur();
    }
    let focused = editable && cx.is_focused(&vm.command);
    let value = vm.command.value();
    let lines = wrap(&value);
    let (caret, anchor) = vm.command.selection();
    follow_caret(vm, &value, &lines, caret, focused, cx);

    let viewport = vm.editor.clone();
    let tracker = canvas(move |painter, bounds| {
        viewport.viewport_y.set(bounds.origin().y());
        if editable {
            painter.context.set_text_cursor_area(bounds);
        }
    })
    .absolute()
    .inset_0();
    let editor = vm.editor.clone();
    let height = lines.len() as f32 * COMMAND_LINE + 2. * COMMAND_PADDING.1;
    let content = canvas(move |painter, bounds| {
        let (left, top) = (bounds.origin().x(), bounds.origin().y());
        editor.content.set((left, top));
        let style = text_style(None, FontWeight::Regular);
        let x = left + COMMAND_PADDING.0;
        let (from, to) = (caret.min(anchor), caret.max(anchor));
        let caret_line = line_of(&lines, caret);
        for (index, line) in lines.iter().enumerate() {
            let y = top + COMMAND_PADDING.1 + index as f32 * COMMAND_LINE;
            let (start, end) = (from.max(line.start), to.min(line.end));
            if focused && start < end {
                let begin = command_width(&value[line.start..start]);
                let width = command_width(&value[line.start..end]) - begin;
                painter.fill_rect(
                    rect(x + begin, y + 1., width, COMMAND_LINE - 2.),
                    alpha(BLUE, 0.35),
                );
            }
            painter.text(
                x,
                y,
                &value[line.clone()],
                COMMAND_TEXT,
                COMMAND_LINE,
                style,
                rgb(TEXT),
            );
            if focused && index == caret_line {
                let offset = command_width(&value[line.start..caret.min(line.end)]);
                painter.fill_rect(rect(x + offset, y + 2., 1., COMMAND_LINE - 4.), rgb(TEXT));
            }
        }
    })
    .w_full()
    .h(px(height))
    .flex_none();

    let mut scroller = div()
        .id("startup-command")
        .h_full()
        .w_full()
        .overflow_y_scroll()
        .child(content);
    if editable {
        let press = vm.clone();
        let drag = vm.clone();
        scroller = scroller
            .on_mouse_down(move |event, cx| {
                cx.focus_input(&press.command);
                press
                    .command
                    .move_to(offset_at(&press, event.x, event.y), false);
            })
            .on_drag(move |moved, _| {
                if moved.phase == DragPhase::Move {
                    drag.command
                        .move_to(offset_at(&drag, moved.x, moved.y), true);
                }
            });
    }
    div()
        .relative()
        .h_full()
        .w_full()
        .child(tracker)
        .child(scroller)
}

/// Scrolls the editor to the caret after it moves, or to the top for new text.
fn follow_caret(
    vm: &StartupViewModel,
    value: &str,
    lines: &[Range<usize>],
    caret: usize,
    focused: bool,
    cx: &mut Cx,
) {
    let mut seen = vm.editor.seen.borrow_mut();
    if seen.0 == value && seen.1 == caret {
        return;
    }
    *seen = (value.to_owned(), caret);
    if !focused {
        cx.scroll_to("startup-command", 0.);
        return;
    }
    let scrolled = vm.editor.viewport_y.get() - vm.editor.content.get().1;
    let visible = COMMAND_HEIGHT - 2.;
    let top = line_of(lines, caret) as f32 * COMMAND_LINE;
    let bottom = top + COMMAND_LINE + 2. * COMMAND_PADDING.1;
    if top < scrolled {
        cx.scroll_to("startup-command", top);
    } else if bottom > scrolled + visible {
        cx.scroll_to("startup-command", bottom - visible);
    }
}

pub fn view(vm: &Rc<StartupViewModel>, cx: &mut Cx) -> El {
    let apps = vm.apps.get();
    let enabled = apps.iter().filter(|a| a.status == "Enabled").count();
    let high = apps.iter().filter(|a| a.impact == "High").count();
    let stats = vec![
        stat_card(
            "Total Startup Apps",
            apps.len().to_string(),
            0xe6f0fa,
            "All user and system startup entries",
            22.,
        ),
        stat_card(
            "Enabled",
            enabled.to_string(),
            GREEN,
            "Will run at next sign-in",
            22.,
        ),
        stat_card(
            "Disabled",
            (apps.len() - enabled).to_string(),
            0xe6f0fa,
            "Disabled startup entries",
            22.,
        ),
        stat_card("Impact", high.to_string(), ORANGE, "High impact apps", 22.),
    ];
    let selected = vm.selected_app();
    let main = main_card(vm, stats, selected.as_ref().map(|app| app.name.clone()));
    let aside = details(vm, selected, cx);
    div()
        .flex()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .child(main)
        .child(aside)
}

fn main_card(vm: &Rc<StartupViewModel>, stats: Vec<El>, selected: Option<String>) -> El {
    let source = select(
        &vm.app,
        "startup-source",
        StartupViewModel::SOURCES[vm.source.get()],
        &StartupViewModel::SOURCES,
        30.,
        {
            let vm = vm.clone();
            move |index, _| {
                vm.source.set(index);
            }
        },
    );
    let impact = select(
        &vm.app,
        "startup-impact",
        StartupViewModel::IMPACTS[vm.impact.get()],
        &StartupViewModel::IMPACTS,
        30.,
        {
            let vm = vm.clone();
            move |index, _| {
                vm.impact.set(index);
            }
        },
    );
    let show_disabled = vm.show_disabled.get();
    let toggle = vm.clone();
    let refresh = vm.clone();
    let widths = vm.widths.get();
    let header = div()
        .flex()
        .flex_none()
        .h(px(38.))
        .w_full()
        .px(px(8.))
        .bg(alpha(0x0a1621, 0.98))
        .text_color(rgb(MUTED))
        .children(
            StartupViewModel::COLUMNS
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    let vm = vm.clone();
                    cell(&widths, index).relative().child(column.label).child(
                        div()
                            .id(format!("startup-resize-{index}"))
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w(px(4.))
                            .cursor_col_resize()
                            .hover(|style| style.bg(rgb(BLUE)))
                            .on_drag(move |drag, _| vm.resize_column(index, drag)),
                    )
                }),
        );
    let visible = vm.visible();
    let body = if visible.is_empty() {
        div()
            .flex()
            .justify_center()
            .py(px(32.))
            .text_color(rgb(MUTED))
            .child("No startup apps found.")
    } else {
        let vm = vm.clone();
        let apps = vm.apps.get();
        uniform_list("startup-grid", visible.len(), 42., move |range| {
            range
                .map(|position| {
                    let app = &apps[visible[position]];
                    let active = selected.as_ref() == Some(&app.name);
                    startup_row(&vm, app, &widths, active, position)
                })
                .collect()
        })
        .flex_1()
        .min_h_0()
    };
    card()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(12.))
                .p(px(12.))
                .border_b_1()
                .border_color(border())
                .child(page_title(
                    "Startup Apps",
                    "Manage programs that run automatically when you sign in.",
                ))
                .child(div().flex().gap(px(9.)).children(stats))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(filter_input(&vm.query, None, 30.))
                        .child(source)
                        .child(impact)
                        .child(
                            button_base("startup-show-disabled")
                                .gap(px(8.))
                                .child(icon_view(
                                    if show_disabled {
                                        "toggle-on"
                                    } else {
                                        "toggle-off"
                                    },
                                    16.,
                                    if show_disabled {
                                        rgb(BLUE)
                                    } else {
                                        rgb(0xcbd7e2)
                                    },
                                ))
                                .child("Show disabled")
                                .on_click(move |_, _| {
                                    toggle.show_disabled.set(!toggle.show_disabled.get());
                                }),
                        )
                        .child(
                            button_base("startup-refresh")
                                .ml_auto()
                                .gap(px(8.))
                                .child(icon_view("arrow-clockwise", 12., rgb(0xcbd7e2)))
                                .child("Refresh")
                                .on_click(move |_, _| refresh.load()),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .px(px(8.))
                .pb(px(8.))
                .child(header)
                .child(body),
        )
}

fn details(vm: &Rc<StartupViewModel>, selected: Option<StartupApp>, cx: &mut Cx) -> El {
    let editable = selected
        .as_ref()
        .is_some_and(|app| app.value_name.is_some());
    let dirty = selected
        .as_ref()
        .is_some_and(|app| vm.command.value() != app.command);
    let saving = vm.saving.get();
    let error = vm.error.get();
    let location = selected
        .as_ref()
        .map(|app| app.path.clone())
        .unwrap_or_default();
    let field = |pick: fn(&StartupApp) -> &String| {
        selected
            .as_ref()
            .map(|app| pick(app).clone())
            .unwrap_or_else(|| "-".into())
    };
    let row = |label: &'static str, value: String| {
        div()
            .flex()
            .justify_between()
            .child(div().text_color(rgb(MUTED)).child(label))
            .child(value)
    };
    let section = || {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(12.))
            .border_t_1()
            .border_color(border())
    };
    let revert = vm.clone();
    let save = vm.clone();
    card()
        .id("startup-aside")
        .flex_none()
        .w(px(ASIDE_WIDTH))
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(10.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(heading("Details"))
                .child(
                    div().font_weight(FontWeight::BOLD).child(
                        selected
                            .as_ref()
                            .map(|a| a.name.clone())
                            .unwrap_or_else(|| "No app selected".into()),
                    ),
                )
                .child(
                    div().text_color(rgb(MUTED)).child(
                        selected
                            .as_ref()
                            .map(|a| a.publisher.clone())
                            .unwrap_or_default(),
                    ),
                ),
        )
        .child(
            section()
                .child(row("Status", field(|a| &a.status)))
                .child(row("Impact", field(|a| &a.impact)))
                .child(row("Startup Type", field(|a| &a.startup_type)))
                .child(row("Source", field(|a| &a.source))),
        )
        .child(
            section()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(div().text_color(rgb(MUTED)).child("Command"))
                        .when(!error.is_empty(), |line| {
                            line.child(div().text_color(rgb(RED)).child(error))
                        }),
                )
                .child(
                    div()
                        .h(px(COMMAND_HEIGHT))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border())
                        .bg(alpha(0x0a1621, 0.86))
                        .overflow_hidden()
                        .when(!editable, |frame| frame.opacity(0.65))
                        .child(command_editor(vm, editable, cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            button_base("startup-revert")
                                .h(px(28.))
                                .rounded(px(6.))
                                .text_color(rgb(MUTED))
                                .when(!dirty || saving, |button| {
                                    button.opacity(0.55).cursor_default()
                                })
                                .child("Revert")
                                .on_click(move |_, _| revert.revert()),
                        )
                        .child(
                            primary_button(
                                "startup-save",
                                None,
                                if saving { "Saving..." } else { "Save" },
                            )
                            .ml_auto()
                            .h(px(28.))
                            .rounded(px(6.))
                            .when(!editable || !dirty || saving, |button| {
                                button.opacity(0.55).cursor_default()
                            })
                            .on_click(move |_, _| save.save()),
                        ),
                ),
        )
        .child(
            section()
                .child(
                    button_base("startup-location")
                        .h(px(32.))
                        .rounded(px(6.))
                        .text_color(rgb(BLUE))
                        .child("Open File Location")
                        .on_click(move |_, _| {
                            if !location.is_empty() {
                                platform::reveal_path(Path::new(&location));
                            }
                        }),
                )
                .child(
                    button_base("startup-disable")
                        .h(px(32.))
                        .rounded(px(6.))
                        .text_color(rgb(MUTED))
                        .opacity(0.9)
                        .cursor_default()
                        .child("Disable"),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_long_commands_without_losing_text() {
        let value = format!(
            "\"C:\\Program Files\\é\\app.exe\" --{}\nnext",
            "x".repeat(80)
        );
        let lines = wrap(&value);
        assert!(lines.len() > 3);
        let shown: String = lines.iter().map(|line| &value[line.clone()]).collect();
        assert_eq!(shown, value.replace('\n', ""));
        for line in &lines {
            assert!(command_width(value[line.clone()].trim_end()) <= COMMAND_WIDTH);
        }
    }
}
