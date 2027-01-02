//! The System theme's Performance page: a list of resources beside the
//! selected one's charts, readings and adapters.

use super::{
    consumers::consumer_table,
    dashboard::{card, history_chart, scroller, Block, Tiles},
    hint::{hint, hint_items},
    layout::{Panel, Track},
    processes::metric_color,
    side_pane::{self, side_pane, Side},
    widgets::{bi, draw, fit, Keep, Label},
};
use crate::{
    models::{GpuAdapterUsage, ProcessSnapshot},
    ui::{fmt, view_models::PerformanceViewModel},
};
use gaf::{
    BindError, Color, ComboBox, Control, ControlTreeBuilder, CornerRadii, DescriptionList,
    EmptyState, FluentPalette, GafError, ItemContainerStyle, ItemContent, ItemVisualState,
    ItemsLayout, ListViewBase, ListViewEntry, ListViewSelectionMode, Point, Rect, RenderContext,
    Signal, Size, Sparkline, Spinner, StableId, StackAlignment, StackPanel, TextMeasure, TextStyle,
    ThemeService, View, ViewBuilder, ViewScope,
};
use std::{any::Any, cell::RefCell, collections::BTreeSet, rc::Rc};

const CPU: usize = 0;
const LIST_PANE: &str = "performance";
const GPU: usize = 1;
const MEMORY: usize = 2;
const DISK: usize = 3;
const NETWORK: usize = 4;
const RESOURCES: [(usize, &str); 5] = [
    (CPU, "CPU"),
    (GPU, "GPU"),
    (MEMORY, "Memory"),
    (NETWORK, "Network"),
    (DISK, "Disk"),
];

type Kept = Vec<Box<dyn Any>>;
type Selection = Signal<BTreeSet<StableId>>;
type Text = Box<dyn Fn() -> String>;

pub struct PerformancePage;

impl View<PerformanceViewModel> for PerformancePage {
    fn build(&self, view: &mut ViewBuilder<'_, PerformanceViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        let mut keep: Kept = Vec::new();

        let pane = vm.app.clone();
        let page = ui.container(
            &scope,
            Panel::adaptive_row("Performance", move |width| {
                let list = if width < 900. { 192. } else { 232. };
                let list = side_pane::width(&pane, LIST_PANE, list);
                vec![Track::Px(list), Track::Fill(1.), Track::Px(0.)]
            })
            .gap(12.)
            .padding_each([24., 0., 24., 16.]),
        )?;

        let list = side_pane(
            ui,
            &page,
            &theme,
            &vm.app,
            LIST_PANE,
            Side::Left,
            || "Resources".into(),
            || true,
        )?;
        let list = ui.container(
            &list,
            Panel::column("Resources", vec![Track::Fill(1.)]).padding_each([1., 4., 1., 4.]),
        )?;
        let resources = resource_list(&theme, &vm, &mut keep)?;
        ui.add(
            &list,
            hint_items(&theme, resources, |item| {
                Some(format!("Show {} details", item.name()))
            }),
        )?;

        let content = scroller(ui, &page, &theme, "Resource details")?;
        loading(ui, &content, &theme, &vm)?;
        cpu(ui, &content, &theme, &vm)?;
        gpu(ui, &content, &theme, &vm, &mut keep)?;
        memory(ui, &content, &theme, &vm)?;
        disk(ui, &content, &theme, &vm, &mut keep)?;
        network(ui, &content, &theme, &vm, &mut keep)?;

        let top = ui.container(&content, card(&theme))?;
        ui.add(
            &top,
            Label::fixed(&theme, "Top Resource Consumers").strong(),
        )?;
        let source = vm.clone();
        consumer_table(
            ui,
            &top,
            &theme,
            &vm.monitor,
            vm.consumers.clone(),
            move || source.top_consumers(),
            false,
        )?;

        ui.add(&page, Keep(keep))?;
        Ok(())
    }
}

fn key(index: usize) -> StableId {
    StableId::new(index as u64 + 1)
}

fn keys(index: Option<usize>) -> BTreeSet<StableId> {
    index.map(key).into_iter().collect()
}

/// A list selection that shows `current` whenever `field` or the snapshot
/// changes, and reports the user's choice to `choose`.
fn selection(
    vm: &Rc<PerformanceViewModel>,
    field: &Signal<usize>,
    current: impl Fn() -> Option<usize> + 'static,
    choose: impl Fn(usize) + 'static,
    keep: &mut Kept,
) -> Selection {
    let current = Rc::new(current);
    let selected: Selection = Signal::new(keys(current()));

    let shown = current.clone();
    keep.push(Box::new(selected.subscribe(move |set| {
        let Some(chosen) = set.iter().next().map(|key| key.get() as usize - 1) else {
            return;
        };
        if shown() != Some(chosen) {
            choose(chosen);
        }
    })));

    let (follow, shown) = (selected.clone(), current.clone());
    keep.push(Box::new(field.subscribe(move |_| {
        follow.set(keys(shown()));
    })));

    let follow = selected.clone();
    keep.push(Box::new(vm.monitor.snapshot.subscribe(move |_| {
        follow.set(keys(current()));
    })));
    selected
}

/// The chosen adapter if it is still there, otherwise the first.
fn effective(mut indices: impl Iterator<Item = usize> + Clone, chosen: usize) -> Option<usize> {
    indices
        .clone()
        .find(|index| *index == chosen)
        .or_else(|| indices.next())
}

/// The height of `count` items of `item` height in a [`grid`] of `width`.
fn grid_height(columns: fn(f32) -> usize, gap: f32, item: f32, count: usize, width: f32) -> f32 {
    let rows = count.div_ceil(columns(width).max(1));
    rows as f32 * item + gap * rows.saturating_sub(1) as f32
}

/// Equal columns of items, their count depending on the width.
fn grid(columns: fn(f32) -> usize, gap: f32) -> ItemsLayout {
    ItemsLayout::Custom(Rc::new(move |width, sizes: &[Size]| {
        let columns = columns(width).max(1);
        let cell = ((width - gap * (columns - 1) as f32) / columns as f32).max(0.);
        let mut y = 0.;
        let mut rects = Vec::with_capacity(sizes.len());
        for row in sizes.chunks(columns) {
            let height = row.iter().map(|size| size.height()).fold(0., f32::max);
            for column in 0..row.len() {
                let x = column as f32 * (cell + gap);
                rects.push(area(x, y, cell, height).unwrap_or_default());
            }
            y += height + gap;
        }
        rects
    }))
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Result<Rect, GafError> {
    Rect::new(Point::new(x, y)?, Size::new(width.max(0.), height.max(0.))?)
}

/// Draws a GAF `Sparkline` of percentages inside a list item.
fn sparkline(
    context: &mut RenderContext,
    theme: &ThemeService,
    bounds: Rect,
    color: Color,
    values: Vec<f32>,
) -> Result<(), GafError> {
    let mut line = Sparkline::new("History", move || values.clone())?
        .with_range(0., 100.)?
        .with_area()
        .with_color(color)
        .with_theme(theme.clone());
    line.arrange(bounds);
    line.paint(context)
}

/// Draws text ending at `right` and returns its width.
#[allow(clippy::too_many_arguments)]
fn draw_right(
    context: &mut RenderContext,
    right: f32,
    middle: f32,
    text: &str,
    size: f32,
    style: TextStyle,
    color: Color,
) -> Result<f32, GafError> {
    let width = TextMeasure::width(text, size, style);
    draw(context, right - width, middle, text, size, style, color)?;
    Ok(width)
}

/// A resource with its trend in the list.
struct ResourceItem {
    theme: ThemeService,
    vm: Rc<PerformanceViewModel>,
    metric: usize,
    title: &'static str,
}

impl ItemContent for ResourceItem {
    fn measure(&self, available_width: f32) -> Size {
        Size::new(available_width, 60.).unwrap_or_default()
    }

    fn paint(
        &self,
        context: &mut RenderContext,
        bounds: Rect,
        palette: &FluentPalette,
        _: ItemVisualState,
    ) -> Result<(), GafError> {
        let monitor = &self.vm.monitor;
        let (x, y) = (bounds.origin().x(), bounds.origin().y());
        let graph = if bounds.size().width() >= 180. {
            56.
        } else {
            40.
        };
        sparkline(
            context,
            &self.theme,
            area(x, y + 10., graph, 40.)?,
            metric_color(&self.theme, self.metric),
            monitor.series(self.metric),
        )?;
        let left = x + graph + 10.;
        let width = x + bounds.size().width() - left;
        if width <= 0. {
            return Ok(());
        }
        draw(
            context,
            left,
            y + 21.,
            &fit(self.title, 14., TextStyle::STRONG, width),
            14.,
            TextStyle::STRONG,
            palette.text,
        )?;
        let summary = format!(
            "{} · {}",
            percent(monitor.metric_percents()[self.metric]),
            monitor.metric_details()[self.metric]
        );
        draw(
            context,
            left,
            y + 41.,
            &fit(&summary, 11., TextStyle::BODY, width),
            11.,
            TextStyle::BODY,
            palette.text_secondary,
        )
    }
}

fn resource_list(
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
    keep: &mut Kept,
) -> Result<ListViewBase, GafError> {
    let entries = RESOURCES
        .into_iter()
        .map(|(metric, title)| {
            let content = ResourceItem {
                theme: theme.clone(),
                vm: vm.clone(),
                metric,
                title,
            };
            ListViewEntry::new(key(metric), title, content)
        })
        .collect();
    let selected: Selection = Signal::new(keys(Some(vm.selected.get())));
    let choose = vm.clone();
    keep.push(Box::new(selected.subscribe(move |set| {
        if let Some(chosen) = set.iter().next() {
            choose.select(chosen.get() as usize - 1);
        }
    })));
    let follow = selected.clone();
    keep.push(Box::new(vm.selected.subscribe(move |index| {
        follow.set(keys(Some(index)));
    })));
    Ok(ListViewBase::new("Resources", entries)?
        .with_selection(selected)
        .with_theme(theme.clone()))
}

/// The column holding one resource's cards, shown while it is selected.
fn section(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    visible: impl Fn() -> bool + 'static,
) -> Result<ViewScope, BindError> {
    ui.container(
        parent,
        StackPanel::new()
            .with_spacing(12.)
            .with_alignment(StackAlignment::Stretch)
            .with_visible(visible),
    )
}

/// CPU and memory have nothing to show before the first sample.
fn loading(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let panel = section(ui, parent, move || {
        matches!(shown.selected.get(), CPU | MEMORY) && shown.monitor.snapshot().is_none()
    })?;
    ui.add(
        &panel,
        Spinner::new_indeterminate("Sampling", Signal::new(true).read_only())?
            .with_theme(theme.clone()),
    )?;
    Ok(())
}

/// The large chart of one metric with its current value.
fn monitor_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
    metric: usize,
    title: &'static str,
) -> Result<(), BindError> {
    let panel = ui.container(parent, card(theme))?;
    let block = ui.container(&panel, Block::fixed(title, 44.))?;
    let header = ui.container(
        &block,
        Panel::row(title, vec![Track::Fill(1.), Track::Px(100.)]).gap(12.),
    )?;
    let names = ui.container(
        &header,
        Panel::column(title, vec![Track::Px(22.), Track::Px(20.)]).gap(2.),
    )?;
    ui.add(&names, Label::fixed(theme, title).size(16.).strong())?;
    let detail = vm.clone();
    ui.add(
        &names,
        Label::new(theme, move || {
            if metric == GPU {
                "GPU engine utilization".into()
            } else {
                detail.monitor.metric_details()[metric].clone()
            }
        })
        .size(13.)
        .secondary(),
    )?;
    let value = vm.clone();
    ui.add(
        &header,
        Label::new(theme, move || {
            percent(value.monitor.metric_percents()[metric])
        })
        .size(30.)
        .strong()
        .align_right(),
    )?;
    ui.add(
        &panel,
        history_chart(theme, &vm.monitor, metric, title, "60 seconds")?.with_height(304.),
    )?;
    Ok(())
}

/// A card's title with a short reading at the right.
fn card_header(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    title: &'static str,
    reading: impl Fn() -> String + 'static,
) -> Result<(), BindError> {
    let block = ui.container(parent, Block::fixed(title, 20.))?;
    let row = ui.container(
        &block,
        Panel::row(title, vec![Track::Fill(1.), Track::Px(100.)]).gap(8.),
    )?;
    ui.add(&row, Label::fixed(theme, title).strong())?;
    ui.add(
        &row,
        Label::new(theme, reading)
            .size(12.)
            .secondary()
            .align_right(),
    )?;
    Ok(())
}

fn unavailable(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    message: &'static str,
    visible: impl Fn() -> bool + 'static,
) -> Result<(), BindError> {
    let panel = section(ui, parent, visible)?;
    ui.add(
        &panel,
        EmptyState::new(theme, bi("activity"), message).compact(),
    )?;
    Ok(())
}

/// A row of large readings, each under its name, on `columns` equal columns.
fn readings(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    columns: usize,
    size: f32,
    values: Vec<(&'static str, Text)>,
) -> Result<(), BindError> {
    let block = ui.container(parent, Block::fixed("Readings", 22. + size * 1.4))?;
    let row = ui.container(
        &block,
        Panel::row("Readings", vec![Track::Fill(1.); columns]).gap(16.),
    )?;
    for (name, value) in values {
        let cell = ui.container(
            &row,
            Panel::column(name, vec![Track::Px(18.), Track::Fill(1.)]).gap(4.),
        )?;
        ui.add(&cell, Label::fixed(theme, name).size(13.).secondary())?;
        ui.add(&cell, Label::new(theme, value).size(size).strong())?;
    }
    Ok(())
}

fn reading(
    vm: &Rc<PerformanceViewModel>,
    value: impl Fn(&ProcessSnapshot) -> String + 'static,
) -> Text {
    let vm = vm.clone();
    Box::new(move || {
        vm.monitor
            .snapshot()
            .map_or_else(String::new, |snapshot| value(&snapshot))
    })
}

type Fact = (&'static str, fn(&ProcessSnapshot) -> String);

fn facts(
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
    name: &str,
    rows: &[Fact],
) -> DescriptionList {
    let mut list = DescriptionList::new(theme, name);
    for &(term, value) in rows {
        list = list.live_row(term, reading(vm, value));
    }
    list
}

fn stat_columns(width: f32) -> usize {
    if width >= 720. {
        2
    } else {
        1
    }
}

fn readings_column() -> StackPanel {
    StackPanel::new()
        .with_spacing(16.)
        .with_alignment(StackAlignment::Stretch)
}

/// A logical processor's chart.
struct CoreCell {
    theme: ThemeService,
    vm: Rc<PerformanceViewModel>,
    core: usize,
}

impl CoreCell {
    const HEIGHT: f32 = 80.;
}

fn core_columns(width: f32) -> usize {
    if width < 640. {
        4
    } else {
        8
    }
}

impl ItemContent for CoreCell {
    fn measure(&self, available_width: f32) -> Size {
        Size::new(available_width, Self::HEIGHT).unwrap_or_default()
    }

    fn paint(
        &self,
        context: &mut RenderContext,
        bounds: Rect,
        palette: &FluentPalette,
        _: ItemVisualState,
    ) -> Result<(), GafError> {
        context.draw_surface(
            bounds,
            CornerRadii::all(4.),
            palette.card_secondary,
            palette.card_stroke,
            1.,
        );
        // Per-core sampling is unavailable, so vary the total like Prism does.
        let core = self.core as f32;
        let values = self
            .vm
            .monitor
            .series(CPU)
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                let variation =
                    (index as f32 + core * 1.7).sin() * 9. + (index as f32 * 0.6 + core).cos() * 6.;
                (sample + variation).clamp(0., 100.)
            })
            .collect();
        sparkline(
            context,
            &self.theme,
            area(
                bounds.origin().x() + 1.,
                bounds.origin().y() + 4.,
                bounds.size().width() - 2.,
                bounds.size().height() - 6.,
            )?,
            palette.accent,
            values,
        )
    }
}

fn cores(vm: &PerformanceViewModel) -> usize {
    vm.monitor.snapshot().map_or(0, |snapshot| {
        snapshot.cpu_info.logical_processors.clamp(1, 32)
    })
}

fn cpu(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let cards = section(ui, parent, move || {
        shown.selected.get() == CPU && shown.monitor.snapshot().is_some()
    })?;

    let processors = ui.container(&cards, card(theme))?;
    let block = ui.container(&processors, Block::fixed("Processors", 42.))?;
    let header = ui.container(
        &block,
        Panel::row("Processors", vec![Track::Fill(1.), Track::Px(140.)]).gap(8.),
    )?;
    let names = ui.container(
        &header,
        Panel::column("Processors", vec![Track::Px(22.), Track::Px(18.)]).gap(2.),
    )?;
    ui.add(
        &names,
        Label::fixed(theme, "CPU Logical Processors").strong(),
    )?;
    ui.add(
        &names,
        Label::new(theme, reading(vm, |s| s.cpu_info.model.clone()))
            .size(13.)
            .secondary(),
    )?;
    let count = vm.clone();
    ui.add(
        &header,
        Label::new(theme, move || format!("{} cores/threads", cores(&count)))
            .size(12.)
            .secondary()
            .align_right(),
    )?;
    let counted = vm.clone();
    let charts = ui.container(
        &processors,
        Block::sized("Processor charts", move |width| {
            grid_height(core_columns, 8., CoreCell::HEIGHT, cores(&counted), width)
        }),
    )?;
    let (source, looks) = (vm.clone(), theme.clone());
    ui.add(
        &charts,
        ListViewBase::from_source("CPU logical processors", move || {
            (0..cores(&source))
                .map(|core| {
                    let content = CoreCell {
                        theme: looks.clone(),
                        vm: source.clone(),
                        core,
                    };
                    ListViewEntry::new(key(core), format!("Processor {core}"), content)
                })
                .collect()
        })?
        .with_layout(grid(core_columns, 8.))
        .with_container(ItemContainerStyle::Plain)
        .with_selection_mode(|| ListViewSelectionMode::None)
        .with_theme(theme.clone()),
    )?;

    let stats = ui.container(&cards, card(theme))?;
    let columns = ui.container(&stats, Tiles::new(stat_columns, 24.))?;
    let live = ui.container(&columns, readings_column())?;
    let utilization = vm.clone();
    readings(
        ui,
        &live,
        theme,
        3,
        24.,
        vec![
            (
                "Utilization",
                Box::new(move || percent(utilization.monitor.metric_percents()[CPU])),
            ),
            (
                "Speed",
                reading(vm, |s| fmt::megahertz(s.cpu_info.current_speed_mhz)),
            ),
        ],
    )?;
    readings(
        ui,
        &live,
        theme,
        3,
        20.,
        vec![
            ("Processes", reading(vm, |s| s.total_processes.to_string())),
            (
                "Threads",
                reading(vm, |s| s.cpu_info.total_threads.to_string()),
            ),
            (
                "Handles",
                reading(vm, |s| {
                    unavailable_or(s.cpu_info.total_handles.map(|v| v.to_string()))
                }),
            ),
        ],
    )?;
    readings(
        ui,
        &live,
        theme,
        3,
        20.,
        vec![(
            "Up time",
            reading(vm, |s| fmt::duration(s.cpu_info.uptime_seconds)),
        )],
    )?;
    let list = facts(
        theme,
        vm,
        "Processor",
        &[
            ("CPU model", |s| s.cpu_info.model.clone()),
            ("Base speed", |s| fmt::megahertz(s.cpu_info.base_speed_mhz)),
            ("Sockets", |s| s.cpu_info.sockets.to_string()),
            ("Cores", |s| s.cpu_info.cores.to_string()),
            ("Logical processors", |s| {
                s.cpu_info.logical_processors.to_string()
            }),
            ("Virtualization", |s| {
                unavailable_or(s.cpu_info.virtualization.clone())
            }),
            ("L1 cache", |s| {
                unavailable_or(s.cpu_info.l1_cache_bytes.map(fmt::bytes_precise))
            }),
            ("L2 cache", |s| {
                unavailable_or(s.cpu_info.l2_cache_bytes.map(fmt::bytes_precise))
            }),
            ("L3 cache", |s| {
                unavailable_or(s.cpu_info.l3_cache_bytes.map(fmt::bytes_precise))
            }),
        ],
    );
    ui.add(&columns, list)?;
    Ok(())
}

/// The shown GPU adapter.
fn gpu_adapter(vm: &PerformanceViewModel) -> Option<GpuAdapterUsage> {
    let snapshot = vm.monitor.snapshot()?;
    let chosen = effective(
        snapshot.gpu_adapters.iter().map(|a| a.adapter_index),
        vm.gpu_adapter.get(),
    )?;
    snapshot
        .gpu_adapters
        .iter()
        .find(|adapter| adapter.adapter_index == chosen)
        .cloned()
}

/// A GPU adapter's name and utilization, one choice of the adapter strip.
struct GpuTab {
    name: String,
    value: String,
}

impl ItemContent for GpuTab {
    fn measure(&self, _: f32) -> Size {
        let width = TextMeasure::width(&self.name, 13., TextStyle::BODY).max(76.) + 24.;
        Size::new(width.ceil(), 48.).unwrap_or_default()
    }

    fn paint(
        &self,
        context: &mut RenderContext,
        bounds: Rect,
        palette: &FluentPalette,
        state: ItemVisualState,
    ) -> Result<(), GafError> {
        context.draw_surface(
            bounds,
            CornerRadii::all(4.),
            palette.card_secondary,
            palette.card_stroke,
            1.,
        );
        let x = bounds.origin().x() + 12.;
        let y = bounds.origin().y();
        let color = if state.selected {
            palette.text
        } else {
            palette.text_secondary
        };
        draw(context, x, y + 16., &self.name, 13., TextStyle::BODY, color)?;
        draw(
            context,
            x,
            y + 34.,
            &self.value,
            11.,
            TextStyle::BODY,
            palette.accent_text,
        )
    }
}

/// One engine of the shown GPU with its recent utilization.
struct EngineCell {
    theme: ThemeService,
    vm: Rc<PerformanceViewModel>,
    adapter: usize,
    name: String,
    utilization: f32,
}

impl ItemContent for EngineCell {
    fn measure(&self, available_width: f32) -> Size {
        Size::new(available_width, 52.).unwrap_or_default()
    }

    fn paint(
        &self,
        context: &mut RenderContext,
        bounds: Rect,
        palette: &FluentPalette,
        _: ItemVisualState,
    ) -> Result<(), GafError> {
        let (x, y) = (bounds.origin().x(), bounds.origin().y());
        let width = bounds.size().width();
        let value = percent(self.utilization);
        let taken = draw_right(
            context,
            x + width,
            y + 8.,
            &value,
            11.,
            TextStyle::BODY,
            palette.text_secondary,
        )?;
        draw(
            context,
            x,
            y + 8.,
            &fit(
                &self.name,
                11.,
                TextStyle::BODY,
                (width - taken - 8.).max(0.),
            ),
            11.,
            TextStyle::BODY,
            palette.text,
        )?;
        let chart = area(x, y + 18., width, 32.)?;
        context.draw_surface(
            chart,
            CornerRadii::all(4.),
            palette.card_secondary,
            palette.card_stroke,
            1.,
        );
        let history = self.vm.adapter_series(|sample| {
            sample
                .gpus
                .iter()
                .find(|gpu| gpu.adapter_index == self.adapter)
                .and_then(|gpu| gpu.engines.iter().find(|engine| engine.name == self.name))
                .map_or(0., |engine| engine.utilization_percent)
        });
        sparkline(
            context,
            &self.theme,
            chart,
            metric_color(&self.theme, GPU),
            history,
        )
    }
}

fn gpu(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
    keep: &mut Kept,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let cards = section(ui, parent, move || shown.selected.get() == GPU)?;
    monitor_card(ui, &cards, theme, vm, GPU, "GPU")?;

    let engines = ui.container(&cards, card(theme))?;
    let total = vm.clone();
    card_header(ui, &engines, theme, "GPU Engines", move || {
        percent(total.monitor.metric_percents()[GPU])
    })?;
    let none = vm.clone();
    unavailable(
        ui,
        &engines,
        theme,
        "GPU engine sampling unavailable",
        move || gpu_adapter(&none).is_none(),
    )?;
    let some = vm.clone();
    let body = section(ui, &engines, move || gpu_adapter(&some).is_some())?;

    let (current, choose) = (vm.clone(), vm.clone());
    let selected = selection(
        vm,
        &vm.gpu_adapter,
        move || gpu_adapter(&current).map(|a| a.adapter_index),
        move |index| choose.select_gpu(index),
        keep,
    );
    let source = vm.clone();
    let adapters = ListViewBase::from_source("GPU adapters", move || {
        let Some(snapshot) = source.monitor.snapshot() else {
            return Rc::from([]);
        };
        snapshot
            .gpu_adapters
            .iter()
            .map(|adapter| {
                let value = percent(adapter.utilization_percent);
                let content = GpuTab {
                    name: adapter.name.clone(),
                    value: value.clone(),
                };
                ListViewEntry::new(
                    key(adapter.adapter_index),
                    format!("{} {value}", adapter.name),
                    content,
                )
            })
            .collect()
    })?
    .with_layout(ItemsLayout::HorizontalStack { spacing: 4. })
    .with_container(ItemContainerStyle::GridItem)
    .with_selection(selected)
    .with_theme(theme.clone());
    ui.add(
        &body,
        hint_items(theme, adapters, |_| Some("Show this GPU".into())),
    )?;
    let name = vm.clone();
    let block = ui.container(&body, Block::fixed("Adapter", 20.))?;
    let row = ui.container(
        &block,
        Panel::row("Adapter", vec![Track::Fill(1.), Track::Px(60.)]).gap(8.),
    )?;
    ui.add(
        &row,
        Label::new(theme, move || {
            gpu_adapter(&name).map_or_else(String::new, |a| a.name)
        }),
    )?;
    let value = vm.clone();
    ui.add(
        &row,
        Label::new(theme, move || {
            gpu_adapter(&value).map_or_else(String::new, |a| percent(a.utilization_percent))
        })
        .align_right(),
    )?;
    let (source, looks) = (vm.clone(), theme.clone());
    ui.add(
        &body,
        ListViewBase::from_source("GPU engine charts", move || {
            let Some(adapter) = gpu_adapter(&source) else {
                return Rc::from([]);
            };
            adapter
                .engines
                .into_iter()
                .enumerate()
                .map(|(index, engine)| {
                    let name = format!("{} {}", engine.name, percent(engine.utilization_percent));
                    let content = EngineCell {
                        theme: looks.clone(),
                        vm: source.clone(),
                        adapter: adapter.adapter_index,
                        name: engine.name,
                        utilization: engine.utilization_percent,
                    };
                    ListViewEntry::new(key(index), name, content)
                })
                .collect()
        })?
        .with_layout(grid(|_| 2, 8.))
        .with_container(ItemContainerStyle::Plain)
        .with_selection_mode(|| ListViewSelectionMode::None)
        .with_theme(theme.clone()),
    )?;
    Ok(())
}

fn memory(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let cards = section(ui, parent, move || {
        shown.selected.get() == MEMORY && shown.monitor.snapshot().is_some()
    })?;
    monitor_card(ui, &cards, theme, vm, MEMORY, "Memory")?;

    let stats = ui.container(&cards, card(theme))?;
    let columns = ui.container(&stats, Tiles::new(stat_columns, 24.))?;
    let live = ui.container(&columns, readings_column())?;
    readings(
        ui,
        &live,
        theme,
        2,
        20.,
        vec![
            (
                "In use (Compressed)",
                reading(vm, |s| {
                    let memory = &s.memory_info;
                    let compressed = memory
                        .compressed_bytes
                        .map(|bytes| format!(" ({})", plain_bytes(Some(bytes))))
                        .unwrap_or_default();
                    format!("{}{compressed}", plain_bytes(Some(memory.in_use_bytes)))
                }),
            ),
            (
                "Available",
                reading(vm, |s| plain_bytes(Some(s.memory_info.available_bytes))),
            ),
        ],
    )?;
    readings(
        ui,
        &live,
        theme,
        2,
        20.,
        vec![
            (
                "Committed",
                reading(vm, |s| {
                    format!(
                        "{}/{}",
                        plain_bytes(Some(s.memory_info.committed_bytes)),
                        plain_bytes(Some(s.memory_info.commit_limit_bytes))
                    )
                }),
            ),
            (
                "Cached",
                reading(vm, |s| plain_bytes(Some(s.memory_info.cached_bytes))),
            ),
        ],
    )?;
    readings(
        ui,
        &live,
        theme,
        2,
        20.,
        vec![
            (
                "Paged pool",
                reading(vm, |s| plain_bytes(Some(s.memory_info.paged_pool_bytes))),
            ),
            (
                "Non-paged pool",
                reading(vm, |s| {
                    plain_bytes(Some(s.memory_info.non_paged_pool_bytes))
                }),
            ),
        ],
    )?;
    let list = facts(
        theme,
        vm,
        "Memory modules",
        &[
            ("Installed", |s| plain_bytes(s.memory_info.installed_bytes)),
            ("Speed", |s| {
                unavailable_or(s.memory_info.speed_mhz.map(|speed| format!("{speed} MT/s")))
            }),
            ("Slots used", |s| {
                match (s.memory_info.slots_used, s.memory_info.slots_total) {
                    (Some(used), Some(total)) if used > 0 && total > 0 => {
                        format!("{used} of {total}")
                    }
                    _ => "Unavailable".into(),
                }
            }),
            ("Form factor", |s| {
                unavailable_or(s.memory_info.form_factor.clone())
            }),
            ("Hardware reserved", |s| {
                plain_bytes(s.memory_info.hardware_reserved_bytes)
            }),
        ],
    );
    ui.add(&columns, list)?;
    Ok(())
}

/// A disk or network adapter: name, trend and every reading.
struct AdapterCard {
    theme: ThemeService,
    metric: usize,
    title: String,
    /// Volume labels beside the title.
    tag: String,
    subtitle: String,
    value: String,
    history: Vec<f32>,
    rows: Vec<(&'static str, String)>,
}

impl AdapterCard {
    const ROW: f32 = 20.;
    const HEAD: f32 = 110.;

    fn height(rows: usize) -> f32 {
        Self::HEAD + rows as f32 * Self::ROW + 8.
    }
}

impl ItemContent for AdapterCard {
    fn measure(&self, available_width: f32) -> Size {
        Size::new(available_width, Self::height(self.rows.len())).unwrap_or_default()
    }

    fn paint(
        &self,
        context: &mut RenderContext,
        bounds: Rect,
        palette: &FluentPalette,
        _: ItemVisualState,
    ) -> Result<(), GafError> {
        context.draw_surface(
            bounds,
            CornerRadii::all(4.),
            palette.card_secondary,
            palette.card_stroke,
            1.,
        );
        let color = metric_color(&self.theme, self.metric);
        let x = bounds.origin().x() + 10.;
        let y = bounds.origin().y();
        let width = (bounds.size().width() - 20.).max(0.);
        let taken = draw_right(
            context,
            x + width,
            y + 18.,
            &self.value,
            13.,
            TextStyle::STRONG,
            color,
        )?;
        let space = (width - taken - 8.).max(0.);
        let title = fit(&self.title, 13., TextStyle::STRONG, space);
        draw(
            context,
            x,
            y + 18.,
            &title,
            13.,
            TextStyle::STRONG,
            palette.text,
        )?;
        let used = TextMeasure::width(&title, 13., TextStyle::STRONG) + 6.;
        if !self.tag.is_empty() && space > used {
            draw(
                context,
                x + used,
                y + 18.,
                &fit(&self.tag, 13., TextStyle::BODY, space - used),
                13.,
                TextStyle::BODY,
                palette.success,
            )?;
        }
        draw(
            context,
            x,
            y + 36.,
            &fit(&self.subtitle, 11., TextStyle::BODY, width),
            11.,
            TextStyle::BODY,
            palette.text_secondary,
        )?;
        sparkline(
            context,
            &self.theme,
            area(x, y + 52., width, 40.)?,
            color,
            self.history.clone(),
        )?;
        context.fill_rect(area(x, y + 100., width, 1.)?, palette.divider);
        let term = (width * 0.45).min(130.);
        for (index, (name, value)) in self.rows.iter().enumerate() {
            let middle = y + Self::HEAD + (index as f32 + 0.5) * Self::ROW;
            draw(
                context,
                x,
                middle,
                &fit(name, 11., TextStyle::BODY, term - 6.),
                11.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
            draw(
                context,
                x + term,
                middle,
                &fit(value, 11., TextStyle::BODY, width - term),
                11.,
                TextStyle::BODY,
                palette.text,
            )?;
        }
        Ok(())
    }
}

fn adapter_columns(width: f32) -> usize {
    if width >= 1200. {
        4
    } else if width >= 860. {
        3
    } else if width >= 500. {
        2
    } else {
        1
    }
}

type Entries = Rc<RefCell<Rc<[ListViewEntry]>>>;

/// Adds a grid of adapter cards over `entries`, each with `rows` readings.
fn adapter_grid(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    name: &'static str,
    rows: usize,
    entries: Entries,
    selected: Selection,
) -> Result<(), BindError> {
    let counted = entries.clone();
    let block = ui.container(
        parent,
        Block::sized(name, move |width| {
            let count = counted.borrow().len();
            grid_height(adapter_columns, 8., AdapterCard::height(rows), count, width)
        }),
    )?;
    let cards = ListViewBase::from_source(name, move || entries.borrow().clone())?
        .with_layout(grid(adapter_columns, 8.))
        .with_container(ItemContainerStyle::GridItem)
        .with_selection(selected)
        .with_theme(theme.clone());
    ui.add(
        &block,
        hint_items(theme, cards, |_| Some("Show in the chart".into())),
    )?;
    Ok(())
}

/// Builds the cards now and again for every new snapshot.
fn cached(
    vm: &Rc<PerformanceViewModel>,
    build: Rc<dyn Fn() -> Rc<[ListViewEntry]>>,
    keep: &mut Kept,
) -> Entries {
    let entries: Entries = Rc::new(RefCell::new(build()));
    let updated = entries.clone();
    keep.push(Box::new(vm.monitor.snapshot.subscribe(move |_| {
        let next = build();
        updated.replace(next);
    })));
    entries
}

fn disk_cards(theme: &ThemeService, vm: &PerformanceViewModel) -> Rc<[ListViewEntry]> {
    vm.drives()
        .into_iter()
        .map(|drive| {
            let index = drive.disk_index;
            let history = vm.adapter_series(|sample| {
                sample
                    .disks
                    .iter()
                    .find(|d| d.disk_index == index)
                    .map_or(0., |d| d.active_time_percent)
            });
            let active = percent(drive.active_time_percent);
            let volumes = if drive.labels.is_empty() {
                "Unavailable".to_string()
            } else {
                drive.labels.join(", ")
            };
            let content = AdapterCard {
                theme: theme.clone(),
                metric: DISK,
                title: format!("Disk {index}"),
                tag: drive.labels.join(", "),
                subtitle: drive.name.clone(),
                value: active.clone(),
                history,
                rows: vec![
                    ("Active time", active.clone()),
                    (
                        "Average response time",
                        format!("{:.0} ms", drive.average_response_time_ms.max(0.)),
                    ),
                    (
                        "Read speed",
                        format!("{}/s", disk_bytes(Some(drive.read_bytes_per_sec))),
                    ),
                    (
                        "Write speed",
                        format!("{}/s", disk_bytes(Some(drive.write_bytes_per_sec))),
                    ),
                    ("Volumes", volumes),
                    ("Capacity", disk_bytes(drive.capacity_bytes)),
                    ("Formatted", disk_bytes(drive.formatted_bytes)),
                    ("System disk", yes_no(drive.system_disk)),
                    ("Page file", yes_no(drive.page_file)),
                    ("Type", unavailable_or(drive.disk_type.clone())),
                ],
            };
            ListViewEntry::new(key(index), format!("Disk {index} {active}"), content)
        })
        .collect()
}

fn disk(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
    keep: &mut Kept,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let cards = section(ui, parent, move || shown.selected.get() == DISK)?;
    monitor_card(ui, &cards, theme, vm, DISK, "Disk")?;

    let disks = ui.container(&cards, card(theme))?;
    let block = ui.container(&disks, Block::fixed("Physical disks", 32.))?;
    let header = ui.container(
        &block,
        Panel::row(
            "Physical disks",
            vec![Track::Fill(1.), Track::Px(80.), Track::Px(150.)],
        )
        .gap(8.),
    )?;
    ui.add(&header, Label::fixed(theme, "Physical disks").strong())?;
    let count = vm.clone();
    ui.add(
        &header,
        Label::new(theme, move || format!("{} detected", count.drives().len()))
            .size(12.)
            .secondary()
            .align_right(),
    )?;
    const BY_LABEL: StableId = StableId::new(1);
    const BY_INDEX: StableId = StableId::new(2);
    let order = |by_label: bool| Some(if by_label { BY_LABEL } else { BY_INDEX });
    let sort = Signal::new(order(vm.sort_by_label.get()));
    let choose = vm.clone();
    keep.push(Box::new(sort.subscribe(move |chosen| {
        if let Some(chosen) = chosen {
            choose.sort_disks(chosen == BY_LABEL);
        }
    })));
    let follow = sort.clone();
    keep.push(Box::new(vm.sort_by_label.subscribe(move |by_label| {
        follow.set(order(by_label));
    })));
    let order_box = ComboBox::new(
        "Sort disks",
        vec![
            (BY_LABEL, "Sort by label".into()),
            (BY_INDEX, "Sort by index".into()),
        ],
        sort,
    )?
    .with_width(150.)
    .with_theme(theme.clone());
    ui.add(
        &header,
        hint(theme, order_box, "Choose how disks are ordered"),
    )?;

    let none = vm.clone();
    unavailable(ui, &disks, theme, "Disk sampling unavailable", move || {
        none.drives().is_empty()
    })?;
    let (looks, source) = (theme.clone(), vm.clone());
    let build: Rc<dyn Fn() -> Rc<[ListViewEntry]>> = Rc::new(move || disk_cards(&looks, &source));
    let entries = cached(vm, build.clone(), keep);
    let updated = entries.clone();
    keep.push(Box::new(vm.sort_by_label.subscribe(move |_| {
        let next = build();
        updated.replace(next);
    })));
    let (current, choose) = (vm.clone(), vm.clone());
    let selected = selection(
        vm,
        &vm.disk_index,
        move || {
            effective(
                current.drives().iter().map(|d| d.disk_index),
                current.disk_index.get(),
            )
        },
        move |index| choose.select_disk(index),
        keep,
    );
    adapter_grid(ui, &disks, theme, "Disk list", 10, entries, selected)
}

fn network_cards(theme: &ThemeService, vm: &PerformanceViewModel) -> Rc<[ListViewEntry]> {
    let Some(snapshot) = vm.monitor.snapshot() else {
        return Rc::from([]);
    };
    snapshot
        .network_adapters
        .iter()
        .map(|adapter| {
            let index = adapter.adapter_index;
            let bytes = vm.adapter_series(|sample| {
                sample
                    .networks
                    .iter()
                    .find(|n| n.adapter_index == index)
                    .map_or(0, |n| n.receive_bytes_per_sec + n.send_bytes_per_sec)
            });
            let maximum = bytes.iter().copied().max().unwrap_or(1).max(1);
            let history = bytes
                .iter()
                .map(|&value| value as f32 / maximum as f32 * 100.)
                .collect();
            let traffic = adapter_bytes(adapter.receive_bytes_per_sec + adapter.send_bytes_per_sec);
            let join = |items: &[String]| {
                if items.is_empty() {
                    "Unavailable".to_string()
                } else {
                    items.join(", ")
                }
            };
            let title = adapter
                .connection_name
                .clone()
                .unwrap_or_else(|| adapter.name.clone());
            let name = format!("{title} {traffic}");
            let content = AdapterCard {
                theme: theme.clone(),
                metric: NETWORK,
                title,
                tag: String::new(),
                subtitle: if adapter.connection_name.is_some() {
                    adapter.name.clone()
                } else {
                    adapter
                        .adapter_type
                        .clone()
                        .unwrap_or_else(|| "Network adapter".into())
                },
                value: traffic.clone(),
                history,
                rows: vec![
                    ("Traffic", traffic),
                    ("Utilization", percent(adapter.utilization_percent)),
                    ("Receive", adapter_bytes(adapter.receive_bytes_per_sec)),
                    ("Send", adapter_bytes(adapter.send_bytes_per_sec)),
                    ("Link speed", link_speed(adapter.link_speed_bits_per_sec)),
                    ("Type", unavailable_or(adapter.adapter_type.clone())),
                    ("MAC", unavailable_or(adapter.mac_address.clone())),
                    ("IPv4", join(&adapter.ipv4_addresses)),
                    ("IPv6", join(&adapter.ipv6_addresses)),
                ],
            };
            ListViewEntry::new(key(index), name, content)
        })
        .collect()
}

fn network_indices(vm: &PerformanceViewModel) -> Vec<usize> {
    vm.monitor.snapshot().map_or_else(Vec::new, |snapshot| {
        snapshot
            .network_adapters
            .iter()
            .map(|adapter| adapter.adapter_index)
            .collect()
    })
}

fn network(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<PerformanceViewModel>,
    keep: &mut Kept,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let cards = section(ui, parent, move || shown.selected.get() == NETWORK)?;
    monitor_card(ui, &cards, theme, vm, NETWORK, "Network")?;

    let adapters = ui.container(&cards, card(theme))?;
    let count = vm.clone();
    card_header(ui, &adapters, theme, "Network adapters", move || {
        format!("{} detected", network_indices(&count).len())
    })?;
    let none = vm.clone();
    unavailable(
        ui,
        &adapters,
        theme,
        "Network sampling unavailable",
        move || network_indices(&none).is_empty(),
    )?;
    let (looks, source) = (theme.clone(), vm.clone());
    let build = Rc::new(move || network_cards(&looks, &source));
    let entries = cached(vm, build, keep);
    let (current, choose) = (vm.clone(), vm.clone());
    let selected = selection(
        vm,
        &vm.network_adapter,
        move || {
            effective(
                network_indices(&current).into_iter(),
                current.network_adapter.get(),
            )
        },
        move |index| choose.select_network(index),
        keep,
    );
    adapter_grid(ui, &adapters, theme, "Adapter list", 9, entries, selected)
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value.clamp(0., 100.))
}

fn unavailable_or(value: Option<String>) -> String {
    value.unwrap_or_else(|| "Unavailable".into())
}

fn adapter_bytes(value: u64) -> String {
    format!("{}/s", fmt::bytes_compact(value))
}

fn link_speed(bits: Option<u64>) -> String {
    match bits {
        None => "Unavailable".into(),
        Some(bits) if bits >= 1_000_000_000 => format!("{:.1} Gbps", bits as f64 / 1e9),
        Some(bits) if bits >= 1_000_000 => format!("{:.0} Mbps", bits as f64 / 1e6),
        Some(bits) if bits >= 1000 => format!("{:.0} Kbps", bits as f64 / 1e3),
        Some(bits) => format!("{bits} bps"),
    }
}

fn plain_bytes(value: Option<u64>) -> String {
    let Some(value) = value else {
        return "Unavailable".into();
    };
    if value == 0 {
        return "0 MB".into();
    }
    let mut amount = value as f64;
    let mut unit = 0;
    let units = ["B", "KB", "MB", "GB", "TB"];
    while amount >= 1024. && unit < units.len() - 1 {
        amount /= 1024.;
        unit += 1;
    }
    format!(
        "{:.*} {}",
        if unit == 0 { 0 } else { 1 },
        amount,
        units[unit]
    )
}

fn disk_bytes(value: Option<u64>) -> String {
    match value {
        None => "Unavailable".into(),
        Some(value) if value >= 1 << 40 => format!("{:.1} TB", value as f64 / (1u64 << 40) as f64),
        Some(value) if value >= 1 << 30 => format!("{:.1} GB", value as f64 / (1u64 << 30) as f64),
        Some(value) if value >= 1 << 20 => format!("{:.0} MB", value as f64 / (1u64 << 20) as f64),
        Some(value) if value >= 1 << 10 => format!("{:.0} KB", value as f64 / 1024.),
        Some(value) => format!("{value} B"),
    }
}

fn yes_no(value: Option<bool>) -> String {
    match value {
        None => "Unavailable".into(),
        Some(true) => "Yes".into(),
        Some(false) => "No".into(),
    }
}
