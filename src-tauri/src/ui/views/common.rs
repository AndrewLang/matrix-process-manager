//! Widgets shared between screens.

use crate::ui::{kit::*, theme::*, view_models::AppViewModel};
use std::rc::Rc;

pub fn stat_card(
    label: impl AsRef<str>,
    value: impl AsRef<str>,
    color: u32,
    note: impl AsRef<str>,
    value_size: f32,
) -> El {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x101f2d, 0.62))
        .child(div().text_color(rgb(MUTED)).child(text(label)))
        .child(
            div()
                .mt(px(4.))
                .text_size(px(value_size))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(color))
                .child(text(value)),
        )
        .child(div().text_color(rgb(MUTED)).child(text(note)))
}

pub fn chip(value: impl AsRef<str>, color: u32) -> El {
    div()
        .max_w(px(380.))
        .px(px(10.))
        .py(px(4.))
        .rounded(px(4.))
        .border_1()
        .border_color(alpha(color, 0.28))
        .bg(alpha(color, 0.12))
        .text_color(rgb(color))
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .child(text(value))
}

pub fn spinner(size: f32, color: u32) -> El {
    icon_view("arrow-clockwise", size, rgb(color)).spinning()
}

pub fn aside_button(
    id: impl AsRef<str>,
    icon_name: &str,
    label: &str,
    enabled: bool,
    danger: bool,
) -> El {
    let color = if danger { RED } else { 0xcbd7e2 };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(if danger {
            alpha(RED, 0.38)
        } else {
            border()
        })
        .bg(if danger {
            alpha(RED, 0.08)
        } else {
            alpha(0xffffff, 0.05)
        })
        .text_color(rgb(color))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(move |style| {
            style.bg(if danger {
                alpha(RED, 0.14)
            } else {
                alpha(0xffffff, 0.08)
            })
        })
        .when(!enabled, |button| button.opacity(0.45).cursor_default())
        .child(icon_view(icon_name, 12., rgb(color)))
        .child(label)
}

pub fn summary_box(label: &str, value: impl AsRef<str>, note: impl AsRef<str>, size: f32) -> El {
    div()
        .flex()
        .flex_col()
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x101f2d, 0.48))
        .child(div().text_color(rgb(MUTED)).child(label))
        .child(
            div()
                .mt(px(4.))
                .text_size(px(size))
                .text_color(rgb(0xe6f0fa))
                .font_family(mono_family())
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(text(value)),
        )
        .child(div().mt(px(4.)).text_color(rgb(MUTED)).child(text(note)))
}

pub fn mono_family() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "Cascadia Mono"
    }
}

pub fn details_list(label_width: f32, rows: Vec<(&'static str, String, bool)>) -> El {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(rows.into_iter().map(|(label, value, mono)| {
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(label_width))
                        .flex_none()
                        .text_color(rgb(MUTED))
                        .child(label),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .when(mono, |cell| cell.font_family(mono_family()))
                        .child(value),
                )
        }))
}

/// A search field with a magnifier; `width` fixes it, else it fills.
pub fn filter_input(state: &Rc<TextInput>, width: Option<f32>, height: f32) -> El {
    let bar = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(height))
        .px(px(10.))
        .rounded(px(5.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x0f1c28, 0.84))
        .text_color(rgb(MUTED))
        .child(icon_view("search", 13., rgb(MUTED)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(input(state).h_full().w_full()),
        );
    match width {
        Some(width) => bar.flex_none().w(px(width)),
        None => bar.flex_1().min_w_0(),
    }
}

pub fn form_input(state: &Rc<TextInput>) -> El {
    div()
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x0a1621, 0.86))
        .child(input(state).h_full().w_full())
}

/// A refresh button that spins while loading.
pub fn refresh_button(id: &str, loading: bool, busy_label: &str) -> El {
    button_base(id)
        .gap(px(8.))
        .when(loading, |button| button.opacity(0.55).cursor_default())
        .child(if loading {
            spinner(12., 0xcbd7e2)
        } else {
            icon_view("arrow-clockwise", 12., rgb(0xcbd7e2))
        })
        .child(if loading { busy_label } else { "Refresh" })
}

pub fn page_header(
    title: &str,
    subtitle: &str,
    message: &str,
    error: &str,
    refresh: El,
    stats: Vec<El>,
) -> El {
    card()
        .flex_none()
        .gap(px(12.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.))
                .child(page_title(title, subtitle))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .ml_auto()
                        .when(!message.is_empty(), |row| row.child(chip(message, GREEN)))
                        .when(!error.is_empty(), |row| row.child(chip(error, RED)))
                        .child(refresh),
                ),
        )
        .child(div().flex().gap(px(10.)).children(stats))
}

pub fn list_card(top: El, body: El) -> El {
    card()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .child(top.flex_none().border_b_1().border_color(border()))
        .child(div().flex_1().min_h_0().child(body))
}

pub fn aside_card(width: f32, title: &str, subtitle: &str, body: El) -> El {
    card()
        .flex_none()
        .w(px(width))
        .min_h_0()
        .overflow_hidden()
        .child(
            div()
                .flex_none()
                .p(px(12.))
                .border_b_1()
                .border_color(border())
                .child(heading(title))
                .child(div().text_color(rgb(MUTED)).child(subtitle)),
        )
        .child(body.flex_1().min_h_0().p(px(12.)))
}

pub fn empty_hint(message: &str) -> El {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(MUTED))
        .child(message)
}

pub fn locale_time(seconds: u64, with_date: bool) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(seconds as i64, 0)
        .single()
        .map(|time| {
            if with_date {
                time.format("%-m/%-d/%Y, %-I:%M:%S %p").to_string()
            } else {
                time.format("%-I:%M:%S %p").to_string()
            }
        })
        .unwrap_or_else(|| "Unknown".into())
}

/// A drop-down whose open state lives in [`AppViewModel`], so one is open at a time.
pub fn select(
    app: &Rc<AppViewModel>,
    id: &str,
    current: &str,
    options: &[&str],
    height: f32,
    on_select: impl Fn(usize, &mut Cx) + 'static,
) -> El {
    let open = app.is_menu_open(id);
    let on_select = Rc::new(on_select);
    let trigger = div()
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
        .child(current)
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
        .on_click({
            let app = app.clone();
            let id = id.to_owned();
            move |_, _| app.toggle_menu(&id)
        });
    let holder = div().relative().flex_none().child(trigger);
    if !open {
        return holder;
    }
    let rows = options.iter().enumerate().map(|(index, option)| {
        let on_select = on_select.clone();
        let app = app.clone();
        div()
            .id(format!("{id}-option-{index}"))
            .flex()
            .items_center()
            .h(px(30.))
            .px(px(12.))
            .cursor_pointer()
            .whitespace_nowrap()
            .text_color(if *option == current {
                rgb(0x2aa4ff)
            } else {
                rgb(0xcbd7e2)
            })
            .hover(|style| style.bg(alpha(0xffffff, 0.06)))
            .child(*option)
            .on_click(move |_, cx| {
                app.menu.set(None);
                on_select(index, cx);
            })
    });
    let menu = div()
        .absolute()
        .left_0()
        .top(px(height + 4.))
        .min_w_full()
        .deferred()
        .child(
            popup()
                .flex()
                .flex_col()
                .min_w(px(140.))
                .py(px(4.))
                .overflow_hidden()
                .children(rows),
        );
    holder.child(menu)
}

/// The dimmed layer behind a dialog, which centers it.
pub fn dialog_backdrop() -> El {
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

pub fn dialog_header(title: &str, on_close: impl Fn(&Event, &mut Cx) + 'static) -> El {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(44.))
        .px(px(14.))
        .border_b_1()
        .border_color(border())
        .child(heading(title))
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
                .on_click(on_close),
        )
}
