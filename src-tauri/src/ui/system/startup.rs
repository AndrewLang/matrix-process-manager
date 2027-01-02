//! The System theme's Startup Apps page: counts, filters, the app table and the
//! selected app's details with its command editor.

use super::{
    hint::hint,
    layout::{Panel, Track},
    ops_common,
    ops_table::{Cell, Column, Hit, OpsTable, Picture, Row, Text, Tone},
    side_pane::{self, side_pane, Side},
    widgets::{bi, fit, Action, Ink, Keep, Label},
};
use crate::{
    models::StartupApp,
    ui::{platform, view_models::StartupViewModel},
};
use gaf::{
    BindError, ButtonAppearance, ControlTreeBuilder, DescriptionList, FluentPalette, ScrollView,
    TextStyle, ThemeService, ToggleControl, View, ViewBuilder, ViewScope,
};
use std::{path::Path, rc::Rc};

const ASIDE_WIDTH: f32 = 300.;
const ASIDE_HEIGHT: f32 = 510.;
const EDITOR_HEIGHT: f32 = 120.;
const ASIDE_PANE: &str = "startup";

pub struct StartupPage;

impl View<StartupViewModel> for StartupPage {
    fn build(&self, view: &mut ViewBuilder<'_, StartupViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();

        let notice = ops_common::notices_height(&vm.error, None);
        let page = ui.container(
            &scope,
            Panel::adaptive_column("Startup Apps", move |_| {
                vec![
                    Track::Px(ops_common::STATS_HEIGHT),
                    Track::Px(notice()),
                    Track::Px(32.),
                    Track::Fill(1.),
                ]
            })
            .gap(12.)
            .padding_each([24., 0., 24., 16.]),
        )?;
        stats(ui, &page, &theme, &vm)?;
        ops_common::notices(ui, &page, &theme, &vm.error, None)?;
        filters(ui, &page, &theme, &vm)?;
        let pane = vm.app.clone();
        let body = ui.container(
            &page,
            Panel::adaptive_row("Startup list", move |_| {
                vec![
                    Track::Fill(1.),
                    Track::Px(side_pane::width(&pane, ASIDE_PANE, ASIDE_WIDTH)),
                ]
            })
            .gap(12.),
        )?;
        table_card(ui, &body, &theme, &vm)?;
        aside(ui, &body, &theme, &vm)?;
        Ok(())
    }
}

fn stats(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StartupViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row("Startup counts", vec![Track::Fill(1.); 4]).gap(8.),
    )?;
    let enabled = |vm: &StartupViewModel| {
        vm.apps
            .get()
            .iter()
            .filter(|app| app.status == "Enabled")
            .count()
    };
    let total = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Total Startup Apps",
        vec![(
            Ink::Primary,
            Box::new(move || total.apps.get().len().to_string()),
        )],
        || "All user and system startup entries".into(),
    )?;
    let on = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Enabled",
        vec![(Ink::Success, Box::new(move || enabled(&on).to_string()))],
        || "Will run at next sign-in".into(),
    )?;
    let off = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Disabled",
        vec![(
            Ink::Primary,
            Box::new(move || (off.apps.get().len() - enabled(&off)).to_string()),
        )],
        || "Disabled startup entries".into(),
    )?;
    let high = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Impact",
        vec![(
            Ink::Error,
            Box::new(move || {
                let apps = high.apps.get();
                apps.iter()
                    .filter(|app| app.impact == "High")
                    .count()
                    .to_string()
            }),
        )],
        || "High impact apps".into(),
    )?;
    Ok(())
}

fn filters(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StartupViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row(
            "Filters",
            vec![
                Track::Fill(1.),
                Track::Px(160.),
                Track::Px(130.),
                Track::Px(170.),
                Track::Px(104.),
                Track::Px(0.),
            ],
        )
        .gap(8.),
    )?;
    ui.add(
        &row,
        ops_common::text_box(
            theme,
            "Search startup apps",
            &vm.query,
            "Search startup apps...",
        ),
    )?;
    let (source, mut keep) =
        ops_common::choice(theme, "Source", &StartupViewModel::SOURCES, &vm.source)?;
    ui.add(
        &row,
        hint(theme, source.with_width(160.), "Filter by source"),
    )?;
    let (impact, impact_keep) =
        ops_common::choice(theme, "Impact", &StartupViewModel::IMPACTS, &vm.impact)?;
    ui.add(
        &row,
        hint(theme, impact.with_width(130.), "Filter by impact"),
    )?;
    keep.extend(impact_keep);
    let disabled = ToggleControl::toggle_switch("Show disabled", vm.show_disabled.clone())?
        .with_theme(theme.clone());
    ui.add(&row, hint(theme, disabled, "Include disabled apps"))?;
    let load = vm.clone();
    let reload = ops_common::button(theme, "Refresh", Action::new(move || load.load()))?
        .with_icon(bi("arrow-clockwise"));
    ui.add(&row, hint(theme, reload, "Reload startup apps"))?;
    ui.add(&row, Keep(keep))?;
    Ok(())
}

fn table_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StartupViewModel>,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::column("Startup apps", vec![Track::Fill(1.)])
            .padding(1.)
            .card(theme),
    )?;
    let rows = vm.clone();
    ui.add(
        &card,
        OpsTable::new(
            "Startup apps",
            theme.clone(),
            || {
                StartupViewModel::COLUMNS
                    .iter()
                    .map(|column| {
                        let shared = Column::shared(column.label, column.width, column.min);
                        if column.label == "Actions" {
                            shared.unsortable()
                        } else {
                            shared
                        }
                    })
                    .collect()
            },
            move || table_rows(&rows),
            || "No startup apps found.",
        )
        .with_state(vm.table.clone())
        .hinted(),
    )?;
    Ok(())
}

fn table_rows(vm: &Rc<StartupViewModel>) -> Vec<Row> {
    let apps = vm.apps.get();
    let selected = vm.selected_app().map(|app| app.name);
    let mut visible = vm.visible();
    vm.table.sort_by(&mut visible, |&index, column| {
        let app = &apps[index];
        [
            &app.name,
            &app.publisher,
            &app.status,
            &app.impact,
            &app.startup_type,
            &app.source,
        ]
        .get(column)
        .map_or_else(String::new, |value| (*value).clone())
    });
    visible
        .into_iter()
        .map(|index| {
            let app = &apps[index];
            let mut name = Text::new(app.name.clone());
            name.picture = Some(
                app.icon_data_url
                    .as_ref()
                    .and_then(|url| vm.monitor.icon(url))
                    .map_or(Picture::Glyph("window"), Picture::Image),
            );
            let muted = |value: &str| Cell::Text(Text::new(value).secondary());
            let status = if app.status == "Enabled" {
                Tone::Success
            } else {
                Tone::Neutral
            };
            let impact = match app.impact.as_str() {
                "High" => Tone::Error,
                "Medium" => Tone::Warning,
                _ => Tone::Success,
            };
            let model = vm.clone();
            let chosen = app.name.clone();
            let location = app.path.clone();
            Row {
                key: ops_common::id_of(&format!("{}\n{}\n{}", app.name, app.source, app.command)),
                selected: selected.as_ref() == Some(&app.name),
                selectable: true,
                hint: Some("Show details"),
                cells: vec![
                    Cell::Text(name),
                    muted(&app.publisher),
                    Cell::Badge(app.status.clone(), status),
                    Cell::Badge(app.impact.clone(), impact),
                    muted(&app.startup_type),
                    muted(&app.source),
                    Cell::Button("Open", "Open file location"),
                ],
                click: Box::new(move |hit| {
                    if matches!(hit, Hit::Part { column: 6, .. }) {
                        platform::reveal_path(Path::new(&location));
                    }
                    model.select(chosen.clone());
                }),
            }
        })
        .collect()
}

/// Whether the selected app's command can be changed.
fn editable(vm: &StartupViewModel) -> bool {
    vm.selected_app()
        .is_some_and(|app| app.value_name.is_some())
}

fn dirty(vm: &StartupViewModel) -> bool {
    vm.selected_app()
        .is_some_and(|app| vm.command.value() != app.command)
}

fn aside(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StartupViewModel>,
) -> Result<(), BindError> {
    let card = side_pane(
        ui,
        parent,
        theme,
        &vm.app,
        ASIDE_PANE,
        Side::Right,
        || "Details".into(),
        || true,
    )?;
    let width = ASIDE_WIDTH - 2.;
    let scroll = ops_common::scroll_area(ui, &card, theme, "Details", width, ASIDE_HEIGHT)?;
    let details = ui.container(
        &scroll,
        Panel::column(
            "Startup app",
            vec![
                Track::Px(20.),
                Track::Px(18.),
                Track::Px(144.),
                Track::Px(20.),
                Track::Px(EDITOR_HEIGHT),
                Track::Px(32.),
                Track::Px(32.),
                Track::Px(32.),
            ],
        )
        .gap(8.)
        .padding(12.),
    )?;
    let name = vm.clone();
    ui.add(
        &details,
        Label::new(theme, move || {
            name.selected_app()
                .map_or_else(|| "No app selected".into(), |app| app.name)
        })
        .strong(),
    )?;
    let publisher = vm.clone();
    ui.add(
        &details,
        Label::new(theme, move || {
            publisher
                .selected_app()
                .map(|app| app.publisher)
                .unwrap_or_default()
        })
        .size(12.)
        .secondary(),
    )?;
    let value = |pick: fn(StartupApp) -> String| {
        let vm = vm.clone();
        move || {
            let text = vm.selected_app().map_or_else(|| "-".into(), pick);
            fit(&text, 14., TextStyle::BODY, width - 120.).into_owned()
        }
    };
    ui.add(
        &details,
        DescriptionList::new(theme, "App properties")
            .live_row("Status", value(|app| app.status))
            .live_row("Impact", value(|app| app.impact))
            .live_row("Startup Type", value(|app| app.startup_type))
            .live_row("Source", value(|app| app.source)),
    )?;
    ui.add(&details, Label::fixed(theme, "Command").secondary())?;
    command_editor(ui, &details, theme, vm)?;
    command_buttons(ui, &details, theme, vm)?;

    let located = vm.clone();
    let has_location = vm.clone();
    let open_location = ops_common::button(
        theme,
        "Open File Location",
        Action::new(move || {
            if let Some(app) = located.selected_app() {
                platform::reveal_path(Path::new(&app.path));
            }
        })
        .enabled_when(move || {
            has_location
                .selected_app()
                .is_some_and(|app| !app.path.is_empty())
        }),
    )?
    .with_icon(bi("folder2-open"));
    ui.add(
        &details,
        hint(theme, open_location, "Show the program file in its folder"),
    )?;
    // Prism shows Disable, which it cannot do yet.
    let disable = ops_common::button(theme, "Disable", Action::new(|| {}).enabled_when(|| false))?;
    ui.add(
        &details,
        hint(
            theme,
            disable,
            "Disabling startup apps is not supported yet",
        ),
    )?;
    Ok(())
}

/// A wrapping, scrolling field for the startup command, read-only for apps
/// whose command cannot be saved.
fn command_editor(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StartupViewModel>,
) -> Result<(), BindError> {
    let holder = ui.container(parent, Panel::column("Command", vec![Track::Fill(1.)]))?;
    for read_only in [false, true] {
        let shown = vm.clone();
        let panel = ui.container(
            &holder,
            Panel::column("Command", vec![Track::Fill(1.)])
                .visible_when(move || editable(&shown) != read_only),
        )?;
        let colors = theme.clone();
        let scroll = ui.container(
            &panel,
            ScrollView::filling("Command").with_overlay_scroll_bar(move || {
                let palette = FluentPalette::of(&colors);
                (palette.card, palette.control_strong_fill)
            }),
        )?;
        ui.add(
            &scroll,
            ops_common::text_box(theme, "Command", &vm.command, "")
                .with_accepts_return(true)
                .with_text_wrapping()
                .with_read_only(read_only),
        )?;
    }
    Ok(())
}

fn command_buttons(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<StartupViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row(
            "Command changes",
            vec![
                Track::Px(88.),
                Track::Fill(1.),
                Track::Px(24.),
                Track::Px(88.),
            ],
        )
        .gap(8.),
    )?;
    let revert = vm.clone();
    let can_revert = vm.clone();
    let revert_button = ops_common::button(
        theme,
        "Revert",
        Action::new(move || revert.revert())
            .enabled_when(move || dirty(&can_revert) && !can_revert.saving.get()),
    )?;
    ui.add(&row, hint(theme, revert_button, "Undo the command changes"))?;
    ui.add(&row, Panel::row("Spacer", Vec::new()))?;
    ui.add(&row, ops_common::spinner(theme, "Saving", &vm.saving)?)?;
    let save = vm.clone();
    let can_save = vm.clone();
    let save_button = ops_common::button(
        theme,
        "Save",
        Action::new(move || save.save()).enabled_when(move || {
            editable(&can_save) && dirty(&can_save) && !can_save.saving.get()
        }),
    )?
    .with_appearance(ButtonAppearance::Accent);
    ui.add(
        &row,
        hint(theme, save_button, "Save the new startup command"),
    )?;
    Ok(())
}
