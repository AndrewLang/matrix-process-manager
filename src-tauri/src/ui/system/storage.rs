//! The System theme's Storage page: volume usage, cleanup candidates and usage
//! insights as cards or a table, the volumes pane and the cleaning overlay.
//!
//! `TableView` has no check box or button cells, so both layouts are rows of
//! GAF controls under an `ItemsControl`.

use super::{
    layout::{Panel, Track},
    widgets::{bi, Action, Ink, Keep, Label},
};
use crate::{
    models::{DiskUsageInsight, DiskVolumeUsage},
    ui::{fmt, platform, view_models::StorageViewModel},
};
use gaf::{
    Badge, BindError, BindingSource, BoundValue, Button, ButtonAppearance, Color,
    ControlTreeBuilder, CornerRadii, DataContext, EmptyState, EventPhase, FluentPalette, GafError,
    InfoBar, InfoBarSeverity, InputEvent, PanelChild, PanelLayout, Point, ProgressBar,
    PropertyReader, RangeValue, Rect, Reflect, RenderContext, ScrollView, SelectorBar,
    SelectorBarItem, SemanticAction, SemanticRole, Signal, Size, Spinner, StableId, StackAlignment,
    StackPanel, ThemeService, ToggleControl, ToggleState, Tone, TypedViewModel, View, ViewBuilder,
    ViewModelRef, ViewScope,
};
use std::{cell::RefCell, collections::BTreeMap, mem, num::NonZeroU32, path::Path, rc::Rc};

const OPEN_GLYPH: &str = "box-arrow-up-right";
const FOLDER_GLYPH: &str = "folder2-open";
const CLEAN_GLYPH: &str = "stars";
const ASIDE_WIDTH: f32 = 300.;
const TWO_COLUMNS_AT: f32 = 880.;
/// Aligns the column titles with the rows, which sit inside the list's padding.
const HEADER_PADDING: [f32; 4] = [20., 4., 20., 4.];
const NO_TARGETS: &str = "No cleanup folders found.";
const NO_INSIGHTS: &str = "No app or cache usage insights found for this volume.";

/// A cleanup target or usage insight as a row shows it.
#[derive(Clone, PartialEq)]
struct Entry {
    id: String,
    name: String,
    path: String,
    description: String,
    bytes: u64,
    category: String,
    safety: String,
    safe: bool,
}

#[derive(Clone, PartialEq)]
struct Volume {
    label: String,
    name: String,
    system: bool,
    free: u64,
    total: u64,
}

#[derive(Clone, PartialEq)]
enum RowKind {
    TargetCard(Entry),
    TargetLine(Entry),
    /// One line of insight cards in a grid of `columns`.
    InsightCards {
        entries: Vec<Entry>,
        columns: usize,
    },
    InsightLine(Entry),
    Volume(Volume),
    Drive {
        index: usize,
        name: String,
    },
}

/// The ViewModel of one item in the page's lists.
pub struct StorageRow {
    storage: Rc<StorageViewModel>,
    kind: RowKind,
}

impl Reflect for StorageRow {
    fn type_name(&self) -> &'static str {
        Self::NAME
    }

    fn property(&self, _: &str) -> Option<gaf::BoundProperty> {
        None
    }
}

impl TypedViewModel for StorageRow {
    const NAME: &'static str = "StorageRow";
}

/// The rows of one list, reusing the row of every unchanged item.
#[derive(Default)]
struct Rows {
    signal: Signal<Vec<ViewModelRef>>,
    shown: RefCell<Vec<Rc<StorageRow>>>,
}

impl Rows {
    fn show(&self, storage: &Rc<StorageViewModel>, kinds: Vec<RowKind>) {
        let next: Vec<Rc<StorageRow>> = {
            let shown = self.shown.borrow();
            kinds
                .into_iter()
                .map(|kind| {
                    shown
                        .iter()
                        .find(|row| row.kind == kind)
                        .cloned()
                        .unwrap_or_else(|| {
                            Rc::new(StorageRow {
                                storage: storage.clone(),
                                kind,
                            })
                        })
                })
                .collect()
        };
        let items = next.iter().cloned().map(ViewModelRef::from).collect();
        *self.shown.borrow_mut() = next;
        self.signal.set(items);
    }
}

/// Binds an items panel to a signal the view owns.
struct Items(Signal<Vec<ViewModelRef>>);

impl BindingSource<Vec<ViewModelRef>> for Items {
    fn plan(self, _: &DataContext) -> (Vec<String>, PropertyReader<Vec<ViewModelRef>>) {
        let items = self.0;
        (
            Vec::new(),
            Rc::new(move |_| Ok(BoundValue::write(items.clone()))),
        )
    }
}

fn volume(vm: &StorageViewModel) -> Option<DiskVolumeUsage> {
    let scan = vm.scan.get()?;
    let current = vm.volume.get();
    scan.volumes
        .iter()
        .find(|volume| volume.label == current)
        .or(scan.volumes.first())
        .cloned()
}

fn usage_percent(total: u64, free: u64) -> f32 {
    if total == 0 {
        return 0.;
    }
    ((total - free.min(total)) as f32 / total as f32 * 100.).clamp(0., 100.)
}

fn volume_name(name: &str) -> String {
    if name.is_empty() {
        "Local Disk".into()
    } else {
        name.into()
    }
}

fn targets(vm: &StorageViewModel) -> Vec<Entry> {
    vm.scan
        .get()
        .iter()
        .flat_map(|scan| scan.targets.iter())
        .filter(|target| target.exists || target.bytes > 0)
        .map(|target| Entry {
            id: target.id.clone(),
            name: target.name.clone(),
            path: target.path.clone(),
            description: target.description.clone(),
            bytes: target.bytes,
            category: String::new(),
            safety: String::new(),
            safe: false,
        })
        .collect()
}

fn insights(vm: &StorageViewModel) -> Vec<Entry> {
    vm.scan
        .get()
        .iter()
        .flat_map(|scan| scan.usage_insights.iter())
        .map(|insight| Entry {
            id: insight.id.clone(),
            name: insight.name.clone(),
            path: insight.path.clone(),
            description: insight.description.clone(),
            bytes: insight.bytes,
            category: insight.category.clone(),
            safety: insight.safety.clone(),
            safe: insight.safe_to_clean,
        })
        .collect()
}

fn target_bytes(vm: &StorageViewModel, selected_only: bool) -> u64 {
    let selected = vm.selected.get();
    vm.scan
        .get()
        .iter()
        .flat_map(|scan| scan.targets.iter())
        .filter(|target| !selected_only || selected.contains(&target.id))
        .map(|target| target.bytes)
        .sum()
}

fn detail_rows(vm: &StorageViewModel, columns: usize) -> Vec<RowKind> {
    match (vm.insights_tab.get(), vm.table.get()) {
        (true, false) => insights(vm)
            .chunks(columns.max(1))
            .map(|entries| RowKind::InsightCards {
                entries: entries.to_vec(),
                columns: columns.max(1),
            })
            .collect(),
        (true, true) => insights(vm).into_iter().map(RowKind::InsightLine).collect(),
        (false, false) => targets(vm).into_iter().map(RowKind::TargetCard).collect(),
        (false, true) => targets(vm).into_iter().map(RowKind::TargetLine).collect(),
    }
}

fn aside_rows(vm: &StorageViewModel) -> Vec<RowKind> {
    let scan = vm.scan.get();
    let volumes = scan.iter().flat_map(|scan| scan.volumes.iter()).map(|v| {
        RowKind::Volume(Volume {
            label: v.label.clone(),
            name: v.name.clone(),
            system: v.system_drive,
            free: v.free_bytes,
            total: v.total_bytes,
        })
    });
    let snapshot = vm.monitor.snapshot.get();
    let drives = snapshot
        .iter()
        .flat_map(|snapshot| snapshot.disk_drives.iter())
        .map(|drive| RowKind::Drive {
            index: drive.disk_index,
            name: drive.name.clone(),
        });
    volumes.chain(drives).collect()
}

fn percent_range(value: f32) -> Result<RangeValue, GafError> {
    RangeValue::new(
        0,
        100,
        value.round().clamp(0., 100.) as i32,
        NonZeroU32::MIN,
    )
}

pub struct StoragePage;

impl View<StorageViewModel> for StoragePage {
    fn build(&self, view: &mut ViewBuilder<'_, StorageViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        let mut keep: Vec<Box<dyn std::any::Any>> = Vec::new();

        let error_open = Signal::new(!vm.error.get().is_empty());
        let open = error_open.clone();
        keep.push(Box::new(vm.error.subscribe(move |error| {
            open.set(!error.is_empty());
        })));

        let finished = {
            let vm = vm.clone();
            move || vm.released.get().is_some() || vm.skipped.get() > 0
        };
        let severity = {
            let vm = vm.clone();
            move || {
                if vm.skipped.get() > 0 {
                    InfoBarSeverity::Warning
                } else {
                    InfoBarSeverity::Success
                }
            }
        };
        let result_open = Signal::new(finished());
        let result_severity = Signal::new(severity());
        let report: Rc<dyn Fn()> = {
            let open = result_open.clone();
            let shown = result_severity.clone();
            Rc::new(move || {
                shown.set(severity());
                open.set(finished());
            })
        };
        let changed = report.clone();
        keep.push(Box::new(vm.released.subscribe(move |_| changed())));
        keep.push(Box::new(vm.skipped.subscribe(move |_| report())));

        let (errors, results) = (error_open.clone(), result_open.clone());
        let page = ui.container(
            &scope,
            Panel::adaptive_column("Storage", move |_| {
                // The first, empty track holds the subscriptions.
                let mut tracks = vec![Track::Px(0.), Track::Px(32.)];
                if errors.get() {
                    tracks.push(Track::Px(50.));
                }
                if results.get() {
                    tracks.push(Track::Px(50.));
                }
                tracks.extend([Track::Px(92.), Track::Px(6.), Track::Fill(1.)]);
                tracks
            })
            .gap(12.)
            .padding_each([24., 0., 24., 16.]),
        )?;
        let holder = ui.container(&page, Panel::row("Subscriptions", vec![]))?;
        commands(ui, &page, &theme, &vm)?;

        let message = vm.clone();
        ui.add(
            &page,
            InfoBar::new(
                "Storage",
                "Storage failed",
                Signal::new(InfoBarSeverity::Error).read_only(),
                error_open,
            )?
            .with_message_binding(move || message.error.get())
            .with_theme(theme.clone()),
        )?;
        let message = vm.clone();
        ui.add(
            &page,
            InfoBar::new("Cleaned", "Done", result_severity.read_only(), result_open)?
                .with_message_binding(move || {
                    let mut parts = Vec::new();
                    if let Some(bytes) = message.released.get() {
                        parts.push(format!("{} released", fmt::bytes_compact(bytes)));
                    }
                    let skipped = message.skipped.get();
                    if skipped > 0 {
                        parts.push(format!("{} skipped", fmt::bytes_compact(skipped)));
                    }
                    parts.join(" \u{B7} ")
                })
                .with_theme(theme.clone()),
        )?;

        stats(ui, &page, &theme, &vm)?;

        let used = {
            let vm = vm.clone();
            move || {
                percent_range(
                    volume(&vm).map_or(0., |v| usage_percent(v.total_bytes, v.free_bytes)),
                )
            }
        };
        let usage = Signal::new(used()?);
        ui.add(
            &page,
            ProgressBar::new("Volume usage", usage.read_only())?.with_theme(theme.clone()),
        )?;
        let update: Rc<dyn Fn()> = Rc::new(move || {
            if let Ok(value) = used() {
                usage.set(value);
            }
        });
        let changed = update.clone();
        keep.push(Box::new(vm.scan.subscribe(move |_| changed())));
        keep.push(Box::new(vm.volume.subscribe(move |_| update())));

        let body = ui.container(
            &page,
            Panel::row(
                "Storage content",
                vec![Track::Fill(1.), Track::Px(ASIDE_WIDTH)],
            )
            .gap(12.),
        )?;
        details(ui, &body, &theme, &vm, &mut keep)?;
        aside(ui, &body, &theme, &vm, &mut keep)?;

        // Past the last track, so the overlay covers the page.
        let busy = vm.clone();
        let overlay = ui.container(
            &page,
            Notice::new(&theme, true, move || busy.cleaning.get()),
        )?;
        let cleaning = vm.clone();
        notice_content(
            ui,
            &overlay,
            &theme,
            vm.cleaning.clone(),
            "Cleaning Storage",
            move || {
                let volume = cleaning.volume.get();
                let volume = if volume.is_empty() {
                    "the selected volume"
                } else {
                    volume.as_str()
                };
                format!("Removing selected cleanup candidates from {volume}.")
            },
        )?;
        ui.add(&holder, Keep(keep))?;
        Ok(())
    }
}

fn commands(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StorageViewModel>,
) -> Result<(), BindError> {
    let bar = ui.container(
        parent,
        Panel::row(
            "Storage commands",
            vec![Track::Fill(1.), Track::Px(108.), Track::Px(96.)],
        )
        .gap(8.),
    )?;
    ui.add(&bar, Panel::row("Spacer", vec![]))?;
    let refresh = vm.clone();
    let idle = vm.clone();
    ui.add(
        &bar,
        Button::new(
            "Refresh",
            Action::new(move || refresh.rescan())
                .enabled_when(move || !idle.loading.get() && !idle.cleaning.get()),
        )?
        .with_icon(bi("arrow-clockwise"))
        .with_theme(theme.clone(), None),
    )?;
    let clean = vm.clone();
    let ready = vm.clone();
    ui.add(
        &bar,
        Button::new(
            "Clean",
            Action::new(move || clean.request_clean_targets())
                .enabled_when(move || !ready.selected.get().is_empty() && !ready.cleaning.get()),
        )?
        .with_icon(bi(CLEAN_GLYPH))
        .with_appearance(ButtonAppearance::Accent)
        .with_theme(theme.clone(), None),
    )?;
    Ok(())
}

fn stats(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StorageViewModel>,
) -> Result<(), BindError> {
    type Text = fn(&StorageViewModel) -> String;
    const CARDS: [(&str, Ink, Text, Text); 4] = [
        (
            "Selected Volume",
            Ink::Primary,
            |vm| volume(vm).map_or_else(|| "Unavailable".into(), |v| v.label),
            |vm| volume(vm).map_or_else(|| "No volume selected".into(), |v| volume_name(&v.name)),
        ),
        (
            "Used",
            Ink::Primary,
            |vm| {
                let used = volume(vm).map_or(0., |v| usage_percent(v.total_bytes, v.free_bytes));
                format!("{used:.0}%")
            },
            |vm| {
                let volume = volume(vm);
                let used = volume
                    .as_ref()
                    .map_or(0, |v| v.total_bytes.saturating_sub(v.free_bytes));
                let total = volume.map_or_else(
                    || "Unavailable".into(),
                    |v| fmt::bytes_compact(v.total_bytes),
                );
                format!("{} of {total}", fmt::bytes_compact(used))
            },
        ),
        (
            "Free",
            Ink::Success,
            |vm| {
                volume(vm).map_or_else(
                    || "Unavailable".into(),
                    |v| fmt::bytes_compact(v.free_bytes),
                )
            },
            |vm| {
                let used = volume(vm).map_or(0., |v| usage_percent(v.total_bytes, v.free_bytes));
                format!("{:.0}% available", 100. - used)
            },
        ),
        (
            "Cleanable",
            Ink::Accent,
            |vm| fmt::bytes_compact(target_bytes(vm, false)),
            |vm| format!("{} selected", fmt::bytes_compact(target_bytes(vm, true))),
        ),
    ];

    let row = ui.container(
        parent,
        Panel::row("Volume summary", vec![Track::Fill(1.); CARDS.len()]).gap(8.),
    )?;
    for (name, ink, value, caption) in CARDS {
        let card = ui.container(
            &row,
            Panel::column(name, vec![Track::Px(18.), Track::Px(32.), Track::Px(16.)])
                .gap(2.)
                .padding(11.)
                .card(theme),
        )?;
        ui.add(&card, Label::fixed(theme, name).size(12.).secondary())?;
        let shown = vm.clone();
        ui.add(
            &card,
            Label::new(theme, move || value(&shown))
                .size(24.)
                .strong()
                .ink(ink),
        )?;
        let shown = vm.clone();
        ui.add(
            &card,
            Label::new(theme, move || caption(&shown))
                .size(11.)
                .secondary(),
        )?;
    }
    Ok(())
}

/// Keeps a selector bar and one of the ViewModel's two-way choices in step.
fn choice(
    theme: &ThemeService,
    name: &'static str,
    titles: [&str; 2],
    value: &Signal<bool>,
    keep: &mut Vec<Box<dyn std::any::Any>>,
) -> Result<SelectorBar, GafError> {
    let key = |second: bool| StableId::new(if second { 2 } else { 1 });
    let selected = Signal::new(key(value.get()));
    let target = value.clone();
    keep.push(Box::new(selected.subscribe(move |chosen| {
        target.set(chosen == key(true));
    })));
    let shown = selected.clone();
    keep.push(Box::new(value.subscribe(move |second| {
        shown.set(key(second));
    })));
    let items = titles
        .iter()
        .zip([key(false), key(true)])
        .map(|(title, key)| SelectorBarItem::new(key, *title, key))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SelectorBar::new(name, items, selected)?.with_theme(theme.clone()))
}

fn details(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StorageViewModel>,
    keep: &mut Vec<Box<dyn std::any::Any>>,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let card = ui.container(
        parent,
        Panel::adaptive_column("Storage details", move |_| {
            let mut tracks = vec![Track::Px(52.), Track::Px(48.)];
            if shown.table.get() {
                tracks.push(Track::Px(28.));
            }
            tracks.push(Track::Fill(1.));
            tracks
        })
        .padding(1.)
        .card(theme),
    )?;

    let title = ui.container(
        &card,
        Panel::row("Summary", vec![Track::Fill(1.), Track::Px(100.)])
            .gap(8.)
            .padding_each([12., 12., 12., 0.]),
    )?;
    let text = ui.container(
        &title,
        Panel::column("Storage Details", vec![Track::Px(20.), Track::Px(18.)]).gap(2.),
    )?;
    ui.add(&text, Label::fixed(theme, "Storage Details").strong())?;
    let shown = vm.clone();
    ui.add(
        &text,
        Label::new(theme, move || {
            let volume = volume(&shown).map_or_else(|| "selected volume".into(), |v| v.label);
            if shown.insights_tab.get() {
                format!(
                    "{} app, tool, and cache folders on {volume}",
                    insights(&shown).len()
                )
            } else {
                format!("{} cleanup folders on {volume}", targets(&shown).len())
            }
        })
        .size(12.)
        .secondary(),
    )?;
    let shown = vm.clone();
    ui.add(
        &title,
        Label::new(theme, move || {
            if shown.loading.get() {
                "Scanning...".into()
            } else if shown.insights_tab.get() {
                fmt::bytes_compact(insights(&shown).iter().map(|entry| entry.bytes).sum())
            } else {
                fmt::bytes_compact(target_bytes(&shown, false))
            }
        })
        .size(13.)
        .secondary()
        .align_right(),
    )?;

    let tabs = ui.container(
        &card,
        Panel::row("Views", vec![Track::Fill(1.), Track::Px(144.)]).gap(8.),
    )?;
    ui.add(
        &tabs,
        choice(
            theme,
            "Storage lists",
            ["Candidates", "Insights"],
            &vm.insights_tab,
            keep,
        )?,
    )?;
    ui.add(
        &tabs,
        choice(theme, "Storage layout", ["Cards", "Table"], &vm.table, keep)?,
    )?;

    let shown = vm.clone();
    let header = ui.container(
        &card,
        target_line("Candidate columns")
            .padding_each(HEADER_PADDING)
            .visible_when(move || shown.table.get() && !shown.insights_tab.get()),
    )?;
    for (title, right) in [
        ("", false),
        ("Candidate", false),
        ("Size", true),
        ("Path", false),
        ("Detail", false),
        ("", false),
    ] {
        column_title(ui, &header, theme, title, right)?;
    }
    let shown = vm.clone();
    let header = ui.container(
        &card,
        insight_line("Insight columns")
            .padding_each(HEADER_PADDING)
            .visible_when(move || shown.table.get() && shown.insights_tab.get()),
    )?;
    for (title, right) in [
        ("Name", false),
        ("Category", false),
        ("Safety", false),
        ("Size", true),
        ("Path", false),
        ("Detail", false),
        ("", false),
    ] {
        column_title(ui, &header, theme, title, right)?;
    }

    let columns = Signal::new(1usize);
    let rows = Rc::new(Rows::default());
    let update: Rc<dyn Fn()> = {
        let rows = rows.clone();
        let vm = vm.clone();
        let columns = columns.clone();
        Rc::new(move || rows.show(&vm, detail_rows(&vm, columns.get())))
    };
    update();
    let changed = update.clone();
    keep.push(Box::new(vm.scan.subscribe(move |_| changed())));
    let changed = update.clone();
    keep.push(Box::new(vm.insights_tab.subscribe(move |_| changed())));
    let changed = update.clone();
    keep.push(Box::new(vm.table.subscribe(move |_| changed())));
    keep.push(Box::new(columns.subscribe(move |_| update())));

    let body = ui.container(
        &card,
        Panel::column("Storage list", vec![Track::Px(0.), Track::Fill(1.)]),
    )?;
    ui.add(&body, ColumnProbe::new(columns))?;
    let scroll = ui.container(&body, scroll_view(theme, "Storage items"))?;
    let spaced = vm.clone();
    ui.items(
        &scroll,
        Items(rows.signal.clone()),
        StackPanel::new()
            .with_padding(8., 8.)
            .with_spacing_source(move || if spaced.table.get() { 0. } else { 8. })
            .with_alignment(StackAlignment::Stretch),
        None,
    )?;

    let loading = vm.clone();
    let notice = ui.container(
        &body,
        Notice::new(theme, false, move || {
            loading.loading.get() && loading.scan.get().is_none()
        }),
    )?;
    notice_content(
        ui,
        &notice,
        theme,
        vm.loading.clone(),
        "Loading Storage",
        || "Scanning volumes and cleanup candidates.".into(),
    )?;
    for (insights_tab, message) in [(false, NO_TARGETS), (true, NO_INSIGHTS)] {
        let shown = vm.clone();
        let empty = ui.container(
            &body,
            Panel::column(message, vec![Track::Fill(1.)]).visible_when(move || {
                !shown.loading.get()
                    && shown.insights_tab.get() == insights_tab
                    && if insights_tab {
                        insights(&shown).is_empty()
                    } else {
                        targets(&shown).is_empty()
                    }
            }),
        )?;
        ui.add(&empty, EmptyState::new(theme, bi("device-hdd"), message))?;
    }
    Ok(())
}

fn aside(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StorageViewModel>,
    keep: &mut Vec<Box<dyn std::any::Any>>,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::column("Volumes", vec![Track::Px(52.), Track::Fill(1.)])
            .padding(1.)
            .card(theme),
    )?;
    let title = ui.container(
        &card,
        Panel::column("Volume count", vec![Track::Px(20.), Track::Px(18.)])
            .gap(2.)
            .padding_each([12., 12., 12., 0.]),
    )?;
    ui.add(&title, Label::fixed(theme, "Volumes").strong())?;
    let shown = vm.clone();
    ui.add(
        &title,
        Label::new(theme, move || {
            let count = shown.scan.get().map_or(0, |scan| scan.volumes.len());
            format!("{count} fixed drives")
        })
        .size(12.)
        .secondary(),
    )?;

    let rows = Rc::new(Rows::default());
    let update: Rc<dyn Fn()> = {
        let rows = rows.clone();
        let vm = vm.clone();
        Rc::new(move || rows.show(&vm, aside_rows(&vm)))
    };
    update();
    let changed = update.clone();
    keep.push(Box::new(vm.scan.subscribe(move |_| changed())));
    keep.push(Box::new(vm.monitor.snapshot.subscribe(move |_| update())));

    let scroll = ui.container(&card, scroll_view(theme, "Volume list"))?;
    ui.items(
        &scroll,
        Items(rows.signal.clone()),
        StackPanel::new()
            .with_padding(8., 8.)
            .with_spacing(8.)
            .with_alignment(StackAlignment::Stretch),
        None,
    )?;
    Ok(())
}

fn scroll_view(theme: &ThemeService, name: &str) -> ScrollView {
    let theme = theme.clone();
    ScrollView::filling(name).with_overlay_scroll_bar(move || {
        let palette = FluentPalette::of(&theme);
        (palette.flyout, palette.control_strong_fill)
    })
}

fn target_line(name: &'static str) -> Panel {
    Panel::row(
        name,
        vec![
            Track::Px(24.),
            Track::Fill(2.),
            Track::Px(72.),
            Track::Fill(3.),
            Track::Fill(2.),
            Track::Px(40.),
        ],
    )
    .gap(8.)
    .padding_each([12., 4., 12., 4.])
}

fn insight_line(name: &'static str) -> Panel {
    Panel::row(
        name,
        vec![
            Track::Fill(2.),
            Track::Px(120.),
            Track::Px(64.),
            Track::Px(72.),
            Track::Fill(3.),
            Track::Fill(2.),
            Track::Px(84.),
        ],
    )
    .gap(8.)
    .padding_each([12., 4., 12., 4.])
}

fn column_title(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    title: &str,
    right: bool,
) -> Result<(), BindError> {
    let mut label = Label::fixed(theme, title).size(12.).strong().secondary();
    if right {
        label = label.align_right();
    }
    ui.add(parent, label)?;
    Ok(())
}

/// A horizontal run of controls at their natural size, centered vertically.
fn inline(ui: &mut ControlTreeBuilder, parent: &ViewScope) -> Result<ViewScope, BindError> {
    ui.stack(
        parent,
        StackPanel::horizontal()
            .with_spacing(4.)
            .with_alignment(StackAlignment::Center),
    )
}

fn reveal_button(theme: &ThemeService, icon: &'static str, path: &str) -> Result<Button, GafError> {
    let path = path.to_owned();
    Ok(Button::icon_only(
        "Open folder",
        bi(icon),
        Action::new(move || platform::reveal_path(Path::new(&path))),
    )?
    .with_theme(theme.clone(), None))
}

fn insight_actions(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
) -> Result<(), BindError> {
    let actions = inline(ui, parent)?;
    ui.add(&actions, reveal_button(theme, OPEN_GLYPH, &entry.path)?)?;
    let vm = storage.clone();
    let id = entry.id.clone();
    ui.add(
        &actions,
        Button::icon_only(
            "Clean folder",
            bi(CLEAN_GLYPH),
            Action::new(move || {
                let insight: Option<DiskUsageInsight> = vm.scan.get().and_then(|scan| {
                    scan.usage_insights
                        .iter()
                        .find(|insight| insight.id == id)
                        .cloned()
                });
                if let Some(insight) = insight {
                    vm.request_clean_insight(&insight);
                }
            }),
        )?
        .with_theme(theme.clone(), None),
    )?;
    Ok(())
}

fn check_box(
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
) -> Result<ToggleControl, GafError> {
    let read = storage.clone();
    let write = storage.clone();
    let id = entry.id.clone();
    let chosen = entry.id.clone();
    Ok(ToggleControl::check_box_bound(
        entry.name.clone(),
        false,
        move || {
            if read.selected.get().contains(&id) {
                ToggleState::On
            } else {
                ToggleState::Off
            }
        },
        move |next| {
            let changed = write.selected.get().contains(&chosen) != (next == ToggleState::On);
            if changed {
                write.toggle_target(&chosen);
            }
            changed
        },
    )?
    .with_hidden_label()
    .with_theme(theme.clone()))
}

fn safety_badge(theme: &ThemeService, safe: bool) -> Badge {
    if safe {
        Badge::new(theme, "Safe").with_tone(Tone::Success)
    } else {
        Badge::new(theme, "Inspect").with_tone(Tone::Warning)
    }
}

fn category_badge(theme: &ThemeService, category: &str) -> Badge {
    let tone = if category == "Apps over 1 GB" {
        Tone::Warning
    } else {
        Tone::Neutral
    };
    Badge::new(theme, category).with_tone(tone)
}

pub struct StorageRowView;

impl View<StorageRow> for StorageRowView {
    fn build(&self, view: &mut ViewBuilder<'_, StorageRow>) -> Result<(), BindError> {
        let row = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        match &row.kind {
            RowKind::TargetCard(entry) => target_card(ui, &scope, &theme, &row.storage, entry),
            RowKind::TargetLine(entry) => target_row(ui, &scope, &theme, &row.storage, entry),
            RowKind::InsightCards { entries, columns } => {
                let frame = ui.container(&scope, Frame::new("Insights", &theme, 108.))?;
                let line = ui.container(
                    &frame,
                    Panel::row("Insights", vec![Track::Fill(1.); *columns]).gap(8.),
                )?;
                for entry in entries {
                    insight_card(ui, &line, &theme, &row.storage, entry)?;
                }
                for _ in entries.len()..*columns {
                    ui.add(&line, Panel::row("Spacer", vec![]))?;
                }
                Ok(())
            }
            RowKind::InsightLine(entry) => insight_row(ui, &scope, &theme, &row.storage, entry),
            RowKind::Volume(volume) => volume_card(ui, &scope, &theme, &row.storage, volume),
            RowKind::Drive { index, name } => {
                drive_card(ui, &scope, &theme, &row.storage, *index, name)
            }
        }
    }
}

/// A frame that toggles its cleanup target when clicked outside its button.
fn target_frame(
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
    height: f32,
) -> Frame {
    let vm = storage.clone();
    let id = entry.id.clone();
    let selected = storage.clone();
    let chosen = entry.id.clone();
    Frame::new(entry.name.clone(), theme, height)
        .selected_when(move || selected.selected.get().contains(&chosen))
        .on_press(52., move || vm.toggle_target(&id))
}

fn target_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
) -> Result<(), BindError> {
    let frame = ui.container(
        parent,
        target_frame(theme, storage, entry, 88.).with_style(FrameStyle::Card),
    )?;
    let card = ui.container(
        &frame,
        Panel::row(
            "Cleanup candidate",
            vec![Track::Px(24.), Track::Fill(1.), Track::Px(40.)],
        )
        .gap(12.)
        .padding(12.),
    )?;
    let check = inline(ui, &card)?;
    ui.add(&check, check_box(theme, storage, entry)?)?;
    let text = ui.container(
        &card,
        Panel::column(
            "Details",
            vec![Track::Px(22.), Track::Px(18.), Track::Px(16.)],
        )
        .gap(4.),
    )?;
    let title = inline(ui, &text)?;
    ui.add(
        &title,
        Label::fixed(theme, entry.name.clone()).size(13.).strong(),
    )?;
    ui.add(&title, Badge::new(theme, fmt::bytes_compact(entry.bytes)))?;
    ui.add(
        &text,
        Label::fixed(theme, entry.path.clone())
            .size(12.)
            .secondary(),
    )?;
    ui.add(
        &text,
        Label::fixed(theme, entry.description.clone())
            .size(11.)
            .ink(Ink::Tertiary),
    )?;
    let actions = inline(ui, &card)?;
    ui.add(&actions, reveal_button(theme, FOLDER_GLYPH, &entry.path)?)?;
    Ok(())
}

fn target_row(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
) -> Result<(), BindError> {
    let frame = ui.container(
        parent,
        target_frame(theme, storage, entry, 40.).with_style(FrameStyle::Line),
    )?;
    let line = ui.container(&frame, target_line("Cleanup candidate"))?;
    let check = inline(ui, &line)?;
    ui.add(&check, check_box(theme, storage, entry)?)?;
    ui.add(&line, Label::fixed(theme, entry.name.clone()).size(13.))?;
    ui.add(
        &line,
        Label::fixed(theme, fmt::bytes_compact(entry.bytes))
            .size(13.)
            .align_right(),
    )?;
    ui.add(
        &line,
        Label::fixed(theme, entry.path.clone())
            .size(13.)
            .secondary(),
    )?;
    ui.add(
        &line,
        Label::fixed(theme, entry.description.clone())
            .size(13.)
            .ink(Ink::Tertiary),
    )?;
    let actions = inline(ui, &line)?;
    ui.add(&actions, reveal_button(theme, FOLDER_GLYPH, &entry.path)?)?;
    Ok(())
}

fn insight_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::row("Usage insight", vec![Track::Fill(1.), Track::Px(84.)])
            .gap(12.)
            .padding(12.)
            .card(theme),
    )?;
    let text = ui.container(
        &card,
        Panel::column(
            "Details",
            vec![
                Track::Px(22.),
                Track::Px(18.),
                Track::Px(16.),
                Track::Px(16.),
            ],
        )
        .gap(4.),
    )?;
    let title = inline(ui, &text)?;
    ui.add(
        &title,
        Label::fixed(theme, entry.name.clone()).size(13.).strong(),
    )?;
    ui.add(&title, category_badge(theme, &entry.category))?;
    ui.add(&title, safety_badge(theme, entry.safe))?;
    ui.add(
        &title,
        Badge::new(theme, fmt::bytes_compact(entry.bytes)).with_tone(Tone::Primary),
    )?;
    ui.add(
        &text,
        Label::fixed(theme, entry.path.clone())
            .size(12.)
            .secondary(),
    )?;
    for line in [&entry.description, &entry.safety] {
        ui.add(
            &text,
            Label::fixed(theme, line.clone())
                .size(11.)
                .ink(Ink::Tertiary),
        )?;
    }
    insight_actions(ui, &card, theme, storage, entry)
}

fn insight_row(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    entry: &Entry,
) -> Result<(), BindError> {
    let frame = ui.container(
        parent,
        Frame::new(entry.name.clone(), theme, 40.).with_style(FrameStyle::Line),
    )?;
    let line = ui.container(&frame, insight_line("Usage insight"))?;
    ui.add(&line, Label::fixed(theme, entry.name.clone()).size(13.))?;
    let category = inline(ui, &line)?;
    ui.add(&category, category_badge(theme, &entry.category))?;
    let safety = inline(ui, &line)?;
    ui.add(&safety, safety_badge(theme, entry.safe))?;
    ui.add(
        &line,
        Label::fixed(theme, fmt::bytes_compact(entry.bytes))
            .size(13.)
            .align_right(),
    )?;
    ui.add(
        &line,
        Label::fixed(theme, entry.path.clone())
            .size(13.)
            .secondary(),
    )?;
    ui.add(
        &line,
        Label::fixed(theme, entry.description.clone())
            .size(13.)
            .ink(Ink::Tertiary),
    )?;
    insight_actions(ui, &line, theme, storage, entry)
}

/// A label and its right-aligned value.
fn pair(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    name: &'static str,
    value: impl Fn() -> String + 'static,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row(name, vec![Track::Px(56.), Track::Fill(1.)]).gap(8.),
    )?;
    ui.add(&row, Label::fixed(theme, name).size(11.).secondary())?;
    ui.add(&row, Label::new(theme, value).size(11.).align_right())?;
    Ok(())
}

fn volume_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    item: &Volume,
) -> Result<(), BindError> {
    let vm = storage.clone();
    let label = item.label.clone();
    let shown = storage.clone();
    let current = item.label.clone();
    let frame = ui.container(
        parent,
        Frame::new(item.label.clone(), theme, 122.)
            .with_style(FrameStyle::Card)
            .selected_when(move || volume(&shown).is_some_and(|v| v.label == current))
            .on_press(0., move || {
                vm.volume.set(label.clone());
            }),
    )?;
    let card = ui.container(
        &frame,
        Panel::column(
            "Volume",
            vec![
                Track::Px(20.),
                Track::Px(18.),
                Track::Px(6.),
                Track::Px(16.),
                Track::Px(16.),
            ],
        )
        .gap(4.)
        .padding_each([12., 12., 12., 12.]),
    )?;
    let title = ui.container(
        &card,
        Panel::row("Drive", vec![Track::Fill(1.), Track::Px(60.)]).gap(8.),
    )?;
    ui.add(
        &title,
        Label::fixed(theme, item.label.clone()).size(13.).strong(),
    )?;
    if item.system {
        ui.add(&title, Badge::new(theme, "System").with_tone(Tone::Primary))?;
    }
    ui.add(
        &card,
        Label::fixed(theme, volume_name(&item.name))
            .size(12.)
            .secondary(),
    )?;
    let free = percent_range(100. - usage_percent(item.total, item.free))?;
    ui.add(
        &card,
        ProgressBar::new("Free space", Signal::new(free).read_only())?.with_theme(theme.clone()),
    )?;
    let (free, total) = (item.free, item.total);
    pair(ui, &card, theme, "Free", move || fmt::bytes_compact(free))?;
    pair(ui, &card, theme, "Total", move || fmt::bytes_compact(total))
}

fn drive_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    storage: &Rc<StorageViewModel>,
    index: usize,
    name: &str,
) -> Result<(), BindError> {
    let frame = ui.container(
        parent,
        Frame::new(format!("Disk {index}"), theme, 108.).with_style(FrameStyle::Card),
    )?;
    let card = ui.container(
        &frame,
        Panel::column(
            "Disk activity",
            vec![
                Track::Px(20.),
                Track::Px(18.),
                Track::Px(16.),
                Track::Px(16.),
            ],
        )
        .gap(4.)
        .padding(12.),
    )?;
    // Reads this drive's latest sample.
    let reading = |format: fn(f32, u64, u64) -> String| {
        let monitor = storage.monitor.clone();
        move || {
            monitor
                .snapshot
                .get()
                .and_then(|snapshot| {
                    snapshot
                        .disk_drives
                        .iter()
                        .find(|drive| drive.disk_index == index)
                        .map(|drive| {
                            format(
                                drive.active_time_percent,
                                drive.read_bytes_per_sec,
                                drive.write_bytes_per_sec,
                            )
                        })
                })
                .unwrap_or_default()
        }
    };
    let title = ui.container(
        &card,
        Panel::row("Drive", vec![Track::Fill(1.), Track::Px(48.)]).gap(8.),
    )?;
    ui.add(
        &title,
        Label::fixed(theme, format!("Disk {index}"))
            .size(13.)
            .strong(),
    )?;
    ui.add(
        &title,
        Label::new(
            theme,
            reading(|active, _, _| format!("{:.0}%", active.clamp(0., 100.))),
        )
        .size(13.)
        .ink(Ink::Success)
        .align_right(),
    )?;
    ui.add(&card, Label::fixed(theme, name).size(12.).secondary())?;
    pair(
        ui,
        &card,
        theme,
        "Read",
        reading(|_, read, _| format!("{}/s", fmt::bytes_compact(read))),
    )?;
    pair(
        ui,
        &card,
        theme,
        "Write",
        reading(|_, _, write| format!("{}/s", fmt::bytes_compact(write))),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum FrameStyle {
    Plain,
    /// A card with hover and selection.
    Card,
    /// A table row with a divider, hover and selection.
    Line,
}

#[derive(Clone, Copy)]
struct FrameLayout {
    height: f32,
}

impl PanelLayout for FrameLayout {
    fn content_available(&self, available: Size) -> Size {
        Size::new(available.width(), self.height).unwrap_or(available)
    }

    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Size::new(available.width(), self.height)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        Ok(children.iter().map(|child| (child.id(), bounds)).collect())
    }
}

/// A list item of fixed height, optionally clickable like a `ListViewItem`.
struct Frame {
    name: String,
    theme: ThemeService,
    height: f32,
    style: FrameStyle,
    selected: Option<Box<dyn Fn() -> bool>>,
    press: Option<Box<dyn Fn()>>,
    /// The width at the right left to the item's own buttons.
    actions: f32,
    hovered: bool,
    pressed: bool,
    focused: bool,
    bounds: Rect,
}

impl Frame {
    fn new(name: impl Into<String>, theme: &ThemeService, height: f32) -> Self {
        Self {
            name: name.into(),
            theme: theme.clone(),
            height,
            style: FrameStyle::Plain,
            selected: None,
            press: None,
            actions: 0.,
            hovered: false,
            pressed: false,
            focused: false,
            bounds: Rect::default(),
        }
    }

    fn with_style(mut self, style: FrameStyle) -> Self {
        self.style = style;
        self
    }

    fn selected_when(mut self, selected: impl Fn() -> bool + 'static) -> Self {
        self.selected = Some(Box::new(selected));
        self
    }

    fn on_press(mut self, actions: f32, press: impl Fn() + 'static) -> Self {
        self.actions = actions;
        self.press = Some(Box::new(press));
        self
    }

    fn run(&self) -> bool {
        if let Some(press) = &self.press {
            press();
        }
        self.press.is_some()
    }
}

impl gaf::Control for Frame {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(FrameLayout {
            height: self.height,
        }))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Size::new(available.width(), self.height)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let palette = FluentPalette::of(&self.theme);
        let selected = self.selected.as_ref().is_some_and(|selected| selected());
        let hovered = self.hovered && self.press.is_some();
        match self.style {
            FrameStyle::Plain => {}
            FrameStyle::Card => {
                let stroke = if selected {
                    palette.accent
                } else {
                    palette.card_stroke
                };
                context.draw_surface(self.bounds, CornerRadii::all(8.), palette.card, stroke, 1.);
                if selected || hovered {
                    context.fill_rounded_rect(
                        self.bounds,
                        CornerRadii::all(8.),
                        palette.subtle_hover,
                    );
                }
            }
            FrameStyle::Line => {
                if selected || hovered {
                    context.fill_rect(self.bounds, palette.subtle_hover);
                }
                let origin = self.bounds.origin();
                context.fill_rect(
                    Rect::new(
                        Point::new(origin.x(), origin.y() + self.bounds.size().height() - 1.)?,
                        Size::new(self.bounds.size().width(), 1.)?,
                    )?,
                    palette.divider,
                );
            }
        }
        if self.focused && context.focus_visible() {
            context.draw_surface(
                self.bounds,
                CornerRadii::all(4.),
                Color::rgba(0, 0, 0, 0),
                palette.focus,
                2.,
            );
        }
        Ok(())
    }

    fn intercepts_pointer(&self, position: Point) -> bool {
        self.press.is_some()
            && self.bounds.contains(position)
            && position.x() < self.bounds.origin().x() + self.bounds.size().width() - self.actions
    }

    fn pointer_within_changed(&mut self, position: Option<Point>) -> bool {
        let hovered = position.is_some();
        mem::replace(&mut self.hovered, hovered) != hovered
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase != EventPhase::Target || self.press.is_none() {
            return Ok(false);
        }
        Ok(match event {
            InputEvent::PointerPressed(point) => {
                self.pressed = self.bounds.contains(*point);
                self.pressed
            }
            InputEvent::PointerMoved(_) => self.pressed,
            InputEvent::PointerReleased(point) if self.pressed => {
                self.pressed = false;
                if self.bounds.contains(*point) {
                    self.run();
                }
                true
            }
            InputEvent::PointerCancelled => mem::take(&mut self.pressed),
            InputEvent::Activate
            | InputEvent::ActivateAt(_)
            | InputEvent::Space { repeat: false } => self.run(),
            _ => false,
        })
    }

    fn focusable(&self) -> bool {
        self.press.is_some()
    }

    fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        let role = if self.press.is_some() {
            SemanticRole::Button
        } else {
            SemanticRole::Group
        };
        Some((role, &self.name))
    }

    fn semantic_actions(&self) -> &[SemanticAction] {
        if self.press.is_some() {
            &[SemanticAction::Activate]
        } else {
            &[]
        }
    }
}

const NOTICE_WIDTH: f32 = 360.;
const NOTICE_HEIGHT: f32 = 148.;
const NOTICE_GAP: f32 = 8.;

/// Stacks a notice's children in the middle of its bounds.
struct NoticeLayout;

impl PanelLayout for NoticeLayout {
    fn content_available(&self, available: Size) -> Size {
        Size::new(
            available.width().min(NOTICE_WIDTH - 32.),
            available.height(),
        )
        .unwrap_or(available)
    }

    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let total: f32 = children
            .iter()
            .map(|child| child.desired_size().height())
            .sum::<f32>()
            + NOTICE_GAP * children.len().saturating_sub(1) as f32;
        let mut y = bounds.origin().y() + ((bounds.size().height() - total) / 2.).max(0.);
        let mut result = BTreeMap::new();
        for child in children {
            let size = child.desired_size();
            let width = size.width().min(bounds.size().width());
            let x = bounds.origin().x() + (bounds.size().width() - width) / 2.;
            result.insert(
                child.id(),
                Rect::new(Point::new(x, y)?, Size::new(width, size.height())?)?,
            );
            y += size.height() + NOTICE_GAP;
        }
        Ok(result)
    }
}

/// A centered progress notice. A modal one dims the window and keeps all input,
/// like Prism's cleaning overlay, which cannot be dismissed.
struct Notice {
    theme: ThemeService,
    modal: bool,
    shown: Box<dyn Fn() -> bool>,
    bounds: Rect,
}

impl Notice {
    fn new(theme: &ThemeService, modal: bool, shown: impl Fn() -> bool + 'static) -> Self {
        Self {
            theme: theme.clone(),
            modal,
            shown: Box::new(shown),
            bounds: Rect::default(),
        }
    }
}

impl gaf::Control for Notice {
    fn is_visible(&self) -> bool {
        (self.shown)()
    }

    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(NoticeLayout))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        if !self.modal {
            return Ok(());
        }
        let palette = FluentPalette::of(&self.theme);
        let viewport = context.viewport_size();
        let window = Rect::new(Point::new(0., 0.)?, viewport)?;
        context.set_arrow_cursor_area(window);
        context.fill_rect(window, Color::rgba(0, 0, 0, 0x4D));
        let size = self.bounds.size();
        let width = NOTICE_WIDTH.min(size.width());
        let height = NOTICE_HEIGHT.min(size.height());
        let card = Rect::new(
            Point::new(
                self.bounds.origin().x() + (size.width() - width) / 2.,
                self.bounds.origin().y() + (size.height() - height) / 2.,
            )?,
            Size::new(width, height)?,
        )?;
        context.draw_surface(
            card,
            CornerRadii::all(8.),
            palette.base,
            palette.surface_stroke,
            1.,
        );
        Ok(())
    }

    fn is_modal_overlay(&self) -> bool {
        self.modal && (self.shown)()
    }

    fn focusable(&self) -> bool {
        self.is_modal_overlay()
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, "Progress"))
    }
}

fn notice_content(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    active: Signal<bool>,
    title: &'static str,
    message: impl Fn() -> String + 'static,
) -> Result<(), BindError> {
    ui.add(
        parent,
        Spinner::new_indeterminate(title, active.read_only())?.with_theme(theme.clone()),
    )?;
    ui.add(parent, Label::fixed(theme, title).size(16.).strong())?;
    ui.add(parent, Label::new(theme, message).size(13.).secondary())?;
    Ok(())
}

/// Reports how many insight cards fit side by side in its width.
struct ColumnProbe {
    columns: Signal<usize>,
    width: f32,
}

impl ColumnProbe {
    fn new(columns: Signal<usize>) -> Self {
        Self { columns, width: 0. }
    }
}

impl gaf::Control for ColumnProbe {
    fn measure(&self, _: Size) -> Result<Size, GafError> {
        Ok(Size::default())
    }

    fn arrange(&mut self, bounds: Rect) {
        self.width = bounds.size().width();
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let columns = if self.width >= TWO_COLUMNS_AT { 2 } else { 1 };
        if self.columns.set(columns) {
            context.request_animation_frame();
        }
        Ok(())
    }
}
