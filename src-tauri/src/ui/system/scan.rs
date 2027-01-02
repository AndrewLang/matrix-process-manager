//! What the Ports and Network pages share: summary cards, the scan list with
//! its toolbar and table, and the selection's details card.

use super::{
    hint::{hint, hint_items, table_hint},
    layout::{Panel, Track},
    side_pane::{self, side_pane, Side},
    widgets::{bi, draw, fit, glyph, Action, Ink, Keep, Label},
};
use crate::ui::{view_models::AppViewModel, views::common::locale_time};
use gaf::{
    BindError, Binding, Button, Color, ComboBox, Control, ControlTreeBuilder, CornerRadii,
    EmptyState, EventPhase, FluentPalette, GafError, InfoBar, InfoBarSeverity, InputEvent, Point,
    Rect, RenderContext, SemanticItem, SemanticRole, Signal, Size, Spinner, StableId, Subscription,
    TableCell, TableColumn, TableColumnWidth, TableRow, TableView, TextBox, TextMeasure, TextStyle,
    ThemeService, ViewScope,
};
use std::{
    any::Any,
    collections::{hash_map::DefaultHasher, HashMap},
    hash::{Hash, Hasher},
    rc::Rc,
};

pub const DETAILS_WIDTH: f32 = 300.;
const DETAILS_PADDING: f32 = 16.;
const STATS_HEIGHT: f32 = 88.;
const ERROR_HEIGHT: f32 = 48.;
const HEADER: f32 = 40.;

/// The time of a scan given as Unix seconds.
pub fn scanned_at(value: Option<&str>) -> String {
    value
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .map(|seconds| locale_time(seconds, false))
        .unwrap_or_else(|| "Not scanned".into())
}

/// A card with a caption, a live value and a live note.
pub struct Stat {
    theme: ThemeService,
    label: &'static str,
    value: Box<dyn Fn() -> String>,
    note: Box<dyn Fn() -> String>,
    color: fn(&FluentPalette) -> Color,
    icon: Option<&'static str>,
    value_size: f32,
    bounds: Rect,
}

impl Stat {
    pub fn new(
        theme: &ThemeService,
        label: &'static str,
        value: impl Fn() -> String + 'static,
        note: impl Fn() -> String + 'static,
    ) -> Self {
        Self {
            theme: theme.clone(),
            label,
            value: Box::new(value),
            note: Box::new(note),
            color: |palette| palette.text,
            icon: None,
            value_size: 24.,
            bounds: Rect::default(),
        }
    }

    pub fn color(mut self, color: fn(&FluentPalette) -> Color) -> Self {
        self.color = color;
        self
    }

    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Small values wrap onto a second line when the card is tall enough.
    pub fn value_size(mut self, size: f32) -> Self {
        self.value_size = size;
        self
    }
}

impl Control for Stat {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let width = self.bounds.size().width() - 24.;
        if width <= 0. {
            return Ok(());
        }
        let palette = FluentPalette::of(&self.theme);
        context.draw_surface(
            self.bounds,
            CornerRadii::all(8.),
            palette.card,
            palette.card_stroke,
            1.,
        );
        let x = self.bounds.origin().x() + 12.;
        let y = self.bounds.origin().y();
        let bottom = y + self.bounds.size().height();
        let mut left = x;
        if let Some(icon) = self.icon {
            glyph(context, x + 7., y + 20., icon, 14., palette.text_secondary)?;
            left += 22.;
        }
        draw(
            context,
            left,
            y + 20.,
            self.label,
            12.,
            TextStyle::BODY,
            palette.text_secondary,
        )?;
        let value = (self.value)();
        let color = (self.color)(&palette);
        let size = self.value_size;
        if size < 20. {
            let lines = TextMeasure::wrap(&value, size, TextStyle::STRONG, width);
            let count = lines.len();
            for (index, line) in lines.into_iter().take(2).enumerate() {
                let line = if index == 1 && count > 2 {
                    format!("{line}\u{2026}")
                } else {
                    line
                };
                draw(
                    context,
                    x,
                    y + 44. + index as f32 * 20.,
                    &fit(&line, size, TextStyle::STRONG, width),
                    size,
                    TextStyle::STRONG,
                    color,
                )?;
            }
        } else {
            draw(
                context,
                x,
                y + 45.,
                &fit(&value, size, TextStyle::STRONG, width),
                size,
                TextStyle::STRONG,
                color,
            )?;
        }
        draw(
            context,
            x,
            bottom - 17.,
            &fit(&(self.note)(), 12., TextStyle::BODY, width),
            12.,
            TextStyle::BODY,
            palette.text_secondary,
        )
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, self.label))
    }

    fn semantic_value_snapshot(&self) -> Option<String> {
        Some(format!("{}, {}", (self.value)(), (self.note)()))
    }
}

/// A scan result row: the ViewModel's key and the text of each column.
pub type Row = (String, Vec<String>);

/// The rows with table keys, which stay unique when the ViewModel's repeat.
fn keyed(rows: Vec<Row>) -> Vec<(StableId, String, Vec<String>)> {
    let mut seen: HashMap<String, u64> = HashMap::new();
    rows.into_iter()
        .map(|(key, cells)| {
            let count = seen.entry(key.clone()).or_default();
            let id = row_id(&key, *count);
            *count += 1;
            (id, key, cells)
        })
        .collect()
}

fn row_id(key: &str, occurrence: u64) -> StableId {
    let mut hasher = DefaultHasher::new();
    (key, occurrence).hash(&mut hasher);
    StableId::new(hasher.finish())
}

fn key_of(rows: &dyn Fn() -> Vec<Row>, id: StableId) -> Option<String> {
    keyed(rows())
        .into_iter()
        .find(|row| row.0 == id)
        .map(|row| row.1)
}

/// A `TableView` over rows the ViewModel sorts: header clicks go to it, since
/// the table's own ordering cannot compare addresses.
pub struct ScanTable {
    theme: ThemeService,
    table: TableView,
    columns: usize,
    sort: Signal<Option<(usize, bool)>>,
    toggle_sort: Box<dyn Fn(usize)>,
    empty: Box<dyn Fn() -> &'static str>,
    _selection: (Subscription<String>, Subscription<Option<StableId>>),
    bounds: Rect,
}

impl ScanTable {
    /// `columns` are headers with widths; `selected` is the ViewModel's key.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        theme: &ThemeService,
        name: &'static str,
        columns: &[(&'static str, TableColumnWidth)],
        rows: impl Fn() -> Vec<Row> + 'static,
        sort: Signal<Option<(usize, bool)>>,
        toggle_sort: impl Fn(usize) + 'static,
        selected: Signal<String>,
        select: impl Fn(String) + 'static,
        empty: impl Fn() -> &'static str + 'static,
    ) -> Result<Self, GafError> {
        let rows: Rc<dyn Fn() -> Vec<Row>> = Rc::new(rows);
        let current = selected.get();
        let selection = Signal::new((!current.is_empty()).then(|| row_id(&current, 0)));

        let mirror = selection.clone();
        let source = rows.clone();
        let follow = selected.subscribe(move |key: String| {
            let shown = mirror.get().and_then(|id| key_of(&*source, id));
            if shown.as_deref() != Some(key.as_str()) {
                mirror.set((!key.is_empty()).then(|| row_id(&key, 0)));
            }
        });
        let source = rows.clone();
        let pick = selection.subscribe(move |id: Option<StableId>| {
            if let Some(key) = id.and_then(|id| key_of(&*source, id)) {
                if key != selected.get() {
                    select(key);
                }
            }
        });

        let source = rows.clone();
        let table = TableView::new(
            name,
            columns
                .iter()
                .map(|(header, width)| TableColumn::new(*header, *width))
                .collect(),
            move || {
                keyed(source())
                    .into_iter()
                    .map(|(id, _, cells)| {
                        TableRow::new(id, cells.into_iter().map(TableCell::Text).collect())
                    })
                    .collect()
            },
        )?
        .with_selection(selection, || true)
        .with_empty_text(" ")
        .with_theme(theme.clone());

        Ok(Self {
            theme: theme.clone(),
            table,
            columns: columns.len(),
            sort,
            toggle_sort: Box::new(toggle_sort),
            empty: Box::new(empty),
            _selection: (follow, pick),
            bounds: Rect::default(),
        })
    }

    /// The column a header's key stands for: the table keys them down from
    /// `u64::MAX`.
    fn column(&self, key: StableId) -> Option<usize> {
        let column = u64::MAX - key.get();
        (column < self.columns as u64).then_some(column as usize)
    }

    /// The column and bounds of the header matching `matches`.
    fn header(
        &self,
        items: &[SemanticItem],
        matches: impl Fn(usize, Rect) -> bool,
    ) -> Option<(usize, Rect)> {
        items
            .iter()
            .filter_map(|item| Some((self.column(item.key())?, item.bounds())))
            .find(|(column, bounds)| matches(*column, *bounds))
    }
}

impl Control for ScanTable {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        self.table.measure(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.table.arrange(bounds);
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        self.table.paint(context)?;
        let origin = self.bounds.origin();
        let size = self.bounds.size();
        if size.width() < 40. || size.height() < HEADER {
            return Ok(());
        }
        let palette = FluentPalette::of(&self.theme);
        let mut clip = context.push_clip(self.bounds);
        // Headers, then the rows in view.
        let items = self.table.semantic_items();
        if let Some((sorted, descending)) = self.sort.get() {
            if let Some((_, header)) = self.header(&items, |column, _| column == sorted) {
                glyph(
                    &mut clip,
                    header.origin().x() + header.size().width() - 14.,
                    header.origin().y() + HEADER / 2.,
                    if descending {
                        "chevron-down"
                    } else {
                        "chevron-up"
                    },
                    12.,
                    palette.text,
                )?;
            }
        }
        if items.iter().all(|item| self.column(item.key()).is_some()) {
            let message = (self.empty)();
            let width = TextMeasure::width(message, 14., TextStyle::BODY);
            draw(
                &mut clip,
                origin.x() + (size.width() - width) / 2.,
                origin.y() + HEADER + (size.height() - HEADER) / 2.,
                message,
                14.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
        }
        Ok(())
    }

    fn paint_overlay(&self, context: &mut RenderContext) -> Result<(), GafError> {
        self.table.paint_overlay(context)
    }

    fn overlay_escapes_clip(&self) -> bool {
        self.table.overlay_escapes_clip()
    }

    fn popup_surfaces(&self) -> Vec<Rect> {
        self.table.popup_surfaces()
    }

    fn overlay_bounds(&self) -> Option<Rect> {
        self.table.overlay_bounds()
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if let (EventPhase::Target, InputEvent::ActivateAt(point)) = (phase, event) {
            if point.y() < self.bounds.origin().y() + HEADER {
                let items = self.table.semantic_items();
                let header = self.header(&items, |_, bounds| bounds.contains(*point));
                return Ok(header
                    .map(|(column, _)| (self.toggle_sort)(column))
                    .is_some());
            }
        }
        self.table.on_event(event, phase)
    }

    fn focusable(&self) -> bool {
        self.table.focusable()
    }

    fn focus_changed(&mut self, focused: bool) {
        self.table.focus_changed(focused);
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        self.table.hover_changed(position)
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        self.table.semantics()
    }

    fn semantic_items(&self) -> Vec<SemanticItem> {
        self.table.semantic_items()
    }

    fn activate_semantic_item(&mut self, key: StableId) -> Result<bool, GafError> {
        if let Some(column) = self.column(key) {
            (self.toggle_sort)(column);
            return Ok(true);
        }
        self.table.activate_semantic_item(key)
    }
}

/// A drop-down filter bound to a ViewModel index.
pub struct Filter {
    pub name: &'static str,
    pub options: [&'static str; 3],
    pub width: f32,
    pub index: usize,
    pub set: Box<dyn Fn(usize)>,
}

/// Everything above and beside the details card.
pub struct ScanPage {
    pub name: &'static str,
    pub stats: Vec<Stat>,
    pub error: Signal<String>,
    /// The status text, such as "Endpoint copied.".
    pub message: Signal<String>,
    pub loading: Signal<bool>,
    pub scanning: &'static str,
    pub count: Box<dyn Fn() -> String>,
    pub query: Signal<String>,
    pub placeholder: &'static str,
    pub filters: Vec<Filter>,
    pub refresh: Rc<dyn Fn()>,
    pub table: ScanTable,
    pub app: Rc<AppViewModel>,
    /// Names the details pane to remember whether it is collapsed.
    pub pane: &'static str,
}

impl ScanPage {
    /// Builds the page and returns the row the details card goes into.
    pub fn build(
        self,
        ui: &mut ControlTreeBuilder,
        scope: &ViewScope,
        theme: &ThemeService,
    ) -> Result<ViewScope, BindError> {
        let failed = self.error.clone();
        let page = ui.container(
            scope,
            Panel::adaptive_column(self.name, move |_| {
                let mut tracks = vec![Track::Px(STATS_HEIGHT)];
                if !failed.get().is_empty() {
                    tracks.push(Track::Px(ERROR_HEIGHT));
                }
                tracks.push(Track::Fill(1.));
                tracks
            })
            .gap(12.)
            .padding_each([24., 0., 24., 16.]),
        )?;

        let stats = ui.container(
            &page,
            Panel::row("Summary", vec![Track::Fill(1.); self.stats.len()]).gap(8.),
        )?;
        for stat in self.stats {
            ui.add(&stats, stat)?;
        }

        let failed = self.error.clone();
        let error = ui.container(
            &page,
            Panel::column("Error", vec![Track::Fill(1.)])
                .visible_when(move || !failed.get().is_empty()),
        )?;
        let message = self.error;
        ui.add(
            &error,
            InfoBar::new(
                "Error",
                "Error",
                Signal::new(InfoBarSeverity::Error).read_only(),
                Signal::new(true),
            )?
            .with_message_binding(move || message.get())
            .with_closable(|| false)
            .with_theme(theme.clone()),
        )?;

        let app = self.app.clone();
        let pane = self.pane;
        let body = ui.container(
            &page,
            Panel::adaptive_row("Results", move |_| {
                let width = side_pane::width(&app, pane, DETAILS_WIDTH);
                vec![Track::Fill(1.), Track::Px(width)]
            })
            .gap(12.),
        )?;
        let card = ui.container(
            &body,
            Panel::column(
                self.name,
                vec![
                    Track::Px(56.),
                    Track::Px(28.),
                    Track::Fill(1.),
                    Track::Px(0.),
                ],
            )
            .padding(1.)
            .card(theme),
        )?;

        let mut tracks = vec![Track::Fill(1.)];
        tracks.extend(self.filters.iter().map(|filter| Track::Px(filter.width)));
        tracks.push(Track::Px(112.));
        let toolbar = ui.container(&card, Panel::row("Filters", tracks).gap(8.).padding(12.))?;
        ui.add(
            &toolbar,
            TextBox::new(
                "Search",
                Binding::new(self.query, String::clone, |value| Ok(value.to_owned())),
            )
            .with_placeholder(self.placeholder)
            .with_theme(theme.clone(), None),
        )?;
        let mut subscriptions: Vec<Box<dyn Any>> = vec![];
        for filter in self.filters {
            let selected = Signal::new(Some(StableId::new(filter.index as u64 + 1)));
            let set = filter.set;
            subscriptions.push(Box::new(selected.subscribe(
                move |key: Option<StableId>| {
                    if let Some(key) = key {
                        set(key.get() as usize - 1);
                    }
                },
            )));
            let options = filter
                .options
                .iter()
                .enumerate()
                .map(|(index, option)| (StableId::new(index as u64 + 1), option.to_string()))
                .collect();
            let combo = ComboBox::new(filter.name, options, selected)?.with_theme(theme.clone());
            let tip = format!("Filter by {}", filter.name.to_lowercase());
            ui.add(&toolbar, hint(theme, combo, tip))?;
        }
        for (label, busy) in [("Refresh", false), ("Scanning", true)] {
            let loading = self.loading.clone();
            let holder = ui.container(
                &toolbar,
                Panel::column(label, vec![Track::Fill(1.)])
                    .visible_when(move || loading.get() == busy),
            )?;
            let refresh = self.refresh.clone();
            let loading = self.loading.clone();
            let scan = Button::new(
                label,
                Action::new(move || refresh()).enabled_when(move || !loading.get()),
            )?
            .with_icon(bi("arrow-clockwise"))
            .with_theme(theme.clone(), None);
            ui.add(&holder, hint(theme, scan, "Scan again"))?;
        }

        let loading = self.loading.clone();
        let status = ui.container(
            &card,
            Panel::adaptive_row("Scan status", move |_| {
                let mut tracks = vec![Track::Fill(1.); 2];
                if loading.get() {
                    tracks.insert(0, Track::Px(16.));
                }
                tracks
            })
            .gap(8.)
            .padding_each([12., 0., 12., 8.]),
        )?;
        let loading = self.loading.clone();
        let spinning = ui.container(
            &status,
            Panel::column("Progress", vec![Track::Fill(1.)]).visible_when(move || loading.get()),
        )?;
        ui.add(
            &spinning,
            Spinner::new_indeterminate(self.scanning, self.loading.read_only())?
                .with_size(16.)
                .with_theme(theme.clone()),
        )?;
        let loading = self.loading;
        let (scanning, count) = (self.scanning, self.count);
        ui.add(
            &status,
            Label::new(theme, move || {
                if loading.get() {
                    scanning.to_owned()
                } else {
                    count()
                }
            })
            .size(12.)
            .secondary(),
        )?;
        let message = self.message;
        ui.add(
            &status,
            Label::new(theme, move || message.get())
                .size(12.)
                .ink(Ink::Success)
                .align_right(),
        )?;

        ui.add(&card, hint_items(theme, self.table, table_hint))?;
        ui.add(&card, Keep(subscriptions))?;
        Ok(body)
    }
}

/// The details card: `hint` until something is selected, then the returned
/// column, which starts with a caption, a large value and a note.
#[allow(clippy::too_many_arguments)]
pub fn details_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    app: &Rc<AppViewModel>,
    pane: &'static str,
    icon: &'static str,
    hint: &'static str,
    selected: impl Fn() -> bool + 'static,
    summary: (
        &'static str,
        impl Fn() -> String + 'static,
        impl Fn() -> String + 'static,
    ),
    rows: usize,
    actions: usize,
) -> Result<ViewScope, BindError> {
    let pane = side_pane(
        ui,
        parent,
        theme,
        app,
        pane,
        Side::Right,
        || "Details".into(),
        || true,
    )?;
    let card = ui.container(
        &pane,
        Panel::column("Details", vec![Track::Fill(1.)]).padding(DETAILS_PADDING),
    )?;
    let selected = Rc::new(selected);
    let shown = selected.clone();
    let mut tracks = vec![
        Track::Px(18.),
        Track::Px(26.),
        Track::Px(18.),
        Track::Px(rows as f32 * 36.),
    ];
    tracks.extend(vec![Track::Px(32.); actions]);
    let content = ui.container(
        &card,
        Panel::column("Selection", tracks)
            .gap(8.)
            .visible_when(move || shown()),
    )?;
    let empty = ui.container(
        &card,
        Panel::column("No selection", vec![Track::Fill(1.)]).visible_when(move || !selected()),
    )?;
    ui.add(&empty, EmptyState::new(theme, bi(icon), hint))?;

    let (caption, value, note) = summary;
    ui.add(&content, Label::fixed(theme, caption).size(12.).secondary())?;
    ui.add(&content, Label::new(theme, value).size(18.).strong())?;
    ui.add(&content, Label::new(theme, note).size(12.).secondary())?;
    Ok(content)
}

/// A value ellipsized to share a details row with its `term`.
pub fn fitted(term: &str, value: impl Fn() -> String + 'static) -> impl Fn() -> String + 'static {
    let width =
        DETAILS_WIDTH - 2. * DETAILS_PADDING - TextMeasure::width(term, 14., TextStyle::BODY) - 16.;
    move || fit(&value(), 14., TextStyle::BODY, width).into_owned()
}

pub fn action_button(
    theme: &ThemeService,
    label: &str,
    icon: &'static str,
    action: Action,
) -> Result<Button, GafError> {
    Ok(Button::new(label, action)?
        .with_icon(bi(icon))
        .with_theme(theme.clone(), None))
}
