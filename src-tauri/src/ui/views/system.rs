use crate::ui::{kit::*, theme::*, view_models::SystemViewModel};
use std::rc::Rc;

pub fn view(vm: &Rc<SystemViewModel>, cx: &mut Cx) -> El {
    let columns = if cx.width() >= 1280. { 4 } else { 2 };
    let Some(details) = vm.details() else {
        return div()
            .p(px(24.))
            .text_color(rgb(MUTED))
            .child("Loading...");
    };
    let rows = details.cards.chunks(columns).map(|chunk| {
        div().flex().gap(px(10.)).children((0..columns).map(|slot| {
            let cell = div().flex_1().min_w_0();
            match chunk.get(slot) {
                Some(item) => cell.child(
                    div()
                        .flex()
                        .flex_col()
                        .min_h(px(104.))
                        .p(px(12.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border())
                        .bg(alpha(0x101f2d, 0.64))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(icon_view(item.icon, 11., rgb(MUTED)))
                                .child(item.label),
                        )
                        .child(
                            div()
                                .mt(px(8.))
                                .text_size(px(14.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xe5eef7))
                                .child(&item.value),
                        )
                        .child(
                            div()
                                .mt(px(16.))
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(&item.detail),
                        ),
                ),
                None => cell,
            }
        }))
    });
    div()
        .flex()
        .size_full()
        .min_h_0()
        .px(px(10.))
        .py(px(12.))
        .child(
            card()
                .id("system-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(18.))
                .child(page_title(
                    "System Info",
                    "Device specifications and operating system details.",
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .mt(px(16.))
                        .children(rows),
                )
                .child(
                    div().mt(px(16.)).child(panel(vec![
                        div()
                            .px(px(12.))
                            .py(px(12.))
                            .border_b_1()
                            .border_color(border())
                            .child(heading(&details.device_name))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(details.model),
                            ),
                        section_title("info-circle", "Device info"),
                        rows_view(details.device_rows),
                    ])),
                )
                .child(div().mt(px(10.)).child(panel(vec![
                    section_title("pc-display", "Operating system info"),
                    rows_view(details.os_rows),
                ]))),
        )
}

fn rows_view(rows: Vec<(&'static str, String)>) -> El {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(24.))
        .py(px(12.))
        .children(rows.into_iter().map(|(label, value)| {
            div()
                .flex()
                .gap(px(32.))
                .child(
                    div()
                        .w(px(132.))
                        .flex_none()
                        .text_color(rgb(0xdce5ee))
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(MUTED))
                        .child(value),
                )
        }))
}

fn section_title(icon_name: &str, title: &str) -> El {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(12.))
        .border_b_1()
        .border_color(border())
        .child(icon_view(icon_name, 12., rgb(MUTED)))
        .child(heading(title))
}

fn panel(children: Vec<El>) -> El {
    div()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x101f2d, 0.48))
        .children(children)
}
