use super::*;
use crate::ui::theme::*;
use gpui_component::input::{Input, InputState};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GridId {
    Ports,
    Network,
    Ssh,
}

pub struct GridColumn {
    pub label: &'static str,
    pub width: f32,
    pub min: f32,
    pub right: bool,
}

#[derive(Default, Clone)]
pub struct GridCell {
    pub text: String,
    pub color: Option<u32>,
    pub mono: bool,
    pub icon: Option<(&'static str, u32)>,
}

impl GridCell {
    pub fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    pub fn mono(text: impl Into<String>, color: Option<u32>) -> Self {
        Self { text: text.into(), color, mono: true, icon: None }
    }
}

pub struct GridRow {
    pub key: String,
    pub cells: Vec<GridCell>,
}

pub struct Grid {
    pub columns: &'static [GridColumn],
    pub widths: Vec<f32>,
    pub sort: Option<(usize, bool)>,
    pub rows: Vec<GridRow>,
    pub selected: String,
    pub resizing: Option<(usize, f32, f32)>,
    pub scroll: UniformListScrollHandle,
}

impl Grid {
    pub fn new(columns: &'static [GridColumn]) -> Self {
        Self {
            columns,
            widths: columns.iter().map(|column| column.width).collect(),
            sort: Some((0, false)),
            rows: vec![],
            selected: String::new(),
            resizing: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn set_rows(&mut self, rows: Vec<GridRow>) {
        self.rows = rows;
        self.apply_sort();
        if !self.rows.iter().any(|row| row.key == self.selected) {
            self.selected = self.rows.first().map(|row| row.key.clone()).unwrap_or_default();
        }
    }

    pub fn apply_sort(&mut self) {
        let Some((column, descending)) = self.sort else { return };
        self.rows.sort_by(|a, b| {
            let (left, right) = (&a.cells[column].text, &b.cells[column].text);
            let order = match (left.parse::<f64>(), right.parse::<f64>()) {
                (Ok(l), Ok(r)) => l.partial_cmp(&r).unwrap_or(std::cmp::Ordering::Equal),
                _ => left.to_lowercase().cmp(&right.to_lowercase()),
            };
            if descending { order.reverse() } else { order }
        });
    }

    pub fn toggle_sort(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((current, false)) if current == column => Some((column, true)),
            Some((current, true)) if current == column => None,
            _ => Some((column, false)),
        };
    }
}

pub fn stat_card(label: &str, value: String, color: u32, note: String, value_size: f32) -> Div {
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
        .child(div().text_color(rgb(MUTED)).child(label.to_string()))
        .child(
            div()
                .mt(px(4.))
                .text_size(px(value_size))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(color))
                .child(value),
        )
        .child(div().text_color(rgb(MUTED)).child(note))
}

pub fn chip(text: String, color: u32) -> Div {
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
        .child(text)
}

pub fn spinner(id: &'static str, size: f32, color: u32) -> impl IntoElement {
    icon_view("arrow-clockwise", size, rgb(color)).with_animation(
        id,
        Animation::new(Duration::from_secs(1)).repeat(),
        |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
    )
}

pub fn aside_button(
    id: impl Into<ElementId>,
    icon_name: &'static str,
    label: &'static str,
    enabled: bool,
    danger: bool,
) -> Stateful<Div> {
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
        .border_color(if danger { alpha(RED, 0.38) } else { border() })
        .bg(if danger { alpha(RED, 0.08) } else { alpha(0xffffff, 0.05) })
        .text_color(rgb(color))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(move |style| style.bg(if danger { alpha(RED, 0.14) } else { alpha(0xffffff, 0.08) }))
        .when(!enabled, |button| button.opacity(0.45).cursor_default())
        .child(icon_view(icon_name, 12., rgb(color)))
        .child(label)
}

pub fn summary_box(label: &str, value: String, note: String, size: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x101f2d, 0.48))
        .child(div().text_color(rgb(MUTED)).child(label.to_string()))
        .child(
            div()
                .mt(px(4.))
                .text_size(px(size))
                .text_color(rgb(0xe6f0fa))
                .font_family(mono_family())
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(value),
        )
        .child(div().mt(px(4.)).text_color(rgb(MUTED)).child(note))
}

pub fn mono_family() -> &'static str {
    if cfg!(target_os = "macos") { "Menlo" } else { "Cascadia Mono" }
}

pub fn details_list(label_width: f32, rows: Vec<(&'static str, String, bool)>) -> Div {
    div().flex().flex_col().gap(px(8.)).children(rows.into_iter().map(|(label, value, mono)| {
        div()
            .flex()
            .gap(px(12.))
            .child(div().w(px(label_width)).flex_none().text_color(rgb(MUTED)).child(label))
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

pub fn filter_input(state: &Entity<InputState>, width: Option<f32>, height: f32) -> Div {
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
            div().flex_1().min_w_0().h_full().child(
                Input::new(state)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .h_full(),
            ),
        );
    match width {
        Some(width) => bar.flex_none().w(px(width)),
        None => bar.flex_1().min_w_0(),
    }
}

pub fn form_input(state: &Entity<InputState>) -> Div {
    div()
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x0a1621, 0.86))
        .child(
            Input::new(state)
                .appearance(false)
                .bordered(false)
                .focus_bordered(false)
                .h_full(),
        )
}

pub fn refresh_button(id: &'static str, loading: bool, busy_label: &'static str) -> Stateful<Div> {
    button_base(id)
        .gap(px(8.))
        .when(loading, |button| button.opacity(0.55).cursor_default())
        .child(if loading {
            spinner("refresh-spinner", 12., 0xcbd7e2).into_any_element()
        } else {
            icon_view("arrow-clockwise", 12., rgb(0xcbd7e2)).into_any_element()
        })
        .child(if loading { busy_label } else { "Refresh" })
}

pub fn page_header(
    title: &'static str,
    subtitle: &'static str,
    message: &str,
    error: &str,
    refresh: Stateful<Div>,
    stats: Vec<Div>,
) -> Div {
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
                        .when(!message.is_empty(), |row| row.child(chip(message.to_string(), GREEN)))
                        .when(!error.is_empty(), |row| row.child(chip(error.to_string(), RED)))
                        .child(refresh),
                ),
        )
        .child(div().flex().gap(px(10.)).children(stats))
}

pub fn list_card(top: Div, body: AnyElement) -> Div {
    card()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .child(top.flex_none().border_b_1().border_color(border()))
        .child(div().flex_1().min_h_0().child(body))
}

pub fn aside_card(width: f32, title: &'static str, subtitle: &'static str, body: Div) -> Div {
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

pub fn empty_hint(text: &'static str) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(MUTED))
        .child(text)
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

impl Prism {
    pub(super) fn grid(&self, id: GridId) -> &Grid {
        match id {
            GridId::Ports => &self.ports.grid,
            GridId::Network => &self.network.grid,
            GridId::Ssh => &self.ssh.grid,
        }
    }

    pub(super) fn grid_mut(&mut self, id: GridId) -> &mut Grid {
        match id {
            GridId::Ports => &mut self.ports.grid,
            GridId::Network => &mut self.network.grid,
            GridId::Ssh => &mut self.ssh.grid,
        }
    }

    pub(super) fn drag_grids(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        for id in [GridId::Ports, GridId::Network, GridId::Ssh] {
            let grid = self.grid_mut(id);
            if let Some((index, start, width)) = grid.resizing {
                let minimum = grid.columns[index].min;
                grid.widths[index] = (width + f32::from(event.position.x) - start).max(minimum);
                cx.notify();
            }
        }
    }

    pub(super) fn stop_grid_resize(&mut self) {
        for id in [GridId::Ports, GridId::Network, GridId::Ssh] {
            self.grid_mut(id).resizing = None;
        }
    }

    fn grid_cell(&self, id: GridId, index: usize) -> Div {
        let grid = self.grid(id);
        let width = grid.widths[index];
        let mut cell = div()
            .flex()
            .items_center()
            .h_full()
            .px(px(12.))
            .min_w(px(grid.columns[index].min))
            .overflow_hidden()
            .whitespace_nowrap();
        if grid.columns[index].right {
            cell = cell.justify_end();
        }
        cell.style().flex_grow = Some(width);
        cell.style().flex_shrink = Some(1.);
        cell.style().flex_basis = Some(px(width).into());
        cell
    }

    pub(super) fn render_grid(
        &self,
        id: GridId,
        loading: bool,
        loading_text: &'static str,
        empty_text: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let grid = self.grid(id);
        let header = div()
            .flex()
            .flex_none()
            .h(px(38.))
            .w_full()
            .bg(alpha(0x0a1621, 0.98))
            .text_color(rgb(MUTED))
            .font_weight(FontWeight::MEDIUM)
            .children(grid.columns.iter().enumerate().map(|(index, column)| {
                let sorted = grid.sort.filter(|(current, _)| *current == index);
                let icon_name = match sorted {
                    Some((_, false)) => "chevron-up",
                    Some((_, true)) => "chevron-down",
                    None => "chevron-expand",
                };
                self.grid_cell(id, index)
                    .relative()
                    .child(
                        div()
                            .id(("grid-sort", index))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .cursor_pointer()
                            .when(column.right, |label| label.justify_end().w_full())
                            .child(column.label)
                            .child(icon_view(icon_name, 10., rgb(MUTED)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.grid_mut(id).toggle_sort(index);
                                this.grid_mut(id).apply_sort();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id(("grid-resize", index))
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w(px(4.))
                            .cursor_col_resize()
                            .hover(|style| style.bg(rgb(BLUE)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                    let width = this.grid(id).widths[index];
                                    this.grid_mut(id).resizing =
                                        Some((index, event.position.x.into(), width));
                                    cx.stop_propagation();
                                }),
                            ),
                    )
            }));
        let body: AnyElement = if grid.rows.is_empty() {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .py(px(40.))
                .text_color(rgb(MUTED))
                .child(if loading { loading_text } else { empty_text })
                .into_any_element()
        } else {
            uniform_list(
                match id {
                    GridId::Ports => "ports-grid",
                    GridId::Network => "network-grid",
                    GridId::Ssh => "ssh-grid",
                },
                grid.rows.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|index| this.render_grid_row(id, index, cx)).collect()
                }),
            )
            .track_scroll(grid.scroll.clone())
            .flex_1()
            .min_h_0()
            .into_any_element()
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
                                .child(spinner("grid-spinner", 12., 0x2d9cff))
                                .child(loading_text),
                        ),
                )
            })
            .into_any_element()
    }

    fn render_grid_row(&self, id: GridId, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let grid = self.grid(id);
        let row = &grid.rows[index];
        let selected = grid.selected == row.key;
        let key = row.key.clone();
        div()
            .id(("grid-row", index))
            .flex()
            .items_center()
            .h(px(39.))
            .w_full()
            .cursor_pointer()
            .border_t_1()
            .border_color(alpha(0xffffff, 0.06))
            .text_color(rgb(0xcbd7e2))
            .when(selected, |line| line.bg(alpha(BLUE, 0.08)))
            .hover(|style| style.bg(alpha(0xffffff, 0.05)))
            .children(row.cells.iter().enumerate().map(|(column, cell)| {
                self.grid_cell(id, column)
                    .gap(px(6.))
                    .when_some(cell.color, |element, color| element.text_color(rgb(color)))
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
                            .child(cell.text.clone()),
                    )
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.grid_mut(id).selected = key.clone();
                this.message.clear();
                cx.notify();
            }))
            .into_any_element()
    }
}
