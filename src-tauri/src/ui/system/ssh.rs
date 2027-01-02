//! The System theme's SSH Keys page: key counts, the key table, and key
//! generation beside the selected key's details.

use super::{
    hint::{hint, hint_items, table_hint},
    layout::{Panel, Track},
    ops_common::{self, id_of},
    side_pane::{self, side_pane, Side},
    widgets::{bi, fit, Action, Ink, Keep, Label},
};
use crate::ui::{platform, view_models::SshViewModel, views::common::locale_time};
use gaf::{
    BindError, ButtonAppearance, ControlTreeBuilder, DescriptionList, Signal, TableCell,
    TableColumn, TableColumnWidth, TableRow, TableSortCycle, TableSortDirection, TableView,
    TextStyle, ThemeService, View, ViewBuilder, ViewScope,
};
use std::{any::Any, path::Path, rc::Rc};

const KEY_TYPES: [&str; 2] = ["ed25519", "rsa 4096"];
const COLUMNS: [(&str, TableColumnWidth); 5] = [
    ("Name", TableColumnWidth::Fixed(150.)),
    ("Type", TableColumnWidth::Fixed(80.)),
    ("Comment", TableColumnWidth::Star(90.)),
    ("Fingerprint", TableColumnWidth::Star(160.)),
    ("Status", TableColumnWidth::Fixed(88.)),
];
const ASIDE_WIDTH: f32 = 360.;
const ASIDE_PANE: &str = "ssh";
const ASIDE_HEIGHT: f32 = 610.;
const DETAILS_HEIGHT: f32 = 278.;

pub struct SshPage;

impl View<SshViewModel> for SshPage {
    fn build(&self, view: &mut ViewBuilder<'_, SshViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();

        let notice = ops_common::notices_height(&vm.error, Some(&vm.app.message));
        let page = ui.container(
            &scope,
            Panel::adaptive_column("SSH Keys", move |_| {
                vec![
                    Track::Px(ops_common::STATS_HEIGHT),
                    Track::Px(notice()),
                    Track::Fill(1.),
                ]
            })
            .gap(12.)
            .padding_each([24., 0., 24., 16.]),
        )?;
        stats(ui, &page, &theme, &vm)?;
        ops_common::notices(ui, &page, &theme, &vm.error, Some(&vm.app.message))?;
        let pane = vm.app.clone();
        let body = ui.container(
            &page,
            Panel::adaptive_row("Keys", move |_| {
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
    vm: &Rc<SshViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row("Key counts", vec![Track::Fill(1.); 3]).gap(8.),
    )?;
    let pairs = |vm: &SshViewModel| {
        vm.keys
            .get()
            .iter()
            .filter(|key| key.has_private_key)
            .count()
    };
    let all = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Public Keys",
        vec![(
            Ink::Primary,
            Box::new(move || all.keys.get().len().to_string()),
        )],
        || "From your .ssh folder".into(),
    )?;
    let paired = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Private Pairs",
        vec![(Ink::Success, Box::new(move || pairs(&paired).to_string()))],
        || "Public and private key present".into(),
    )?;
    let public = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Public Only",
        vec![(
            Ink::Primary,
            Box::new(move || (public.keys.get().len() - pairs(&public)).to_string()),
        )],
        || "Missing private key beside .pub".into(),
    )?;
    Ok(())
}

fn table_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SshViewModel>,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::column(
            "Key list",
            vec![Track::Px(56.), Track::Fill(1.), Track::Px(0.)],
        )
        .padding(1.)
        .card(theme),
    )?;
    let toolbar = ui.container(
        &card,
        Panel::row(
            "Key commands",
            vec![Track::Fill(1.), Track::Px(24.), Track::Px(104.)],
        )
        .gap(8.)
        .padding(12.),
    )?;
    ui.add(&toolbar, Label::fixed(theme, "Key List").strong())?;
    ui.add(
        &toolbar,
        ops_common::spinner(theme, "Loading", &vm.loading)?,
    )?;
    let load = vm.clone();
    let idle = vm.clone();
    let reload = ops_common::button(
        theme,
        "Refresh",
        Action::new(move || load.load()).enabled_when(move || !idle.loading.get()),
    )?
    .with_icon(bi("arrow-clockwise"));
    ui.add(&toolbar, hint(theme, reload, "Reload SSH keys"))?;

    let holder = ui.container(&card, Panel::column("Keys", vec![Track::Fill(1.)]))?;
    let waiting = |vm: &SshViewModel| vm.loading.get() && vm.grid.rows.get().is_empty();
    let shown = vm.clone();
    let table = ui.container(
        &holder,
        Panel::column("Key table", vec![Track::Fill(1.)]).visible_when(move || !waiting(&shown)),
    )?;
    let keep = key_table(ui, &table, theme, vm)?;
    let shown = vm.clone();
    ops_common::loading(
        ui,
        &holder,
        theme,
        "Loading SSH keys...",
        &vm.loading,
        move || waiting(&shown),
    )?;
    ui.add(&card, Keep(keep))?;
    Ok(())
}

fn key_table(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SshViewModel>,
) -> Result<Vec<Box<dyn Any>>, BindError> {
    let current = vm.grid.selected.get();
    let selection = Signal::new((!current.is_empty()).then(|| id_of(&current)));
    let model = vm.clone();
    let from_table = selection.subscribe(move |key| {
        let Some(key) = key else {
            return;
        };
        let rows = model.grid.rows.get();
        if let Some(row) = rows.iter().find(|row| id_of(&row.key) == key) {
            if row.key != model.grid.selected.get() {
                model.select(row.key.clone());
            }
        }
    });
    let to_table = selection.clone();
    let from_model = vm.grid.selected.subscribe(move |name: String| {
        to_table.set((!name.is_empty()).then(|| id_of(&name)));
    });

    let columns = COLUMNS
        .iter()
        .map(|&(header, width)| {
            TableColumn::new(header, width)
                .read_only()
                .with_sort_cycle(TableSortCycle::AscendingDescendingNone)
        })
        .collect();
    let rows = vm.clone();
    let sorter = vm.clone();
    let mut table = TableView::new("SSH keys", columns, move || {
        rows.grid
            .rows
            .get()
            .iter()
            .map(|row| {
                TableRow::new(
                    id_of(&row.key),
                    row.cells.iter().cloned().map(TableCell::Text).collect(),
                )
            })
            .collect()
    })?
    .with_theme(theme.clone())
    .with_selection(selection, || true)
    .with_empty_glyph(bi("key"))
    .with_empty_text("No public SSH keys found.")
    .with_sorted_handler(move |sorted| {
        let sort = sorted.and_then(|(header, direction)| {
            let column = COLUMNS.iter().position(|(name, _)| *name == header)?;
            Some((column, direction == TableSortDirection::Descending))
        });
        // Shared with the Prism grid, which shows the rows as stored.
        sorter.grid.sort.set(sort);
        let rows = sorter.grid.rows.get().to_vec();
        sorter.grid.set_rows(rows);
        Ok(())
    });
    if let Some((column, descending)) = vm.grid.sort.get() {
        table = table.with_initial_sort(
            column,
            if descending {
                TableSortDirection::Descending
            } else {
                TableSortDirection::Ascending
            },
        );
    }
    ui.add(parent, hint_items(theme, table, table_hint))?;
    Ok(vec![Box::new(from_table), Box::new(from_model)])
}

fn aside(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SshViewModel>,
) -> Result<(), BindError> {
    let card = side_pane(
        ui,
        parent,
        theme,
        &vm.app,
        ASIDE_PANE,
        Side::Right,
        || "Key tools".into(),
        || true,
    )?;
    let width = ASIDE_WIDTH - 2.;
    let scroll = ops_common::scroll_area(ui, &card, theme, "Key tools", width, ASIDE_HEIGHT)?;
    let form = ui.container(
        &scroll,
        Panel::column(
            "Generate Key",
            vec![
                Track::Px(20.),
                Track::Px(60.),
                Track::Px(60.),
                Track::Px(60.),
                Track::Px(32.),
                Track::Px(DETAILS_HEIGHT),
                Track::Px(0.),
            ],
        )
        .gap(12.)
        .padding(12.),
    )?;
    ui.add(&form, Label::fixed(theme, "Generate Key").strong())?;
    ui.add(
        &form,
        ops_common::text_box(theme, "File name", &vm.file_name, "").with_header("File name"),
    )?;
    let (key_type, keep) = ops_common::choice(theme, "Key type", &KEY_TYPES, &vm.key_type)?;
    let key_type = key_type.with_header("Key type").with_width(width - 24.);
    ui.add(&form, hint(theme, key_type, "Choose the key algorithm"))?;
    ui.add(
        &form,
        ops_common::text_box(theme, "Comment", &vm.comment, "").with_header("Comment"),
    )?;
    let commands = ui.container(
        &form,
        Panel::row("Generate", vec![Track::Fill(1.), Track::Px(24.)]).gap(8.),
    )?;
    let generate = vm.clone();
    let idle = vm.clone();
    let create = ops_common::button(
        theme,
        "Generate key",
        Action::new(move || generate.generate()).enabled_when(move || !idle.generating.get()),
    )?
    .with_icon(bi("plus-lg"))
    .with_appearance(ButtonAppearance::Accent);
    ui.add(
        &commands,
        hint(theme, create, "Create a new key pair in your .ssh folder"),
    )?;
    ui.add(
        &commands,
        ops_common::spinner(theme, "Generating", &vm.generating)?,
    )?;

    let selected = ui.container(&form, Panel::column("Selected Key", vec![Track::Fill(1.)]))?;
    let shown = vm.clone();
    let empty = ui.container(
        &selected,
        Panel::column("No key", vec![Track::Px(80.)])
            .visible_when(move || shown.selected_key().is_none()),
    )?;
    ui.add(
        &empty,
        Label::fixed(theme, "Select or generate a key.").secondary(),
    )?;
    details(ui, &selected, theme, vm, width - 24.)?;
    ui.add(&form, Keep(keep))?;
    Ok(())
}

fn details(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SshViewModel>,
    width: f32,
) -> Result<(), BindError> {
    let shown = vm.clone();
    let panel = ui.container(
        parent,
        Panel::column(
            "Key details",
            vec![
                Track::Px(20.),
                Track::Px(18.),
                Track::Px(144.),
                Track::Px(32.),
                Track::Px(32.),
            ],
        )
        .gap(8.)
        .visible_when(move || shown.selected_key().is_some()),
    )?;
    let name = vm.clone();
    ui.add(
        &panel,
        Label::new(theme, move || {
            name.selected_key().map(|key| key.name).unwrap_or_default()
        })
        .strong(),
    )?;
    let modified = vm.clone();
    ui.add(
        &panel,
        Label::new(theme, move || {
            let modified = modified
                .selected_key()
                .and_then(|key| key.modified_at)
                .and_then(|value| value.parse::<u64>().ok())
                .filter(|value| *value > 0)
                .map_or_else(|| "Unknown".into(), |value| locale_time(value, true));
            format!("Modified {modified}")
        })
        .size(12.)
        .secondary(),
    )?;
    // The list draws values whole, so shorten them to the room after the term.
    let value = |pick: fn(crate::models::SshKeyInfo) -> String| {
        let vm = vm.clone();
        move || {
            let text = vm.selected_key().map(pick).unwrap_or_default();
            fit(&text, 14., TextStyle::BODY, width - 80.).into_owned()
        }
    };
    ui.add(
        &panel,
        DescriptionList::new(theme, "Key properties")
            .live_row("Type", value(|key| key.key_type))
            .live_row(
                "Comment",
                value(|key| key.comment.unwrap_or_else(|| "-".into())),
            )
            .live_row("Public", value(|key| key.public_key_path))
            .live_row(
                "Private",
                value(|key| key.private_key_path.unwrap_or_else(|| "Unavailable".into())),
            ),
    )?;
    let copy = vm.clone();
    let copy_button = ops_common::button(
        theme,
        "Copy public key",
        Action::new(move || {
            if let Some(key) = copy.selected_key() {
                copy.copy_public_key(&key.public_key);
            }
        }),
    )?
    .with_icon(bi("copy"));
    ui.add(
        &panel,
        hint(theme, copy_button, "Copy the public key to the clipboard"),
    )?;
    let located = vm.clone();
    let open_button = ops_common::button(
        theme,
        "Open key location",
        Action::new(move || {
            if let Some(key) = located.selected_key() {
                let location = key.private_key_path.unwrap_or(key.public_key_path);
                platform::reveal_path(Path::new(&location));
            }
        }),
    )?
    .with_icon(bi("folder2-open"));
    ui.add(
        &panel,
        hint(theme, open_button, "Show the key file in its folder"),
    )?;
    Ok(())
}
