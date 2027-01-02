//! Prism's colors and the shared widgets every screen builds with.

use super::kit::*;
use gaf::Color;

pub const TEXT: u32 = 0xd8e3ef;
pub const MUTED: u32 = 0x8fa2b3;
pub const BLUE: u32 = 0x1790ff;
pub const CYAN: u32 = 0x31c7d9;
pub const VIOLET: u32 = 0x9b4dff;
pub const GREEN: u32 = 0x22ce74;
pub const ORANGE: u32 = 0xff8a00;
pub const RED: u32 = 0xff4b43;
pub const ACCENTS: [u32; 5] = [BLUE, CYAN, VIOLET, GREEN, ORANGE];

pub fn border() -> Color {
    alpha(0x7a99b5, 0.15)
}

pub fn card_background() -> Background {
    linear_gradient(
        145.,
        linear_color_stop(alpha(0x122333, 0.92), 0.),
        linear_color_stop(alpha(0x091622, 0.86), 1.),
    )
}

pub fn side_background() -> Background {
    linear_gradient(
        180.,
        linear_color_stop(alpha(0x0d1c2a, 0.96), 0.),
        linear_color_stop(alpha(0x08121d, 0.92), 1.),
    )
}

pub fn active_background() -> Background {
    linear_gradient(
        90.,
        linear_color_stop(alpha(BLUE, 0.22), 0.),
        linear_color_stop(alpha(BLUE, 0.08), 1.),
    )
}

pub fn selected_row_background() -> Background {
    linear_gradient(
        90.,
        linear_color_stop(alpha(BLUE, 0.26), 0.),
        linear_color_stop(alpha(BLUE, 0.1), 1.),
    )
}

pub fn window_background() -> Background {
    linear_gradient(
        135.,
        linear_color_stop(rgb(0x050b12), 0.),
        linear_color_stop(rgb(0x06101a), 1.),
    )
}

pub fn card() -> El {
    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(border())
        .rounded(px(6.))
        .bg(card_background())
}

pub fn side_card() -> El {
    card().bg(side_background())
}

pub fn popup() -> El {
    div()
        .border_1()
        .border_color(border())
        .rounded(px(6.))
        .bg(alpha(0x0a1621, 0.98))
        .shadow()
        .occlude()
}

pub fn heading(title: impl AsRef<str>) -> El {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT))
        .child(text(title))
}

pub fn page_title(title: impl AsRef<str>, subtitle: impl AsRef<str>) -> El {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(19.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT))
                .child(text(title)),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(MUTED))
                .child(text(subtitle)),
        )
}

pub fn button_raw(id: impl AsRef<str>) -> El {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .h(px(30.))
        .px(px(12.))
        .rounded(px(5.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x101f2d, 0.86))
        .text_color(rgb(0xcbd7e2))
        .whitespace_nowrap()
        .cursor_pointer()
}

pub fn button_base(id: impl AsRef<str>) -> El {
    button_raw(id).hover(|style| style.bg(alpha(0xffffff, 0.06)))
}

pub fn button(id: impl AsRef<str>, icon: Option<&str>, label: impl AsRef<str>) -> El {
    let label = label.as_ref();
    button_base(id)
        .when_some(icon, |button, icon| {
            button.child(icon_view(icon, 12., rgb(0xcbd7e2)))
        })
        .when(!label.is_empty(), |button| button.child(label))
}

pub fn primary_button(id: impl AsRef<str>, icon: Option<&str>, label: impl AsRef<str>) -> El {
    let label = label.as_ref();
    button_raw(id)
        .bg(rgb(0x1596ff))
        .border_color(rgb(0x1596ff))
        .text_color(rgb(0xffffff))
        .font_weight(FontWeight::MEDIUM)
        .hover(|style| style.bg(rgb(0x2aa4ff)))
        .when_some(icon, |button, icon| {
            button.child(icon_view(icon, 12., rgb(0xffffff)))
        })
        .when(!label.is_empty(), |button| button.child(label))
}

pub fn danger_button(
    id: impl AsRef<str>,
    icon: Option<&str>,
    label: impl AsRef<str>,
    enabled: bool,
) -> El {
    let label = label.as_ref();
    button_base(id)
        .border_color(alpha(RED, 0.38))
        .text_color(rgb(RED))
        .when(!enabled, |button| button.opacity(0.55).cursor_default())
        .when_some(icon, |button, icon| {
            button.child(icon_view(icon, 12., rgb(RED)))
        })
        .when(!label.is_empty(), |button| button.child(label))
}

pub fn outline_blue_button(id: impl AsRef<str>, icon: Option<&str>, label: impl AsRef<str>) -> El {
    let label = label.as_ref();
    button_raw(id)
        .h(px(32.))
        .border_color(alpha(BLUE, 0.4))
        .bg(alpha(BLUE, 0.08))
        .text_color(rgb(0x1d9bff))
        .hover(|style| style.bg(alpha(BLUE, 0.14)))
        .when_some(icon, |button, icon| {
            button.child(icon_view(icon, 12., rgb(0x1d9bff)))
        })
        .when(!label.is_empty(), |button| button.child(label))
}

pub fn tab_pill(id: impl AsRef<str>, label: impl AsRef<str>, active: bool) -> El {
    let (edge, fill, color) = if active {
        (alpha(BLUE, 0.3), alpha(BLUE, 0.15), rgb(0x1e9dff))
    } else {
        (alpha(0, 0.), alpha(0, 0.), rgb(0xa8b6c4))
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(30.))
        .px(px(12.))
        .rounded(px(5.))
        .border_1()
        .cursor_pointer()
        .border_color(edge)
        .bg(fill)
        .text_color(color)
        .child(text(label))
}

pub fn underline_tab(id: impl AsRef<str>, label: impl AsRef<str>, active: bool) -> El {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(31.))
        .px(px(2.))
        .cursor_pointer()
        .border_b_2()
        .border_color(if active { rgb(BLUE) } else { alpha(0, 0.) })
        .text_color(if active { rgb(BLUE) } else { rgb(0x9fb0c0) })
        .child(text(label))
}

pub fn badge(label: impl AsRef<str>, color: u32) -> El {
    div()
        .px(px(8.))
        .h(px(20.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(alpha(color, 0.35))
        .bg(alpha(color, 0.14))
        .text_color(rgb(color))
        .text_size(px(11.))
        .child(text(label))
}

pub fn toggle(on: bool) -> El {
    div()
        .flex()
        .items_center()
        .flex_none()
        .w(px(36.))
        .h(px(20.))
        .rounded_full()
        .p(px(2.))
        .bg(if on { rgb(0x1596ff) } else { rgb(0x26394a) })
        .justify_start()
        .when(on, |track| track.justify_end())
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded_full()
                .bg(rgb(0xffffff)),
        )
}

pub fn progress(value: f32, color: u32) -> El {
    div()
        .h(px(6.))
        .w_full()
        .rounded_full()
        .bg(alpha(0xffffff, 0.08))
        .child(
            div()
                .h_full()
                .w(relative((value / 100.).clamp(0., 1.)))
                .rounded_full()
                .bg(rgb(color)),
        )
}

pub fn key_value(label: impl AsRef<str>, value: impl AsRef<str>) -> El {
    div()
        .flex()
        .justify_between()
        .gap(px(8.))
        .text_size(px(12.))
        .child(div().text_color(rgb(MUTED)).child(text(label)))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .child(text(value)),
        )
}

/// A percentage history drawn as a filled line over a faint grid.
pub fn chart(values: &[f32], color: u32, cell: (f32, f32), pad: (f32, f32)) -> El {
    let values = values.to_vec();
    canvas(move |painter, bounds| {
        let (left, top) = (bounds.origin().x(), bounds.origin().y());
        let (width, height) = (bounds.size().width(), bounds.size().height());
        let line = alpha(0x7a99b5, 0.08);
        let mut x = 0.;
        while x < width {
            painter.fill_rect(rect(left + x, top, 1., height), line);
            x += cell.0;
        }
        let mut y = 0.;
        while y < height {
            painter.fill_rect(rect(left, top + y, width, 1.), line);
            y += cell.1;
        }
        let baseline = height * (1. - pad.1);
        let span = height * (1. - pad.0 - pad.1);
        let position = |index: usize, count: usize, value: f32| {
            let x = if count < 2 {
                width
            } else {
                width * index as f32 / (count - 1) as f32
            };
            (
                left + x,
                top + baseline - value.clamp(0., 100.) / 100. * span,
            )
        };
        let points: Vec<(f32, f32)> = match values.len() {
            0 => vec![(left, top + baseline), (left + width, top + baseline)],
            1 => {
                let end = position(0, 1, values[0]);
                vec![(left, end.1), end]
            }
            count => values
                .iter()
                .enumerate()
                .map(|(index, value)| position(index, count, *value))
                .collect(),
        };
        let mut area = vec![point(left, top + baseline)];
        area.extend(points.iter().map(|&(x, y)| point(x, y)));
        area.push(point(left + width, top + baseline));
        painter.polygon(area, alpha(color, 0.14));
        let stroke = points.iter().map(|&(x, y)| point(x, y)).collect();
        painter.polyline(stroke, 1.3, rgb(color));
    })
    .size_full()
}

pub fn chart_box(values: &[f32], color: u32, cell: (f32, f32), pad: (f32, f32)) -> El {
    div()
        .w_full()
        .border_1()
        .border_color(alpha(0xffffff, 0.06))
        .rounded(px(4.))
        .overflow_hidden()
        .child(chart(values, color, cell, pad))
}
