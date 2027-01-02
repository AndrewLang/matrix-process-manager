//! A table whose cells hold what `TableView` cannot: check boxes, group
//! chevrons, application icons, links, tinted badges and buttons.

use super::{
    hint::Hint,
    widgets::{draw, fit, glyph, TABLE_TEXT},
};
use crate::ui::view_models::TableState;
use gaf::{
    Color, Control, CornerRadii, EventPhase, FluentPalette, GafError, InputEvent, Point,
    RasterImage, Rect, RenderContext, ResizeAxis, ScrollAction, ScrollBar, ScrollDelta,
    SemanticItem, SemanticRole, Size, StableId, TextMeasure, TextStyle, ThemeService,
};
use std::{cell::Cell as Value, mem, rc::Rc};

const HEADER: f32 = 36.;
const PAD: f32 = 8.;
const LINE: f32 = 18.;
const ACTION: f32 = 28.;
/// The narrowest a column can be dragged to.
const MIN_WIDTH: f32 = 40.;

#[derive(Clone, Copy)]
pub enum Width {
    Fixed(f32),
    /// A share of the width left by the fixed columns, at least `min` while
    /// there is room for every minimum.
    Weight {
        weight: f32,
        min: f32,
    },
}

pub struct Column {
    pub label: &'static str,
    pub width: Width,
    /// Aligns the header and text cells to the right.
    pub right: bool,
    pub sortable: bool,
}

impl Column {
    pub fn fixed(label: &'static str, width: f32) -> Self {
        Self::new(label, Width::Fixed(width))
    }

    /// A share of the remaining width, at least `min`.
    pub fn shared(label: &'static str, weight: f32, min: f32) -> Self {
        Self::new(label, Width::Weight { weight, min })
    }

    fn new(label: &'static str, width: Width) -> Self {
        Self {
            label,
            width,
            right: false,
            sortable: !label.is_empty(),
        }
    }

    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }

    pub fn unsortable(mut self) -> Self {
        self.sortable = false;
        self
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Copy)]
pub enum Shade {
    Primary,
    Secondary,
    Accent,
}

pub enum Picture {
    Image(RasterImage),
    Glyph(&'static str),
}

pub struct Text {
    pub text: String,
    pub shade: Shade,
    pub strong: bool,
    pub mono: bool,
    pub indent: f32,
    /// Makes the text itself clickable, as part 0 of its cell, with this
    /// tooltip.
    pub link: Option<&'static str>,
    /// A small chip after the text.
    pub tag: Option<String>,
    pub picture: Option<Picture>,
}

impl Text {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            shade: Shade::Primary,
            strong: false,
            mono: false,
            indent: 0.,
            link: None,
            tag: None,
            picture: None,
        }
    }

    pub fn secondary(mut self) -> Self {
        self.shade = Shade::Secondary;
        self
    }

    pub fn accent(mut self) -> Self {
        self.shade = Shade::Accent;
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    fn style(&self) -> TextStyle {
        if self.mono {
            TextStyle::CODE
        } else if self.strong {
            TextStyle::STRONG
        } else {
            TextStyle::BODY
        }
    }
}

pub struct ActionButton {
    pub glyph: &'static str,
    /// The tooltip, which disabled buttons show too.
    pub label: &'static str,
    pub enabled: bool,
}

pub enum Cell {
    Empty,
    /// A check box; the whole cell is part 0.
    Check(bool),
    Chevron(bool),
    /// Filled while running.
    Dot(bool),
    Text(Text),
    /// One line each; linked lines are parts by their index.
    Lines(Vec<(String, bool)>),
    Badge(String, Tone),
    /// Icon buttons, parts by their index.
    Actions(Vec<ActionButton>),
    /// A text button, part 0, and its tooltip.
    Button(&'static str, &'static str),
}

/// A click on a row, or on a part of one of its cells.
#[derive(Clone, Copy)]
pub enum Hit {
    Row,
    Part { column: usize, part: usize },
}

pub struct Row {
    pub key: StableId,
    pub cells: Vec<Cell>,
    pub selected: bool,
    /// Whether the arrow keys can move to the row.
    pub selectable: bool,
    /// The tooltip of a click on the row outside its parts, if that does
    /// anything.
    pub hint: Option<&'static str>,
    pub click: Box<dyn Fn(Hit)>,
}

impl Row {
    fn height(&self, minimum: f32) -> f32 {
        let lines = self
            .cells
            .iter()
            .map(|cell| match cell {
                Cell::Lines(lines) => lines.len(),
                _ => 1,
            })
            .max()
            .unwrap_or(1);
        (lines as f32 * LINE + 2. * PAD).max(minimum)
    }
}

pub struct OpsTable {
    name: &'static str,
    theme: ThemeService,
    columns: Box<dyn Fn() -> Vec<Column>>,
    rows: Box<dyn Fn() -> Vec<Row>>,
    empty: Box<dyn Fn() -> &'static str>,
    state: Option<Rc<TableState>>,
    row_height: f32,
    bounds: Rect,
    scroll: Value<f32>,
    hovered: Option<Point>,
    grab: Option<f32>,
    /// The column being resized, every width when the drag started and where
    /// it started.
    resizing: Option<(usize, Vec<f32>, f32)>,
    focused: bool,
}

impl OpsTable {
    pub fn new(
        name: &'static str,
        theme: ThemeService,
        columns: impl Fn() -> Vec<Column> + 'static,
        rows: impl Fn() -> Vec<Row> + 'static,
        empty: impl Fn() -> &'static str + 'static,
    ) -> Self {
        Self {
            name,
            theme,
            columns: Box::new(columns),
            rows: Box::new(rows),
            empty: Box::new(empty),
            state: None,
            row_height: 42.,
            bounds: Rect::default(),
            scroll: Value::new(0.),
            hovered: None,
            grab: None,
            resizing: None,
            focused: false,
        }
    }

    /// Lets the columns be resized and sorted: header clicks set the sort,
    /// which `rows` applies.
    pub fn with_state(mut self, state: Rc<TableState>) -> Self {
        self.state = Some(state);
        self
    }

    /// The height of single-line rows.
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Adds tooltips to the headers, rows, links and buttons.
    pub fn hinted(self) -> Hint<Self> {
        let theme = self.theme.clone();
        Hint::new(&theme, self, |table, point, _| table.hint_at(point))
    }

    fn hint_at(&self, point: Point) -> Option<(Rect, String)> {
        if !self.bounds.contains(point) {
            return None;
        }
        let columns = (self.columns)();
        let placed = self.place(&columns);
        let column_at = || {
            placed
                .iter()
                .position(|&(x, width)| point.x() >= x && point.x() < x + width)
        };
        if self.in_header(point) {
            let top = self.bounds.origin().y();
            if let Some(index) = self.resize_handle(point) {
                let (x, width) = placed[index];
                let edge = rect(x + width - 4., top, 8., HEADER).ok()?;
                return Some((edge, "Drag to resize".into()));
            }
            self.state.as_ref()?;
            let index = column_at()?;
            let column = &columns[index];
            let (x, width) = placed[index];
            if !column.sortable {
                return None;
            }
            let header = rect(x, top, width, HEADER).ok()?;
            return Some((header, format!("Sort by {}", column.label)));
        }
        let rows = (self.rows)();
        if self
            .scroll_bar(&rows)
            .ok()?
            .is_some_and(|bar| bar.track().contains(point))
        {
            return None;
        }
        let (index, top) = self.row_at(&rows, point)?;
        let row = &rows[index];
        let height = row.height(self.row_height);
        if let Some(column) = column_at() {
            let (x, width) = placed[column];
            let area = rect(x, top, width, height).ok()?;
            if let Some(found) = row
                .cells
                .get(column)
                .and_then(|cell| Self::cell_hint(cell, area, point))
            {
                return Some(found);
            }
        }
        let width = self.bounds.size().width() - ScrollBar::SIZE;
        let area = rect(self.bounds.origin().x(), top, width, height).ok()?;
        Some((area, row.hint?.into()))
    }

    fn cell_hint(cell: &Cell, area: Rect, point: Point) -> Option<(Rect, String)> {
        let middle = area.origin().y() + area.size().height() / 2.;
        match cell {
            // Disabled buttons are not parts, but still explain themselves.
            Cell::Actions(actions) => actions.iter().enumerate().find_map(|(index, action)| {
                let bounds = Self::action_rect(area.origin().x(), middle, index).ok()?;
                bounds
                    .contains(point)
                    .then(|| (bounds, action.label.into()))
            }),
            Cell::Chevron(expanded) => {
                let text = if *expanded { "Collapse" } else { "Expand" };
                Some((area, text.into()))
            }
            _ => {
                let (_, bounds) = Self::parts(cell, area)
                    .ok()?
                    .into_iter()
                    .find(|(_, bounds)| bounds.contains(point))?;
                let text = match cell {
                    Cell::Check(true) => "Deselect",
                    Cell::Check(false) => "Select",
                    Cell::Text(text) => text.link?,
                    Cell::Lines(_) => "Open in browser",
                    Cell::Button(_, hint) => hint,
                    _ => return None,
                };
                Some((bounds, text.into()))
            }
        }
    }

    /// Each column's left edge and width.
    fn place(&self, columns: &[Column]) -> Vec<(f32, f32)> {
        let width = (self.bounds.size().width() - ScrollBar::SIZE).max(0.);
        let dragged = self
            .state
            .as_ref()
            .map(|state| state.widths.get())
            .filter(|widths| widths.len() == columns.len());
        let spans: Vec<Width> = columns
            .iter()
            .enumerate()
            .map(
                |(index, column)| match (column.width, dragged.as_ref().map(|w| w[index])) {
                    (Width::Fixed(_), Some(size)) => Width::Fixed(size),
                    (Width::Weight { .. }, Some(size)) => Width::Weight {
                        weight: size,
                        min: MIN_WIDTH,
                    },
                    (span, None) => span,
                },
            )
            .collect();
        let mut fixed = 0.;
        let mut total = 0.;
        for span in &spans {
            match *span {
                Width::Fixed(size) => fixed += size,
                Width::Weight { weight, .. } => total += weight,
            }
        }
        let free = (width - fixed).max(0.);
        let sizes: Vec<f32> = spans
            .iter()
            .map(|span| match *span {
                Width::Fixed(size) => size,
                Width::Weight { weight, min } => (free * weight / total).max(min),
            })
            .collect();
        // Narrow columns, such as badges, keep their width while the rest give
        // up theirs to fit.
        let floor = |size: f32| size.min(84.);
        let (weighted, floors) = spans
            .iter()
            .zip(&sizes)
            .filter(|(span, _)| matches!(span, Width::Weight { .. }))
            .fold((0., 0.), |(sum, floors), (_, &size)| {
                (sum + size, floors + floor(size))
            });
        let kept = if weighted > free && weighted > floors {
            ((free - floors) / (weighted - floors)).max(0.)
        } else {
            1.
        };
        let mut x = self.bounds.origin().x();
        spans
            .iter()
            .zip(sizes)
            .map(|(span, size)| {
                let size = match span {
                    Width::Fixed(_) => size,
                    Width::Weight { .. } => floor(size) + (size - floor(size)) * kept,
                };
                let placed = (x, size);
                x += size;
                placed
            })
            .collect()
    }

    fn body(&self) -> Result<Rect, GafError> {
        rect(
            self.bounds.origin().x(),
            self.bounds.origin().y() + HEADER,
            self.bounds.size().width(),
            self.bounds.size().height() - HEADER,
        )
    }

    fn height(&self, rows: &[Row]) -> f32 {
        rows.iter().map(|row| row.height(self.row_height)).sum()
    }

    fn scroll_bar(&self, rows: &[Row]) -> Result<Option<ScrollBar>, GafError> {
        ScrollBar::new(
            self.body()?,
            self.height(rows),
            self.scroll.get(),
            false,
            false,
        )
    }

    fn clamp(&self, rows: &[Row]) -> Result<(), GafError> {
        let limit = (self.height(rows) - self.body()?.size().height()).max(0.);
        self.scroll.set(self.scroll.get().clamp(0., limit));
        Ok(())
    }

    /// The row index under `point` and its top edge.
    fn row_at(&self, rows: &[Row], point: Point) -> Option<(usize, f32)> {
        let body = self.body().ok()?;
        if !body.contains(point) {
            return None;
        }
        let mut y = body.origin().y() - self.scroll.get();
        for (index, row) in rows.iter().enumerate() {
            let height = row.height(self.row_height);
            if point.y() >= y && point.y() < y + height {
                return Some((index, y));
            }
            y += height;
        }
        None
    }

    /// The clickable areas of a cell, by part; disabled parts are absent.
    fn parts(cell: &Cell, area: Rect) -> Result<Vec<(usize, Rect)>, GafError> {
        let (x, y) = (area.origin().x(), area.origin().y());
        let (width, height) = (area.size().width(), area.size().height());
        let middle = y + height / 2.;
        Ok(match cell {
            Cell::Check(_) => vec![(0, area)],
            Cell::Text(text) if text.link.is_some() => {
                let left = x + PAD + text.indent;
                let shown = TextMeasure::width(&text.text, TABLE_TEXT, text.style())
                    .min((width - 2. * PAD - text.indent).max(0.));
                vec![(0, rect(left, middle - 10., shown, 20.)?)]
            }
            Cell::Lines(lines) => {
                let top = middle - lines.len() as f32 * LINE / 2.;
                let mut parts = Vec::new();
                for (index, (text, link)) in lines.iter().enumerate() {
                    if *link {
                        let shown = TextMeasure::width(text, 12., TextStyle::CODE)
                            .min((width - 2. * PAD).max(0.));
                        let y = top + index as f32 * LINE;
                        parts.push((index, rect(x + PAD, y, shown, LINE)?));
                    }
                }
                parts
            }
            Cell::Actions(actions) => actions
                .iter()
                .enumerate()
                .filter(|(_, action)| action.enabled)
                .map(|(index, _)| Ok((index, Self::action_rect(x, middle, index)?)))
                .collect::<Result<_, GafError>>()?,
            Cell::Button(label, _) => {
                let size = TextMeasure::width(label, 13., TextStyle::BODY).ceil() + 20.;
                vec![(0, rect(x + width - size - PAD, middle - 13., size, 26.)?)]
            }
            _ => Vec::new(),
        })
    }

    fn action_rect(x: f32, middle: f32, index: usize) -> Result<Rect, GafError> {
        rect(
            x + PAD + index as f32 * (ACTION + 4.),
            middle - ACTION / 2.,
            ACTION,
            ACTION,
        )
    }

    fn click(&self, point: Point) -> Result<bool, GafError> {
        let rows = (self.rows)();
        let Some((index, top)) = self.row_at(&rows, point) else {
            return Ok(false);
        };
        let row = &rows[index];
        let columns = self.place(&(self.columns)());
        for (column, ((x, width), cell)) in columns.into_iter().zip(&row.cells).enumerate() {
            if point.x() < x || point.x() >= x + width {
                continue;
            }
            let area = rect(x, top, width, row.height(self.row_height))?;
            if let Some((part, _)) = Self::parts(cell, area)?
                .into_iter()
                .find(|(_, area)| area.contains(point))
            {
                (row.click)(Hit::Part { column, part });
                return Ok(true);
            }
        }
        (row.click)(Hit::Row);
        Ok(true)
    }

    /// The column whose right edge is under `point`, in the header. The edge
    /// between two labeled columns can be dragged.
    fn resize_handle(&self, point: Point) -> Option<usize> {
        self.state.as_ref()?;
        if !self.in_header(point) {
            return None;
        }
        let columns = (self.columns)();
        self.place(&columns)
            .into_iter()
            .enumerate()
            .find(|&(index, (x, width))| {
                (point.x() - (x + width)).abs() <= 4.
                    && !columns[index].label.is_empty()
                    && columns
                        .get(index + 1)
                        .is_some_and(|next| !next.label.is_empty())
            })
            .map(|(index, _)| index)
    }

    fn in_header(&self, point: Point) -> bool {
        let top = self.bounds.origin().y();
        self.bounds.contains(point) && point.y() < top + HEADER
    }

    /// Moves the dragged edge to `x`, taking width from or giving it to the
    /// next column.
    fn drag_column(&self, x: f32) {
        let (Some(state), Some((index, start, origin))) = (&self.state, &self.resizing) else {
            return;
        };
        let pair = start[*index] + start[index + 1];
        let mut widths = start.clone();
        widths[*index] = (start[*index] + x - origin)
            .min(pair - MIN_WIDTH)
            .max(MIN_WIDTH);
        widths[index + 1] = pair - widths[*index];
        state.widths.set(widths);
    }

    /// Sorts by the sortable column whose header is under `point`.
    fn sort_at(&self, point: Point) -> bool {
        let Some(state) = &self.state else {
            return false;
        };
        let columns = (self.columns)();
        let found = self
            .place(&columns)
            .into_iter()
            .position(|(x, width)| point.x() >= x && point.x() < x + width)
            .filter(|&index| columns[index].sortable);
        if let Some(index) = found {
            state.toggle_sort(index);
        }
        found.is_some()
    }

    fn move_selection(&self, delta: isize) -> Result<bool, GafError> {
        let rows = (self.rows)();
        let choices: Vec<usize> = (0..rows.len())
            .filter(|index| rows[*index].selectable)
            .collect();
        let Some(last) = choices.len().checked_sub(1) else {
            return Ok(false);
        };
        let current = choices.iter().position(|index| rows[*index].selected);
        let next = match current {
            Some(at) => at.saturating_add_signed(delta).min(last),
            None => 0,
        };
        let index = choices[next];
        (rows[index].click)(Hit::Row);
        let top: f32 = self.height(&rows[..index]);
        let bottom = top + rows[index].height(self.row_height);
        let visible = self.body()?.size().height();
        if top < self.scroll.get() {
            self.scroll.set(top);
        } else if bottom > self.scroll.get() + visible {
            self.scroll.set(bottom - visible);
        }
        self.clamp(&rows)?;
        Ok(true)
    }

    fn scroll_by(&self, amount: f32) -> Result<bool, GafError> {
        let before = self.scroll.get();
        self.scroll.set(before + amount);
        self.clamp(&(self.rows)())?;
        Ok(before != self.scroll.get())
    }

    fn paint_cell(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        cell: &Cell,
        area: Rect,
        right_aligned: bool,
    ) -> Result<(), GafError> {
        let (x, y) = (area.origin().x(), area.origin().y());
        let (width, height) = (area.size().width(), area.size().height());
        let middle = y + height / 2.;
        let parts = Self::parts(cell, area)?;
        let hovered = |part: usize| {
            self.hovered.is_some_and(|point| {
                parts
                    .iter()
                    .any(|(index, area)| *index == part && area.contains(point))
            })
        };
        match cell {
            Cell::Empty => {}
            Cell::Check(checked) => {
                let mark = rect(x + (width - 18.) / 2., middle - 9., 18., 18.)?;
                if *checked {
                    context.fill_rounded_rect(mark, CornerRadii::all(4.), palette.accent);
                    glyph(
                        context,
                        x + width / 2.,
                        middle,
                        "check-lg",
                        12.,
                        palette.on_accent,
                    )?;
                } else {
                    context.draw_surface(
                        mark,
                        CornerRadii::all(4.),
                        palette.control_alt,
                        palette.control_strong_stroke,
                        1.,
                    );
                }
            }
            Cell::Chevron(expanded) => glyph(
                context,
                x + width / 2.,
                middle,
                if *expanded {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                10.,
                palette.text_secondary,
            )?,
            Cell::Dot(running) => {
                let dot = rect(x + width / 2. - 5., middle - 5., 10., 10.)?;
                if *running {
                    context.fill_rounded_rect(dot, CornerRadii::all(5.), palette.success);
                } else {
                    context.draw_surface(
                        dot,
                        CornerRadii::all(5.),
                        Color::default(),
                        palette.text_tertiary,
                        1.,
                    );
                }
            }
            Cell::Text(text) => {
                let mut left = x + PAD + text.indent;
                let right = x + width - PAD;
                if let Some(picture) = &text.picture {
                    match picture {
                        Picture::Image(image) => {
                            context.draw_image(rect(left, middle - 9., 18., 18.)?, image.clone())
                        }
                        Picture::Glyph(mark) => {
                            glyph(context, left + 9., middle, mark, 14., palette.accent_text)?
                        }
                    }
                    left += 26.;
                }
                let tag = text.tag.as_deref().map(|tag| {
                    let size = TextMeasure::width(tag, 11., TextStyle::BODY).ceil() + 10.;
                    (tag, size.min((right - left) / 2.))
                });
                let room = right - left - tag.map_or(0., |(_, size)| size + 6.);
                if room <= 0. {
                    return Ok(());
                }
                let color = match text.shade {
                    Shade::Primary => palette.text,
                    Shade::Secondary => palette.text_secondary,
                    Shade::Accent => palette.accent_text,
                };
                let color = if hovered(0) {
                    palette.accent_text
                } else {
                    color
                };
                let shown = fit(&text.text, TABLE_TEXT, text.style(), room);
                if right_aligned {
                    left = right - TextMeasure::width(&shown, TABLE_TEXT, text.style());
                }
                draw(
                    context,
                    left,
                    middle,
                    &shown,
                    TABLE_TEXT,
                    text.style(),
                    color,
                )?;
                let used = TextMeasure::width(&shown, TABLE_TEXT, text.style());
                if hovered(0) {
                    context.fill_rect(rect(left, middle + 9., used, 1.)?, color);
                }
                if let Some((tag, size)) = tag {
                    let chip = rect(left + used + 6., middle - 9., size, 18.)?;
                    context.fill_rounded_rect(chip, CornerRadii::all(4.), palette.subtle_hover);
                    let shown = fit(tag, 11., TextStyle::BODY, size - 10.);
                    draw(
                        context,
                        left + used + 11.,
                        middle,
                        &shown,
                        11.,
                        TextStyle::BODY,
                        palette.text_secondary,
                    )?;
                }
            }
            Cell::Lines(lines) => {
                let top = middle - lines.len() as f32 * LINE / 2.;
                for (index, (text, link)) in lines.iter().enumerate() {
                    let line = top + index as f32 * LINE + LINE / 2.;
                    let color = if *link {
                        palette.accent_text
                    } else {
                        palette.text_secondary
                    };
                    let shown = fit(text, 12., TextStyle::CODE, width - 2. * PAD);
                    draw(context, x + PAD, line, &shown, 12., TextStyle::CODE, color)?;
                    if hovered(index) {
                        let used = TextMeasure::width(&shown, 12., TextStyle::CODE);
                        context.fill_rect(rect(x + PAD, line + 8., used, 1.)?, color);
                    }
                }
            }
            Cell::Badge(text, tone) => {
                let (ink, fill) = match tone {
                    Tone::Neutral => (palette.text_secondary, palette.subtle_hover),
                    Tone::Success => (palette.success, palette.success_background),
                    Tone::Warning => (palette.warning, palette.warning_background),
                    Tone::Error => (palette.error, palette.error_background),
                };
                let shown = fit(text, 12., TextStyle::BODY, width - 2. * PAD - 12.);
                let size = TextMeasure::width(&shown, 12., TextStyle::BODY).ceil() + 12.;
                context.fill_rounded_rect(
                    rect(x + PAD, middle - 10., size, 20.)?,
                    CornerRadii::all(4.),
                    fill,
                );
                draw(
                    context,
                    x + PAD + 6.,
                    middle,
                    &shown,
                    12.,
                    TextStyle::BODY,
                    ink,
                )?;
            }
            Cell::Actions(actions) => {
                for (index, action) in actions.iter().enumerate() {
                    let area = Self::action_rect(x, middle, index)?;
                    if hovered(index) {
                        context.fill_rounded_rect(area, CornerRadii::all(4.), palette.subtle_hover);
                    }
                    glyph(
                        context,
                        area.origin().x() + ACTION / 2.,
                        middle,
                        action.glyph,
                        14.,
                        if action.enabled {
                            palette.accent_text
                        } else {
                            palette.text_disabled
                        },
                    )?;
                }
            }
            Cell::Button(label, _) => {
                for (_, area) in &parts {
                    context.draw_surface(
                        *area,
                        CornerRadii::all(4.),
                        if hovered(0) {
                            palette.control_hover
                        } else {
                            palette.control
                        },
                        palette.control_stroke,
                        1.,
                    );
                    draw(
                        context,
                        area.origin().x() + 10.,
                        middle,
                        label,
                        13.,
                        TextStyle::BODY,
                        palette.text,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn paint_header(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        columns: &[Column],
        placed: &[(f32, f32)],
    ) -> Result<(), GafError> {
        let top = self.bounds.origin().y();
        let sort = self.state.as_ref().and_then(|state| state.sort.get());
        for (index, (column, &(x, width))) in columns.iter().zip(placed).enumerate() {
            if !column.label.is_empty() {
                let sorted = sort.filter(|&(sorted, _)| sorted == index);
                let mark = sorted.map_or(0., |_| 16.);
                let shown = fit(column.label, 12., TextStyle::BODY, width - 2. * PAD - mark);
                let used = TextMeasure::width(&shown, 12., TextStyle::BODY);
                let left = if column.right {
                    x + width - PAD - used - mark
                } else {
                    x + PAD
                };
                draw(
                    context,
                    left,
                    top + HEADER / 2.,
                    &shown,
                    12.,
                    TextStyle::BODY,
                    palette.text_secondary,
                )?;
                if let Some((_, descending)) = sorted {
                    let mark = if descending {
                        "chevron-down"
                    } else {
                        "chevron-up"
                    };
                    glyph(
                        context,
                        left + used + 10.,
                        top + HEADER / 2.,
                        mark,
                        10.,
                        palette.text,
                    )?;
                }
            }
            if self.state.is_some() && !column.label.is_empty() {
                context.fill_rect(
                    rect(x + width - 1., top + 8., 1., HEADER - 16.)?,
                    palette.divider,
                );
            }
        }
        context.fill_rect(
            rect(
                self.bounds.origin().x(),
                top + HEADER - 1.,
                self.bounds.size().width(),
                1.,
            )?,
            palette.divider,
        );
        Ok(())
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Result<Rect, GafError> {
    Rect::new(Point::new(x, y)?, Size::new(width.max(0.), height.max(0.))?)
}

impl Control for OpsTable {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        if self.bounds.size().height() <= HEADER {
            return Ok(());
        }
        let palette = FluentPalette::of(&self.theme);
        let rows = (self.rows)();
        self.clamp(&rows)?;
        let columns = (self.columns)();
        let placed = self.place(&columns);
        if self.resizing.is_some()
            || self
                .hovered
                .is_some_and(|point| self.resize_handle(point).is_some())
        {
            context.set_resize_cursor_area(self.bounds, ResizeAxis::Horizontal);
        }
        let mut clip = context.push_clip(self.bounds);
        self.paint_header(&mut clip, &palette, &columns, &placed)?;
        let body = self.body()?;
        let mut clip = clip.push_clip(body);
        let bottom = body.origin().y() + body.size().height();
        let width = self.bounds.size().width() - ScrollBar::SIZE;
        let mut y = body.origin().y() - self.scroll.get();
        for row in &rows {
            let height = row.height(self.row_height);
            if y >= bottom {
                break;
            }
            if y + height > body.origin().y() {
                let area = rect(self.bounds.origin().x(), y, width, height)?;
                if row.selected {
                    let [red, green, blue, _] = palette.accent.channels();
                    clip.fill_rect(area, Color::rgba(red, green, blue, 0x38));
                } else if self
                    .hovered
                    .is_some_and(|point| body.contains(point) && area.contains(point))
                {
                    clip.fill_rect(area, palette.subtle_hover);
                }
                for ((cell, &(x, width)), column) in row.cells.iter().zip(&placed).zip(&columns) {
                    let area = rect(x, y, width, height)?;
                    let mut cell_clip = clip.push_clip(area);
                    self.paint_cell(&mut cell_clip, &palette, cell, area, column.right)?;
                }
                clip.fill_rect(
                    rect(area.origin().x(), y + height - 1., width, 1.)?,
                    palette.divider,
                );
                if row.selected && self.focused && clip.focus_visible() {
                    clip.draw_surface(
                        area,
                        CornerRadii::all(4.),
                        Color::default(),
                        palette.focus,
                        1.,
                    );
                }
            }
            y += height;
        }
        if rows.is_empty() {
            let text = (self.empty)();
            let size = TextMeasure::width(text, 14., TextStyle::BODY);
            draw(
                &mut clip,
                body.origin().x() + (body.size().width() - size).max(0.) / 2.,
                body.origin().y() + 40.,
                text,
                14.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
        }
        if let Some(bar) = self.scroll_bar(&rows)? {
            let over = self.grab.is_some()
                || self
                    .hovered
                    .is_some_and(|point| bar.track().contains(point));
            bar.paint(&mut clip, &palette, over)?;
        }
        Ok(())
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        mem::replace(&mut self.hovered, position) != position
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase != EventPhase::Target {
            return Ok(false);
        }
        let page = self.body()?.size().height();
        match event {
            // Only drags take the press, so that a click arrives as ActivateAt.
            InputEvent::PointerPressed(point) => {
                if let Some(bar) = self
                    .scroll_bar(&(self.rows)())?
                    .filter(|bar| bar.track().contains(*point))
                {
                    let grab = bar.grab(*point);
                    self.scroll.set(bar.seek(*point, grab));
                    self.grab = Some(grab);
                    return Ok(true);
                }
                if let Some(index) = self.resize_handle(*point) {
                    let columns = (self.columns)();
                    let widths = self.place(&columns).into_iter().map(|(_, w)| w).collect();
                    self.resizing = Some((index, widths, point.x()));
                    return Ok(true);
                }
                Ok(false)
            }
            InputEvent::ActivateAt(point) => {
                if self.in_header(*point) {
                    return Ok(self.resize_handle(*point).is_some() || self.sort_at(*point));
                }
                if let Some(bar) = self
                    .scroll_bar(&(self.rows)())?
                    .filter(|bar| bar.track().contains(*point))
                {
                    self.scroll.set(bar.seek(*point, bar.grab(*point)));
                    return Ok(true);
                }
                self.click(*point)
            }
            InputEvent::PointerMoved(point) => {
                if self.resizing.is_some() {
                    self.drag_column(point.x());
                    return Ok(true);
                }
                match (self.grab, self.scroll_bar(&(self.rows)())?) {
                    (Some(grab), Some(bar)) => {
                        self.scroll.set(bar.seek(*point, grab));
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            InputEvent::PointerReleased(_) | InputEvent::PointerCancelled => {
                let resized = self.resizing.take().is_some();
                Ok(self.grab.take().is_some() || resized)
            }
            InputEvent::ScrollAt { delta, .. } => self.scroll_by(match delta {
                ScrollDelta::Lines(lines) => *lines as f32 * 42. * 3.,
                ScrollDelta::Pixels(pixels) => *pixels as f32,
                ScrollDelta::Pages(pages) => *pages as f32 * page,
            }),
            InputEvent::Scroll(action) => match action {
                ScrollAction::Up => self.move_selection(-1),
                ScrollAction::Down => self.move_selection(1),
                ScrollAction::Start => self.move_selection(isize::MIN),
                ScrollAction::End => self.move_selection(isize::MAX),
                ScrollAction::PageUp => self.scroll_by(-page),
                ScrollAction::PageDown => self.scroll_by(page),
                ScrollAction::Left | ScrollAction::Right => Ok(false),
            },
            _ => Ok(false),
        }
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::List, self.name))
    }

    fn semantic_items(&self) -> Vec<SemanticItem> {
        let Ok(body) = self.body() else {
            return Vec::new();
        };
        let bottom = body.origin().y() + body.size().height();
        let mut y = body.origin().y() - self.scroll.get();
        let mut items = Vec::new();
        for row in (self.rows)() {
            let height = row.height(self.row_height);
            let top = y.max(body.origin().y());
            let end = (y + height).min(bottom);
            y += height;
            if end <= top {
                continue;
            }
            let name = row
                .cells
                .iter()
                .filter_map(|cell| match cell {
                    Cell::Text(text) => Some(text.text.clone()),
                    Cell::Badge(text, _) => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(", ");
            if let Ok(area) = rect(body.origin().x(), top, body.size().width(), end - top) {
                items.push(SemanticItem::new(row.key, name, area, row.selected));
            }
        }
        items
    }

    fn activate_semantic_item(&mut self, key: StableId) -> Result<bool, GafError> {
        match (self.rows)().into_iter().find(|row| row.key == key) {
            Some(row) => {
                (row.click)(Hit::Row);
                Ok(true)
            }
            None => Err(GafError::invalid_argument("table target does not exist")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gaf::{StyleSheet, Theme, ThemeRegistry};

    #[test]
    fn tooltips_cover_headers_rows_and_disabled_buttons() {
        let theme = ThemeService::new(
            ThemeRegistry::default(),
            Theme::Dark,
            StyleSheet::parse("").unwrap(),
        );
        let mut table = OpsTable::new(
            "Test",
            theme,
            || vec![Column::fixed("Name", 100.), Column::fixed("Actions", 76.)],
            || {
                vec![Row {
                    key: StableId::new(1),
                    cells: vec![
                        Cell::Text(Text::new("web")),
                        Cell::Actions(vec![ActionButton {
                            glyph: "play-fill",
                            label: "Start",
                            enabled: false,
                        }]),
                    ],
                    selected: false,
                    selectable: true,
                    hint: Some("Show details"),
                    click: Box::new(|_| {}),
                }]
            },
            || "",
        )
        .with_state(Rc::default());
        table.arrange(rect(0., 0., 400., 200.).unwrap());
        let tip = |x, y| {
            let point = Point::new(x, y).unwrap();
            table.hint_at(point).map(|(_, text)| text)
        };

        assert_eq!(tip(50., 18.).as_deref(), Some("Sort by Name"));
        assert_eq!(tip(100., 18.).as_deref(), Some("Drag to resize"));
        assert_eq!(tip(50., 57.).as_deref(), Some("Show details"));
        assert_eq!(tip(122., 57.).as_deref(), Some("Start"));
    }
}
