//! The sortable, resizable data grid of the ports, network and SSH screens.

use crate::ui::{
    kit::*,
    theme::*,
    views::common::{locale_time, mono_family, spinner},
};
use gaf::Signal;
use std::rc::Rc;

pub struct Column {
    pub label: &'static str,
    pub width: f32,
    pub min: f32,
    pub right: bool,
}

#[derive(Default)]
pub struct Cell {
    pub text: String,
    pub color: Option<u32>,
    pub mono: bool,
    pub icon: Option<(&'static str, u32)>,
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
    }

    pub fn mono(text: impl Into<String>, color: Option<u32>) -> Self {
        Self {
            text: text.into(),
            color,
            mono: true,
            icon: None,
        }
    }
}

/// What a grid shows and what it reports back.
pub struct Grid {
    pub id: &'static str,
    pub columns: &'static [Column],
    /// Widths of resized columns; empty until one is dragged.
    pub widths: Signal<Vec<f32>>,
    pub sort: Option<(usize, bool)>,
    pub selected: String,
    pub count: usize,
    /// The key and cells of the row at an index.
    pub row: Box<dyn Fn(usize) -> (String, Vec<Cell>)>,
    pub on_sort: Box<dyn Fn(usize)>,
    pub on_select: Box<dyn Fn(String)>,
}

/// The time of a scan given as Unix seconds.
pub fn scanned_at(value: Option<&str>) -> String {
    value
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .map(|seconds| locale_time(seconds, false))
        .unwrap_or_else(|| "Not scanned".into())
}

fn grid_cell(column: &Column, width: f32) -> El {
    div()
        .flex()
        .items_center()
        .h_full()
        .px(px(12.))
        .min_w(px(column.min))
        .overflow_hidden()
        .whitespace_nowrap()
        .when(column.right, |cell| cell.justify_end())
        .flex_weight(width)
}

pub fn render(grid: Grid, loading: bool, loading_text: &'static str, empty_text: &str) -> El {
    let Grid {
        id,
        columns,
        widths,
        sort,
        selected,
        count,
        row,
        on_sort,
        on_select,
    } = grid;
    let current = widths.get();
    let sizes: Vec<f32> = columns
        .iter()
        .enumerate()
        .map(|(index, column)| current.get(index).copied().unwrap_or(column.width))
        .collect();
    let on_sort = Rc::new(on_sort);
    let header = div()
        .flex()
        .flex_none()
        .h(px(38.))
        .w_full()
        .bg(alpha(0x0a1621, 0.98))
        .text_color(rgb(MUTED))
        .font_weight(FontWeight::MEDIUM)
        .children(columns.iter().enumerate().map(|(index, column)| {
            let icon_name = match sort.filter(|(sorted, _)| *sorted == index) {
                Some((_, false)) => "chevron-up",
                Some((_, true)) => "chevron-down",
                None => "chevron-expand",
            };
            let on_sort = on_sort.clone();
            let widths = widths.clone();
            let sizes = sizes.clone();
            grid_cell(column, sizes[index])
                .relative()
                .child(
                    div()
                        .id(format!("grid-sort-{index}"))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor_pointer()
                        .when(column.right, |label| label.justify_end().w_full())
                        .child(column.label)
                        .child(icon_view(icon_name, 10., rgb(MUTED)))
                        .on_click(move |_, _| on_sort(index)),
                )
                .child(
                    div()
                        .id(format!("grid-resize-{index}"))
                        .absolute()
                        .top_0()
                        .right_0()
                        .h_full()
                        .w(px(4.))
                        .cursor_col_resize()
                        .hover(|style| style.bg(rgb(BLUE)))
                        // The drag keeps this frame's handler, so `sizes` holds
                        // the widths as they were when it started.
                        .on_drag(move |drag, _| {
                            if drag.phase == DragPhase::Move {
                                let mut next = sizes.clone();
                                next[index] =
                                    (sizes[index] + drag.x - drag.start_x).max(columns[index].min);
                                widths.set(next);
                            }
                        }),
                )
        }));
    let body = if count == 0 {
        div()
            .flex_1()
            .flex()
            .justify_center()
            .py(px(40.))
            .text_color(rgb(MUTED))
            .child(if loading { loading_text } else { empty_text })
    } else {
        let on_select = Rc::new(on_select);
        uniform_list(id, count, 39., move |range| {
            range
                .map(|index| {
                    let (key, cells) = row(index);
                    let active = selected == key;
                    let on_select = on_select.clone();
                    div()
                        .id(format!("grid-row-{index}"))
                        .flex()
                        .items_center()
                        .h(px(39.))
                        .w_full()
                        .cursor_pointer()
                        .border_t_1()
                        .border_color(alpha(0xffffff, 0.06))
                        .text_color(rgb(0xcbd7e2))
                        .when(active, |line| line.bg(alpha(BLUE, 0.08)))
                        .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                        .children(cells.into_iter().zip(columns).zip(&sizes).map(
                            |((cell, column), width)| {
                                grid_cell(column, *width)
                                    .gap(px(6.))
                                    .when_some(cell.color, |element, color| {
                                        element.text_color(rgb(color))
                                    })
                                    .when(cell.mono, |element| element.font_family(mono_family()))
                                    .when_some(cell.icon, |element, (name, color)| {
                                        element.child(icon_view(name, 11., rgb(color)))
                                    })
                                    .child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .child(cell.text),
                                    )
                            },
                        ))
                        .on_click(move |_, _| on_select(key.clone()))
                })
                .collect()
        })
        .flex_1()
        .min_h_0()
    };
    div()
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .child(header)
        .child(body)
        .when(loading, |holder| {
            holder.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(alpha(0x050b12, 0.38))
                    .text_color(rgb(0xdce7f0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(12.))
                            .py(px(8.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(alpha(0x2d9cff, 0.3))
                            .bg(alpha(0x081521, 0.95))
                            .child(spinner(12., 0x2d9cff))
                            .child(loading_text),
                    ),
            )
        })
}
