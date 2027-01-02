//! The System theme's Processes page: metric cards, filter and commands, the
//! grouped process table and the selected process's details.

use super::{
    hint::{hint, hint_items},
    layout::{Panel, Track},
    process_table::ProcessTable,
    side_pane::{self, side_pane, Side},
    widgets::{bi, Action, Ink, Label},
};
use crate::ui::{
    fmt, platform,
    view_models::{MonitorViewModel, ProcessesViewModel},
};
use gaf::{
    BindError, Binding, Button, ButtonAppearance, Color, ContextMenuArea, ControlTreeBuilder,
    FluentPalette, GafError, MenuItem, SelectorBar, SelectorBarItem, Signal, Size, Sparkline,
    StableId, Subscription, TextBox, ThemeService, View, ViewBuilder, ViewScope,
};
use std::{path::Path, rc::Rc};

const TABS: [&str; 5] = ["All", "Apps", "Background", "Windows", "System"];
const END: StableId = StableId::new(1);
const LOCATION: StableId = StableId::new(2);
const DETAILS_WIDTH: f32 = 300.;
const DETAILS_PANE: &str = "processes";

/// The chart color of CPU, GPU, memory, disk and network.
pub fn metric_color(theme: &ThemeService, index: usize) -> Color {
    let palette = FluentPalette::of(theme);
    [
        palette.accent,
        palette.info,
        palette.accent_text,
        palette.success,
        palette.warning,
    ][index]
}

/// The five utilization cards with their history.
pub fn metric_cards(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    monitor: &Rc<MonitorViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row("Utilization", vec![Track::Fill(1.); 5]).gap(8.),
    )?;
    const NAMES: [&str; 5] = ["CPU", "GPU", "Memory", "Disk", "Network"];
    for (index, name) in NAMES.into_iter().enumerate() {
        let card = ui.container(
            &row,
            Panel::row(name, vec![Track::Px(96.), Track::Fill(1.)])
                .gap(8.)
                .padding(12.)
                .card(theme),
        )?;
        let text = ui.container(
            &card,
            Panel::column(name, vec![Track::Px(18.), Track::Px(32.), Track::Px(16.)]).gap(2.),
        )?;
        ui.add(&text, Label::fixed(theme, name).size(12.).secondary())?;
        let values = monitor.clone();
        ui.add(
            &text,
            Label::new(theme, move || {
                format!("{:.0}%", values.metric_percents()[index])
            })
            .size(24.)
            .strong(),
        )?;
        let detail = monitor.clone();
        ui.add(
            &text,
            Label::new(theme, move || detail.metric_details()[index].clone())
                .size(11.)
                .secondary(),
        )?;
        let series = monitor.clone();
        ui.add(
            &card,
            Sparkline::new(format!("{name} history"), move || series.series(index))?
                .with_range(0., 100.)?
                .with_area()
                .with_color(metric_color(theme, index))
                .with_theme(theme.clone()),
        )?;
    }
    Ok(())
}

pub struct ProcessesPage;

impl View<ProcessesViewModel> for ProcessesPage {
    fn build(&self, view: &mut ViewBuilder<'_, ProcessesViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        let page = ui.container(
            &scope,
            Panel::column("Processes", vec![Track::Px(88.), Track::Fill(1.)])
                .gap(12.)
                .padding_each([24., 0., 24., 16.]),
        )?;
        metric_cards(ui, &page, &theme, &vm.monitor)?;

        let shown = vm.clone();
        let body = ui.container(
            &page,
            Panel::adaptive_row("Process list", move |_| {
                if details_shown(&shown) {
                    let width = side_pane::width(&shown.app, DETAILS_PANE, DETAILS_WIDTH);
                    vec![Track::Fill(1.), Track::Px(width)]
                } else {
                    vec![Track::Fill(1.)]
                }
            })
            .gap(12.),
        )?;
        table_card(ui, &body, &theme, &vm)?;
        details(ui, &body, &theme, &vm)?;
        Ok(())
    }
}

fn details_shown(vm: &ProcessesViewModel) -> bool {
    vm.selected_process().is_some()
}

fn table_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<ProcessesViewModel>,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::column(
            "Processes",
            vec![Track::Px(56.), Track::Px(44.), Track::Fill(1.)],
        )
        .padding(1.)
        .card(theme),
    )?;
    let toolbar = ui.container(
        &card,
        Panel::row(
            "Process commands",
            vec![
                Track::Px(260.),
                Track::Fill(1.),
                Track::Px(104.),
                Track::Px(112.),
                Track::Px(112.),
            ],
        )
        .gap(8.)
        .padding_each([12., 12., 12., 12.]),
    )?;
    let text = vm.filter.text();
    ui.add(
        &toolbar,
        TextBox::new(
            "Filter processes",
            Binding::new(text, String::clone, |value| Ok(value.to_owned())),
        )
        .with_placeholder("Filter processes...")
        .with_theme(theme.clone(), None),
    )?;
    let total = vm.clone();
    ui.add(
        &toolbar,
        Label::new(theme, move || {
            let total = total
                .monitor
                .snapshot()
                .map_or(0, |snapshot| snapshot.total_processes);
            format!("{total} processes")
        })
        .secondary(),
    )?;
    let button = |label: &str, run: Box<dyn Fn()>| -> Result<Button, GafError> {
        Ok(Button::new(label, Action::new(run))?.with_theme(theme.clone(), None))
    };
    let expand = vm.clone();
    ui.add(
        &toolbar,
        hint(
            theme,
            button("Expand all", Box::new(move || expand.expand_all()))?,
            "Expand all process groups",
        ),
    )?;
    let collapse = vm.clone();
    ui.add(
        &toolbar,
        hint(
            theme,
            button("Collapse all", Box::new(move || collapse.collapse_all()))?,
            "Collapse all process groups",
        ),
    )?;
    let end = vm.clone();
    let can_end = vm.clone();
    let end_task = Button::new(
        "End task",
        Action::new(move || end_selected(&end))
            .enabled_when(move || can_end.selected_process().is_some()),
    )?
    .with_icon(bi("x-lg"))
    .with_appearance(ButtonAppearance::Accent)
    .with_theme(theme.clone(), None);
    ui.add(
        &toolbar,
        hint(theme, end_task, "End the selected process (Delete)"),
    )?;

    let selected = Signal::new(StableId::new(vm.tab.get() as u64 + 1));
    let tab = vm.clone();
    let follow: Subscription<StableId> = selected.subscribe(move |key| {
        tab.tab.set(key.get().saturating_sub(1) as usize);
    });
    let items = TABS
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let key = StableId::new(index as u64 + 1);
            SelectorBarItem::new(key, *title, key)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let tabs = SelectorBar::new("Process kinds", items, selected)?.with_theme(theme.clone());
    ui.add(
        &card,
        hint_items(theme, tabs, |item| {
            Some(match item.name() {
                "All" => "Show all processes".into(),
                "Apps" => "Show apps".into(),
                name => format!("Show {} processes", name.to_lowercase()),
            })
        }),
    )?;

    let menu = vm.clone();
    let enabled = vm.clone();
    let located = vm.clone();
    let items = vec![
        MenuItem::new(END, "End task")
            .with_icon(bi("x-lg"))
            .with_accelerator("Delete")
            .with_enabled(move || enabled.selected_process().is_some()),
        MenuItem::new(LOCATION, "Open file location")
            .with_icon(bi("folder2-open"))
            .with_enabled(move || {
                located
                    .selected_process()
                    .is_some_and(|row| !row.info.path.is_empty())
            }),
    ];
    let area = ContextMenuArea::new("Process actions", items, move |key| {
        match key {
            END => end_selected(&menu),
            LOCATION => open_location(&menu),
            _ => {}
        }
        Ok(())
    })?
    .with_theme(theme.clone())
    .with_min_width(200.);
    let area = ui.container(&card, area)?;
    ui.add(
        &area,
        ProcessTable::new(theme.clone(), vm.clone(), follow).hinted(),
    )?;
    Ok(())
}

pub fn end_selected(vm: &Rc<ProcessesViewModel>) {
    if let Some(row) = vm.selected_process() {
        vm.request_kill(row.info.pid, &row.info.name);
    }
}

fn open_location(vm: &Rc<ProcessesViewModel>) {
    if let Some(row) = vm
        .selected_process()
        .filter(|row| !row.info.path.is_empty())
    {
        platform::reveal_path(Path::new(&row.info.path));
    }
}

fn details(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<ProcessesViewModel>,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let pane = side_pane(
        ui,
        parent,
        theme,
        &vm.app,
        DETAILS_PANE,
        Side::Right,
        || "Details".into(),
        move || details_shown(&shown),
    )?;
    let panel = ui.container(
        &pane,
        Panel::column(
            "Process details",
            vec![
                Track::Px(32.),
                Track::Px(32.),
                Track::Px(32.),
                Track::Px(12.),
                Track::Px(20.),
                Track::Px(20.),
                Track::Px(20.),
                Track::Px(20.),
                Track::Px(20.),
                Track::Px(20.),
                Track::Px(20.),
            ],
        )
        .gap(8.)
        .padding_each([16., 8., 16., 16.]),
    )?;
    let title = ui.container(
        &panel,
        Panel::row("Process", vec![Track::Px(28.), Track::Fill(1.)]).gap(8.),
    )?;
    ui.add(&title, ProcessIcon::new(vm.clone()))?;
    let name = vm.clone();
    ui.add(
        &title,
        Label::new(theme, move || {
            name.selected_process()
                .map(|row| row.info.name)
                .unwrap_or_default()
        })
        .strong(),
    )?;
    let located = vm.clone();
    let open = Button::new(
        "Open file location",
        Action::new(move || open_location(&located)),
    )?
    .with_icon(bi("folder2-open"))
    .with_theme(theme.clone(), None);
    ui.add(
        &panel,
        hint(theme, open, "Show the program file in its folder"),
    )?;
    let end = vm.clone();
    let end_task = Button::new("End task", Action::new(move || end_selected(&end)))?
        .with_icon(bi("x-lg"))
        .with_theme(theme.clone(), None);
    ui.add(&panel, hint(theme, end_task, "End this process"))?;
    ui.add(&panel, Panel::row("Spacer", vec![]))?;
    for label in [
        "PID",
        "User",
        "Publisher",
        "CPU",
        "Memory",
        "Disk",
        "Network",
    ] {
        let row = ui.container(
            &panel,
            Panel::row(label, vec![Track::Px(80.), Track::Fill(1.)]).gap(8.),
        )?;
        ui.add(&row, Label::fixed(theme, label).size(13.).secondary())?;
        let value = vm.clone();
        ui.add(
            &row,
            Label::new(theme, move || {
                let Some(row) = value.selected_process() else {
                    return String::new();
                };
                match label {
                    "PID" => row.info.pid.to_string(),
                    "User" => ProcessTable::user(&row.info),
                    "Publisher" => ProcessTable::publisher(&row.info),
                    "CPU" => format!("{:.1}%", row.metrics.cpu_percent),
                    "Memory" => fmt::bytes_precise(row.metrics.memory_bytes),
                    "Disk" => fmt::bytes_rate(
                        row.metrics.disk_read_bytes + row.metrics.disk_written_bytes,
                    ),
                    _ => "0 Mbps".into(),
                }
            })
            .size(13.)
            .ink(Ink::Primary),
        )?;
    }
    Ok(())
}

/// The selected process's application icon.
struct ProcessIcon {
    vm: Rc<ProcessesViewModel>,
    bounds: gaf::Rect,
}

impl ProcessIcon {
    fn new(vm: Rc<ProcessesViewModel>) -> Self {
        Self {
            vm,
            bounds: gaf::Rect::default(),
        }
    }
}

impl gaf::Control for ProcessIcon {
    fn measure(&self, _: Size) -> Result<Size, GafError> {
        Size::new(24., 24.)
    }

    fn arrange(&mut self, bounds: gaf::Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut gaf::RenderContext) -> Result<(), GafError> {
        let icon = self
            .vm
            .selected_process()
            .and_then(|row| row.info.icon_data_url)
            .and_then(|url| self.vm.monitor.icon(&url));
        if let Some(icon) = icon {
            let origin = self.bounds.origin();
            let y = origin.y() + (self.bounds.size().height() - 24.) / 2.;
            let bounds =
                gaf::Rect::new(gaf::Point::new(origin.x() + 2., y)?, Size::new(24., 24.)?)?;
            context.draw_image(bounds, icon);
        }
        Ok(())
    }
}
