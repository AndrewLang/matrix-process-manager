//! The System theme's Dashboard: usage history, top consumers, a system summary
//! and a details pane. Also holds the layout pieces the Performance page shares.

use super::{
    layout::{Panel, Track},
    processes::metric_color,
    widgets::{bi, draw, fit, Action, Keep, Label},
};
use crate::{
    models::{ProcessRow, ProcessSnapshot},
    ui::{
        fmt,
        view_models::{DashboardViewModel, MonitorViewModel},
    },
};
use gaf::{
    BindError, Button, ButtonAppearance, CartesianChart, ChartSeries, Color, Control,
    ControlTreeBuilder, CornerRadii, DescriptionList, EventPhase, FluentPalette, GafError,
    InputEvent, ItemContent, ItemVisualState, ListViewBase, ListViewEntry, ListViewSelectionMode,
    PanelChild, PanelLayout, Point, ProgressBar, RangeValue, Rect, RenderContext, ScrollView,
    SemanticAction, SemanticRole, SeriesKind, SeriesStyle, Signal, Size, StableId, StackAlignment,
    StackPanel, TextMeasure, TextStyle, ThemeService, View, ViewBuilder, ViewScope,
};
use std::{cell::RefCell, collections::BTreeMap, num::NonZeroU32, rc::Rc};

const SAMPLES: usize = 60;
const DETAILS_WIDTH: f32 = 272.;

pub struct DashboardPage;

impl View<DashboardViewModel> for DashboardPage {
    fn build(&self, view: &mut ViewBuilder<'_, DashboardViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();

        let shown = vm.clone();
        let page = ui.container(
            &scope,
            Panel::adaptive_row("Dashboard", move |_| {
                if shown.details_closed.get() {
                    vec![Track::Px(0.), Track::Fill(1.)]
                } else {
                    vec![Track::Px(0.), Track::Fill(1.), Track::Px(DETAILS_WIDTH)]
                }
            })
            .gap(12.)
            .padding_each([24., 0., 24., 16.]),
        )?;

        let mut keep: Vec<Box<dyn std::any::Any>> = Vec::new();
        let source = vm.clone();
        let (consumers, subscription) =
            consumer_list(&theme, &vm.monitor, move || source.top_consumers(), true)?;
        keep.push(subscription);

        let percents = Signal::new(ranges(&vm.monitor)?);
        let updated = percents.clone();
        let monitor = vm.monitor.clone();
        keep.push(Box::new(vm.monitor.history.subscribe(move |_| {
            if let Ok(next) = ranges(&monitor) {
                updated.set(next);
            }
        })));
        let bars: Vec<Signal<RangeValue>> = percents.get().into_iter().map(Signal::new).collect();
        let followers = bars.clone();
        keep.push(Box::new(percents.subscribe(move |next| {
            for (bar, value) in followers.iter().zip(next) {
                bar.set(value);
            }
        })));
        ui.add(&page, Keep(keep))?;

        let content = scroller(ui, &page, &theme, "Dashboard overview")?;
        let usage = ui.container(&content, Tiles::new(|_| 2, 12.))?;
        for (index, title) in [(0, "CPU Usage"), (1, "GPU Usage")] {
            chart_card(ui, &usage, &theme, &vm, index, title, 192.)?;
        }
        let activity = ui.container(&content, Tiles::new(|_| 3, 12.))?;
        for (index, title) in [
            (2, "Memory Activity"),
            (3, "Disk Activity"),
            (4, "Network Activity"),
        ] {
            chart_card(ui, &activity, &theme, &vm, index, title, 144.)?;
        }

        let lower = ui.container(
            &content,
            Tiles::new(|width| if width >= 820. { 2 } else { 1 }, 12.),
        )?;
        let top = ui.container(&lower, card(&theme))?;
        ui.add(
            &top,
            Label::fixed(&theme, "Top Resource Consumers").strong(),
        )?;
        ui.add(&top, consumers)?;

        let summary = ui.container(&lower, card(&theme))?;
        ui.add(&summary, Label::fixed(&theme, "System Summary").strong())?;
        let mut list = DescriptionList::new(&theme, "System Summary");
        for (index, (term, _)) in vm.system_summary().into_iter().enumerate() {
            let value = vm.clone();
            list = list.live_row(term, move || {
                value
                    .system_summary()
                    .into_iter()
                    .nth(index)
                    .map_or_else(String::new, |(_, value)| value)
            });
        }
        ui.add(&summary, list)?;

        details(ui, &page, &theme, &vm, bars)?;
        Ok(())
    }
}

/// The utilization of CPU, GPU, memory, disk and network for progress bars.
fn ranges(monitor: &MonitorViewModel) -> Result<[RangeValue; 5], GafError> {
    let percents = monitor.metric_percents();
    let range = |index: usize| {
        RangeValue::new(
            0,
            100,
            percents[index].clamp(0., 100.).round() as i32,
            NonZeroU32::MIN,
        )
    };
    Ok([range(0)?, range(1)?, range(2)?, range(3)?, range(4)?])
}

fn chart_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DashboardViewModel>,
    index: usize,
    title: &'static str,
    chart_height: f32,
) -> Result<(), BindError> {
    let block = ui.container(parent, Block::fixed(title, chart_height + 68.))?;
    let panel = ui.container(
        &block,
        Panel::column(title, vec![Track::Px(24.), Track::Fill(1.)])
            .gap(8.)
            .padding_each([16., 12., 16., 8.])
            .card(theme),
    )?;
    let header = ui.container(
        &panel,
        Panel::row(title, vec![Track::Fill(3.), Track::Fill(2.)]).gap(8.),
    )?;
    ui.add(&header, Label::fixed(theme, title).strong())?;
    let monitor = vm.monitor.clone();
    ui.add(
        &header,
        Label::new(theme, move || {
            if index < 2 {
                format!("{:.0}%", monitor.metric_percents()[index])
            } else {
                monitor.metric_details()[index].clone()
            }
        })
        .size(12.)
        .secondary()
        .align_right(),
    )?;
    ui.add(
        &panel,
        history_chart(theme, &vm.monitor, index, title, "5m")?.with_height(chart_height),
    )?;
    // Beyond the last track, so it covers the whole card.
    ui.add(&panel, OpenMetric::new(theme.clone(), vm.clone(), index))?;
    Ok(())
}

/// An area chart of the recent percentages of the metric at `index`.
pub(super) fn history_chart(
    theme: &ThemeService,
    monitor: &Rc<MonitorViewModel>,
    index: usize,
    name: &str,
    start: &str,
) -> Result<CartesianChart, GafError> {
    let mut categories = vec![String::new(); SAMPLES];
    categories[0] = start.to_owned();
    categories[SAMPLES - 1] = "Now".to_owned();
    let color = metric_color(theme, index);
    let monitor = monitor.clone();
    let series = ChartSeries::new(SeriesKind::Area, name, move || {
        resample(&monitor.series(index))
    })
    .with_color(color)
    .with_fill(alpha(color, 0x1E))
    .with_style(|| SeriesStyle {
        thickness: 1.5,
        ..SeriesStyle::default()
    });
    Ok(CartesianChart::new(format!("{name} history"), categories)?
        .with_series(series)
        .with_value_range(Some(0.), Some(100.), Some(25.))
        .with_theme(theme.clone()))
}

/// Stretches the samples collected so far over the whole chart.
fn resample(values: &[f32]) -> Vec<f64> {
    let Some(last) = values.len().checked_sub(1) else {
        return Vec::new();
    };
    (0..SAMPLES)
        .map(|index| {
            let at = index as f32 * last as f32 / (SAMPLES - 1) as f32;
            let low = (at as usize).min(last);
            let high = (low + 1).min(last);
            let value = values[low] + (values[high] - values[low]) * (at - low as f32);
            f64::from(value.clamp(0., 100.))
        })
        .collect()
}

fn alpha(color: Color, alpha: u8) -> Color {
    let [red, green, blue, _] = color.channels();
    Color::rgba(red, green, blue, alpha)
}

/// Opens a metric's performance screen on double-click or `Enter`.
struct OpenMetric {
    theme: ThemeService,
    vm: Rc<DashboardViewModel>,
    index: usize,
    focused: bool,
    bounds: Rect,
}

impl OpenMetric {
    const NAMES: [&str; 5] = [
        "Open CPU performance",
        "Open GPU performance",
        "Open memory performance",
        "Open disk performance",
        "Open network performance",
    ];

    fn new(theme: ThemeService, vm: Rc<DashboardViewModel>, index: usize) -> Self {
        Self {
            theme,
            vm,
            index,
            focused: false,
            bounds: Rect::default(),
        }
    }
}

impl Control for OpenMetric {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        if self.focused && context.focus_visible() {
            context.draw_surface(
                self.bounds,
                CornerRadii::all(8.),
                Color::default(),
                FluentPalette::of(&self.theme).focus,
                2.,
            );
        }
        Ok(())
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase != EventPhase::Target {
            return Ok(false);
        }
        match event {
            InputEvent::SelectAt { clicks, .. } if *clicks >= 2 => {
                self.vm.open_performance(self.index);
                Ok(true)
            }
            InputEvent::Activate => {
                self.vm.open_performance(self.index);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Button, Self::NAMES[self.index]))
    }

    fn semantic_actions(&self) -> &[SemanticAction] {
        &[SemanticAction::Activate]
    }
}

fn details(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DashboardViewModel>,
    bars: Vec<Signal<RangeValue>>,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let panel = ui.container(
        parent,
        Panel::column("Details", vec![Track::Px(48.), Track::Fill(1.)])
            .padding(1.)
            .card(theme)
            .visible_when(move || !shown.details_closed.get()),
    )?;
    let header = ui.container(
        &panel,
        Panel::row("Details header", vec![Track::Fill(1.), Track::Px(32.)])
            .padding_each([16., 8., 8., 8.]),
    )?;
    ui.add(&header, Label::fixed(theme, "Details").strong())?;
    let close = vm.clone();
    ui.add(
        &header,
        Button::new(
            "Close",
            Action::new(move || {
                close.details_closed.set(true);
            }),
        )?
        .with_icon(bi("x-lg"))
        .with_content("")
        .with_appearance(ButtonAppearance::Subtle)
        .with_theme(theme.clone(), None),
    )?;
    let content = scroller(ui, &panel, theme, "Resource details")?;

    // Title, metric index and row terms, in the order shown.
    const SECTIONS: [(&str, usize, &[&str]); 5] = [
        (
            "CPU",
            0,
            &["Utilization", "Speed", "Processes", "Threads", "Handles"],
        ),
        (
            "Memory",
            2,
            &[
                "In Use",
                "Available",
                "Committed",
                "Cached",
                "Paged Pool",
                "Non-paged Pool",
            ],
        ),
        ("GPU", 1, &["Utilization", "Adapters", "Engines"]),
        (
            "Disk",
            3,
            &["Active Time", "Read Speed", "Write Speed", "Drives"],
        ),
        ("Network", 4, &["Send", "Receive", "Adapters"]),
    ];
    for (title, metric, terms) in SECTIONS {
        let monitor = vm.monitor.clone();
        let section = ui.container(
            &content,
            StackPanel::new()
                .with_padding(16., 0.)
                .with_spacing(6.)
                .with_alignment(StackAlignment::Stretch)
                .with_visible(move || monitor.snapshot().is_some()),
        )?;
        ui.add(&section, Label::fixed(theme, title).strong())?;
        ui.add(
            &section,
            ProgressBar::new(format!("{title} usage"), bars[metric].read_only())?
                .with_theme(theme.clone()),
        )?;
        let mut list = DescriptionList::new(theme, title);
        for (row, term) in terms.iter().enumerate() {
            let monitor = vm.monitor.clone();
            list = list.live_row(*term, move || detail(&monitor, metric, row));
        }
        ui.add(&section, list)?;
    }
    Ok(())
}

/// The value of one row of the details pane.
fn detail(monitor: &MonitorViewModel, metric: usize, row: usize) -> String {
    let Some(snapshot) = monitor.snapshot() else {
        return String::new();
    };
    let percent = || format!("{:.0}%", monitor.metric_percents()[metric]);
    match metric {
        0 => match row {
            0 => percent(),
            1 => fmt::megahertz(snapshot.cpu_info.current_speed_mhz),
            2 => snapshot.total_processes.to_string(),
            3 => snapshot.cpu_info.total_threads.to_string(),
            _ => snapshot
                .cpu_info
                .total_handles
                .map_or_else(|| "Unavailable".into(), |value| value.to_string()),
        },
        1 => match row {
            0 => percent(),
            1 => snapshot.gpu_adapters.len().to_string(),
            _ => snapshot
                .gpu_adapters
                .iter()
                .map(|adapter| adapter.engines.len())
                .sum::<usize>()
                .to_string(),
        },
        2 => memory_detail(&snapshot, row),
        3 => {
            let sum = |write: bool| {
                let total: u64 = snapshot
                    .disk_drives
                    .iter()
                    .map(|drive| {
                        if write {
                            drive.write_bytes_per_sec
                        } else {
                            drive.read_bytes_per_sec
                        }
                    })
                    .sum();
                format!("{}/s", fmt::bytes_compact(total))
            };
            match row {
                0 => percent(),
                1 => sum(false),
                2 => sum(true),
                _ => snapshot.disk_drives.len().to_string(),
            }
        }
        _ => {
            let sum = |send: bool| {
                let total: u64 = snapshot
                    .network_adapters
                    .iter()
                    .map(|adapter| {
                        if send {
                            adapter.send_bytes_per_sec
                        } else {
                            adapter.receive_bytes_per_sec
                        }
                    })
                    .sum();
                format!("{}/s", fmt::bytes_compact(total))
            };
            match row {
                0 => sum(true),
                1 => sum(false),
                _ => snapshot.network_adapters.len().to_string(),
            }
        }
    }
}

fn memory_detail(snapshot: &ProcessSnapshot, row: usize) -> String {
    let memory = &snapshot.memory_info;
    match row {
        0 => fmt::bytes_compact(memory.in_use_bytes),
        1 => fmt::bytes_compact(memory.available_bytes),
        2 => format!(
            "{} / {}",
            fmt::bytes_compact(memory.committed_bytes),
            fmt::bytes_compact(memory.commit_limit_bytes)
        ),
        3 => fmt::bytes_compact(memory.cached_bytes),
        4 => fmt::bytes_compact(memory.paged_pool_bytes),
        _ => fmt::bytes_compact(memory.non_paged_pool_bytes),
    }
}

/// Adds a scrolling column and returns the scope of its content.
pub(super) fn scroller(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    name: &str,
) -> Result<ViewScope, BindError> {
    let theme = theme.clone();
    let view = ScrollView::filling(name).with_overlay_scroll_bar(move || {
        let palette = FluentPalette::of(&theme);
        (palette.flyout, palette.control_strong_fill)
    });
    let scroll = ui.container(parent, view)?;
    ui.container(
        &scroll,
        StackPanel::new()
            .with_spacing(12.)
            .with_alignment(StackAlignment::Stretch),
    )
}

/// A card that is as tall as its content.
pub(super) fn card(theme: &ThemeService) -> StackPanel {
    let fill = theme.clone();
    let stroke = theme.clone();
    StackPanel::new()
        .with_padding(16., 12.)
        .with_spacing(8.)
        .with_alignment(StackAlignment::Stretch)
        .with_background(move || FluentPalette::of(&fill).card)
        .with_border(move || FluentPalette::of(&stroke).card_stroke)
        .with_corner_radius(8.)
}

/// Gives its child a set height, so that stacks and scroll views can measure
/// panels that otherwise take all the space offered. Controls are measured at
/// the scroll viewport's width, so lists that wrap also need their height
/// worked out here from the real width.
pub(super) struct Block {
    name: &'static str,
    height: Rc<dyn Fn(f32) -> f32>,
}

impl Block {
    pub(super) fn fixed(name: &'static str, height: f32) -> Self {
        Self::sized(name, move |_| height)
    }

    /// A block whose height depends on its width.
    pub(super) fn sized(name: &'static str, height: impl Fn(f32) -> f32 + 'static) -> Self {
        Self {
            name,
            height: Rc::new(height),
        }
    }
}

struct BlockLayout(Rc<dyn Fn(f32) -> f32>);

impl PanelLayout for BlockLayout {
    fn content_available(&self, available: Size) -> Size {
        Size::new(available.width(), (self.0)(available.width())).unwrap_or(available)
    }

    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Size::new(available.width(), (self.0)(available.width()))
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        Ok(children.iter().map(|child| (child.id(), bounds)).collect())
    }
}

impl Control for Block {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(BlockLayout(self.height.clone())))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Size::new(available.width(), (self.height)(available.width()))
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, self.name))
    }
}

/// Equal columns whose count depends on the width; each row is as tall as its
/// tallest child.
#[derive(Clone, Copy)]
pub(super) struct Tiles {
    columns: fn(f32) -> usize,
    gap: f32,
}

impl Tiles {
    pub(super) fn new(columns: fn(f32) -> usize, gap: f32) -> Self {
        Self { columns, gap }
    }

    fn cell(&self, width: f32) -> (usize, f32) {
        let columns = (self.columns)(width).max(1);
        let gaps = self.gap * (columns - 1) as f32;
        (columns, ((width - gaps) / columns as f32).max(0.))
    }

    fn row_heights(&self, children: &[PanelChild], columns: usize) -> Vec<f32> {
        children
            .chunks(columns)
            .map(|row| {
                row.iter()
                    .map(|child| child.desired_size().height())
                    .fold(0., f32::max)
            })
            .collect()
    }
}

impl PanelLayout for Tiles {
    fn content_available(&self, available: Size) -> Size {
        Size::new(self.cell(available.width()).1, available.height()).unwrap_or(available)
    }

    fn measure(&self, children: &[PanelChild], available: Size) -> Result<Size, GafError> {
        let heights = self.row_heights(children, self.cell(available.width()).0);
        let gaps = self.gap * heights.len().saturating_sub(1) as f32;
        Size::new(available.width(), heights.iter().sum::<f32>() + gaps)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let (columns, width) = self.cell(bounds.size().width());
        let heights = self.row_heights(children, columns);
        let mut result = BTreeMap::new();
        let top = bounds.origin().y();
        let bottom = top + bounds.size().height();
        let mut y = top;
        for (row, height) in children.chunks(columns).zip(heights) {
            // A parent may offer less than the measured height; stay inside it.
            let start = y.min(bottom);
            let height_shown = height.min(bottom - start);
            for (column, child) in row.iter().enumerate() {
                let x = bounds.origin().x() + column as f32 * (width + self.gap);
                result.insert(
                    child.id(),
                    Rect::new(Point::new(x, start)?, Size::new(width, height_shown)?)?,
                );
            }
            y += height + self.gap;
        }
        Ok(result)
    }
}

impl Control for Tiles {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(*self))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        PanelLayout::measure(self, &[], available)
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }
}

/// Column widths right of the process name, then their headers.
const CONSUMER_COLUMNS: [(&str, f32); 4] = [
    ("CPU", 56.),
    ("Memory", 80.),
    ("Disk", 84.),
    ("Network", 64.),
];

/// The header or one process of the top consumers list.
struct ConsumerRow {
    monitor: Rc<MonitorViewModel>,
    /// `None` draws the header.
    process: Option<ProcessRow>,
    network: bool,
}

impl ConsumerRow {
    fn cells(&self) -> Vec<String> {
        let columns = if self.network { 4 } else { 3 };
        match &self.process {
            None => CONSUMER_COLUMNS[..columns]
                .iter()
                .map(|(name, _)| (*name).to_owned())
                .collect(),
            Some(row) => {
                let mut cells = vec![
                    format!("{:.1}%", row.metrics.cpu_percent),
                    fmt::bytes_precise(row.metrics.memory_bytes),
                    fmt::bytes_rate(row.metrics.disk_read_bytes + row.metrics.disk_written_bytes),
                    "0 Mbps".into(),
                ];
                cells.truncate(columns);
                cells
            }
        }
    }
}

impl ItemContent for ConsumerRow {
    fn measure(&self, available_width: f32) -> Size {
        let height = if self.process.is_some() { 32. } else { 28. };
        Size::new(available_width, height).unwrap_or_default()
    }

    fn paint(
        &self,
        context: &mut RenderContext,
        bounds: Rect,
        palette: &FluentPalette,
        _: ItemVisualState,
    ) -> Result<(), GafError> {
        let header = self.process.is_none();
        // Header entries have no item chrome; line them up with the rows.
        let (mut left, mut right) = (
            bounds.origin().x(),
            bounds.origin().x() + bounds.size().width(),
        );
        if header {
            left += 16.;
            right -= 12.;
        }
        let middle = bounds.origin().y() + bounds.size().height() / 2.;
        let (size, color) = if header {
            (12., palette.text_secondary)
        } else {
            (13., palette.text)
        };
        let cells = self.cells();
        for (text, (_, width)) in cells.iter().zip(CONSUMER_COLUMNS).rev() {
            let shown = fit(text, size, TextStyle::BODY, width - 8.);
            let x = right - TextMeasure::width(&shown, size, TextStyle::BODY);
            draw(context, x, middle, &shown, size, TextStyle::BODY, color)?;
            right -= width;
        }
        let Some(row) = &self.process else {
            return draw(
                context,
                left,
                middle,
                "Process",
                size,
                TextStyle::BODY,
                color,
            );
        };
        let icon = row
            .info
            .icon_data_url
            .as_ref()
            .and_then(|url| self.monitor.icon(url));
        match icon {
            Some(icon) => context.draw_image(
                Rect::new(Point::new(left, middle - 8.)?, Size::new(16., 16.)?)?,
                icon,
            ),
            None => super::widgets::glyph(
                context,
                left + 8.,
                middle,
                "window",
                14.,
                palette.text_tertiary,
            )?,
        }
        let width = right - left - 24.;
        if width > 0. {
            let name = fit(&row.info.name, size, TextStyle::BODY, width);
            draw(
                context,
                left + 24.,
                middle,
                &name,
                size,
                TextStyle::BODY,
                color,
            )?;
        }
        Ok(())
    }
}

/// The five busiest processes, rebuilt when a new snapshot arrives. Keep the
/// returned subscription alive with the list.
pub(super) fn consumer_list(
    theme: &ThemeService,
    monitor: &Rc<MonitorViewModel>,
    top: impl Fn() -> Vec<ProcessRow> + 'static,
    network: bool,
) -> Result<(ListViewBase, Box<dyn std::any::Any>), GafError> {
    let source = monitor.clone();
    let build = move || -> Rc<[ListViewEntry]> {
        let content = |process: Option<ProcessRow>| ConsumerRow {
            monitor: source.clone(),
            process,
            network,
        };
        let header = ListViewEntry::header(StableId::new(1), "Columns", content(None));
        std::iter::once(header)
            .chain(top().into_iter().enumerate().map(|(index, row)| {
                let name = format!("{} {:.1}%", row.info.name, row.metrics.cpu_percent);
                ListViewEntry::new(StableId::new(index as u64 + 2), name, content(Some(row)))
            }))
            .collect()
    };
    let entries = Rc::new(RefCell::new(build()));
    let updated = entries.clone();
    let subscription = monitor.snapshot.subscribe(move |_| {
        let next = build();
        updated.replace(next);
    });
    let list =
        ListViewBase::from_source("Top resource consumers", move || entries.borrow().clone())?
            .with_selection_mode(|| ListViewSelectionMode::None)
            .with_theme(theme.clone());
    Ok((list, Box::new(subscription)))
}
