//! The System theme's Docker page: engine counts, the Containers, Images,
//! Registry and Remote tabs, container logs and the selection's actions.

use super::{
    hint::{hint, hint_items},
    layout::{Panel, Track},
    ops_common::{self, binding, id_of},
    ops_table::{ActionButton, Cell, Column, Hit, OpsTable, Row, Text},
    side_pane::{self, side_pane, Side},
    widgets::{bi, fit, Action, Ink, Keep, Label},
};
use crate::{
    models::{DockerContainer, DockerDashboard, DockerImage, DockerRegistryImage},
    ui::{
        platform,
        view_models::{Confirm, DockerViewModel},
    },
};
use gaf::{
    BindError, Button, ButtonAppearance, ControlTreeBuilder, DescriptionList, EmptyState, GafError,
    PasswordBox, SelectorBar, SelectorBarItem, Signal, StableId, TerminalBuffer, TerminalView,
    TextBox, TextStyle, ThemeService, ToggleControl, ToolTip, View, ViewBuilder, ViewScope,
};
use std::{any::Any, rc::Rc};

const TABS: [&str; 4] = ["Containers", "Images", "Registry", "Remote"];
const ASIDE_WIDTH: f32 = 320.;
const ASIDE_HEIGHT: f32 = 510.;
const ASIDE_PANE: &str = "docker";
/// The width of the values in the aside's lists.
const VALUE_WIDTH: f32 = 220.;

type Subscriptions = Vec<Box<dyn Any>>;

pub struct DockerPage;

impl View<DockerViewModel> for DockerPage {
    fn build(&self, view: &mut ViewBuilder<'_, DockerViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();

        let notice = ops_common::notices_height(&vm.error, Some(&vm.app.message));
        let page = ui.container(
            &scope,
            Panel::adaptive_column("Docker", move |_| {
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
            Panel::adaptive_row("Docker resources", move |_| {
                vec![
                    Track::Fill(1.),
                    Track::Px(side_pane::width(&pane, ASIDE_PANE, ASIDE_WIDTH)),
                ]
            })
            .gap(12.),
        )?;
        resources(ui, &body, &theme, &vm)?;
        aside(ui, &body, &theme, &vm)?;
        Ok(())
    }
}

fn counts(dashboard: Option<&DockerDashboard>) -> (usize, usize, usize) {
    dashboard.map_or((0, 0, 0), |d| {
        let running = d.containers.iter().filter(|c| c.running).count();
        (d.containers.len(), running, d.images.len())
    })
}

fn stats(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row("Docker status", vec![Track::Fill(1.); 4]).gap(8.),
    )?;
    let running = |vm: &DockerViewModel| vm.dashboard.get().is_some_and(|d| d.running);
    let up = vm.clone();
    let down = vm.clone();
    let server = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Engine",
        vec![
            (
                Ink::Success,
                Box::new(move || if running(&up) { "Running" } else { "" }.into()),
            ),
            (
                Ink::Error,
                Box::new(move || if running(&down) { "" } else { "Offline" }.into()),
            ),
        ],
        move || {
            server
                .dashboard
                .get()
                .and_then(|d| {
                    d.server_version
                        .as_ref()
                        .map(|v| format!("Server {v}"))
                        .or_else(|| d.version.clone())
                })
                .unwrap_or_else(|| "Docker CLI".into())
        },
    )?;
    let containers = vm.clone();
    let states = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Containers",
        vec![(
            Ink::Primary,
            Box::new(move || counts(containers.dashboard.get().as_deref()).0.to_string()),
        )],
        move || {
            let (total, running, _) = counts(states.dashboard.get().as_deref());
            format!("{running} running, {} stopped", total - running)
        },
    )?;
    let images = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Images",
        vec![(
            Ink::Accent,
            Box::new(move || counts(images.dashboard.get().as_deref()).2.to_string()),
        )],
        || "Local image cache".into(),
    )?;
    let installed = vm.clone();
    let version = vm.clone();
    ops_common::stat_card(
        ui,
        &row,
        theme,
        "Docker CLI",
        vec![(
            Ink::Primary,
            Box::new(move || {
                if installed.dashboard.get().is_some_and(|d| d.installed) {
                    "Installed"
                } else {
                    "Missing"
                }
                .into()
            }),
        )],
        move || {
            version
                .dashboard
                .get()
                .and_then(|d| d.version.clone())
                .unwrap_or_else(|| "Not detected".into())
        },
    )?;
    Ok(())
}

/// Whether the last load found no Docker CLI where it looked.
fn not_installed(vm: &DockerViewModel) -> bool {
    vm.dashboard.get().is_some_and(|d| !d.installed)
}

/// Whether the containers of this machine or the remote host are listed.
fn lists_containers(vm: &DockerViewModel) -> bool {
    let tab = vm.tab.get();
    tab == 0 || (tab == 3 && vm.host.get().is_some())
}

fn resources(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let logs_shown = |vm: &DockerViewModel| vm.logs.get().is_some() && lists_containers(vm);
    let sized = vm.clone();
    let card = ui.container(
        parent,
        Panel::adaptive_column("Resources", move |height| {
            let controls = match sized.tab.get() {
                0 | 1 => 56.,
                2 => 96.,
                _ => 84.,
            };
            let mut tracks = vec![Track::Px(48.), Track::Px(controls), Track::Fill(1.)];
            if logs_shown(&sized) {
                tracks.push(Track::Px((height * 0.4).clamp(168., 320.)));
            }
            tracks.push(Track::Px(0.));
            tracks
        })
        .padding(1.)
        .card(theme),
    )?;
    let mut keep = Subscriptions::new();
    tab_bar(ui, &card, theme, vm, &mut keep)?;
    controls(ui, &card, theme, vm)?;
    content(ui, &card, theme, vm)?;
    logs(ui, &card, theme, vm, &mut keep, logs_shown)?;
    ui.add(&card, Keep(keep))?;
    Ok(())
}

fn tab_bar(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
    keep: &mut Subscriptions,
) -> Result<(), BindError> {
    let listing = vm.clone();
    let row = ui.container(
        parent,
        Panel::adaptive_row("Docker commands", move |_| {
            let mut tracks = vec![Track::Fill(1.), Track::Px(24.)];
            if lists_containers(&listing) {
                tracks.extend([Track::Px(32.), Track::Px(32.)]);
            }
            tracks.push(Track::Px(104.));
            tracks
        })
        .gap(8.)
        .padding_each([0., 0., 12., 0.]),
    )?;
    let key = |index: usize| StableId::new(index as u64 + 1);
    let selected = Signal::new(key(vm.tab.get()));
    let model = vm.clone();
    keep.push(Box::new(selected.subscribe(move |selected: StableId| {
        model.tab.set(selected.get().saturating_sub(1) as usize);
    })));
    let bar = selected.clone();
    keep.push(Box::new(vm.tab.subscribe(move |tab| {
        bar.set(key(tab));
    })));
    let items = TABS
        .iter()
        .enumerate()
        .map(|(index, title)| SelectorBarItem::new(key(index), *title, key(index)))
        .collect::<Result<Vec<_>, _>>()?;
    let tabs = SelectorBar::new("Docker resources", items, selected)?.with_theme(theme.clone());
    ui.add(
        &row,
        hint_items(theme, tabs, |item| {
            Some(match item.name() {
                "Remote" => "Connect to a remote Docker host".into(),
                name => format!("Show {}", name.to_lowercase()),
            })
        }),
    )?;
    ui.add(&row, ops_common::spinner(theme, "Loading", &vm.loading)?)?;
    for (label, icon, collapse) in [
        ("Expand all", "arrows-expand", false),
        ("Collapse all", "arrows-collapse", true),
    ] {
        let listing = vm.clone();
        let slot = ui.container(
            &row,
            Panel::column(label, vec![Track::Fill(1.)])
                .padding_each([0., 8., 0., 8.])
                .visible_when(move || lists_containers(&listing)),
        )?;
        let model = vm.clone();
        let run = Action::new(move || {
            if collapse {
                model.collapse_all();
            } else {
                model.expand_all();
            }
        });
        let button = Button::icon_only(label, bi(icon), run)?
            .with_appearance(ButtonAppearance::Subtle)
            .with_theme(theme.clone(), None);
        ui.add(
            &slot,
            ToolTip::around(button, Signal::new(label.to_owned()).read_only())?
                .with_theme(theme.clone()),
        )?;
    }
    let refresh = ui.container(
        &row,
        Panel::column("Refresh", vec![Track::Fill(1.)]).padding_each([0., 8., 0., 8.]),
    )?;
    let load = vm.clone();
    let idle = vm.clone();
    let reload = ops_common::button(
        theme,
        "Refresh",
        Action::new(move || load.load()).enabled_when(move || !idle.loading.get()),
    )?
    .with_icon(bi("arrow-clockwise"));
    ui.add(
        &refresh,
        hint(theme, reload, "Reload containers and images"),
    )?;
    Ok(())
}

/// The controls of one tab, shown while it is selected.
fn tab_panel(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    vm: &Rc<DockerViewModel>,
    tab: usize,
    panel: Panel,
) -> Result<ViewScope, BindError> {
    let vm = vm.clone();
    ui.container(
        parent,
        panel
            .padding(12.)
            .gap(8.)
            .visible_when(move || vm.tab.get() == tab),
    )
}

fn controls(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let holder = ui.container(parent, Panel::column("Options", vec![Track::Fill(1.)]))?;

    let containers = tab_panel(
        ui,
        &holder,
        vm,
        0,
        Panel::row(
            "Container filters",
            vec![Track::Fill(1.), Track::Px(280.), Track::Px(64.)],
        ),
    )?;
    ui.add(
        &containers,
        ops_common::text_box(theme, "Search containers", &vm.filter, "Search"),
    )?;
    let running_only =
        ToggleControl::toggle_switch("Only show running containers", vm.only_running.clone())?
            .with_theme(theme.clone());
    ui.add(
        &containers,
        hint(theme, running_only, "Hide stopped containers"),
    )?;
    let counted = vm.clone();
    ui.add(
        &containers,
        Label::new(theme, move || {
            let dashboard = counted.dashboard.get();
            let containers = dashboard
                .as_ref()
                .map_or(&[][..], |d| d.containers.as_slice());
            let shown = visible_containers(&counted, containers).len();
            format!("{shown} / {}", containers.len())
        })
        .secondary()
        .align_right(),
    )?;

    let images = tab_panel(
        ui,
        &holder,
        vm,
        1,
        Panel::row("Image filters", vec![Track::Fill(1.)]),
    )?;
    ui.add(
        &images,
        ops_common::text_box(
            theme,
            "Filter images",
            &vm.image_filter,
            "Filter by repository, tag, image id, size...",
        ),
    )?;

    let registry = tab_panel(
        ui,
        &holder,
        vm,
        2,
        Panel::column("Registry", vec![Track::Px(32.), Track::Px(32.)]),
    )?;
    let login = ui.container(
        &registry,
        Panel::row(
            "Registry sign-in",
            vec![
                Track::Fill(1.),
                Track::Px(110.),
                Track::Px(130.),
                Track::Px(24.),
                Track::Px(64.),
            ],
        )
        .gap(8.),
    )?;
    let listing = vm.clone();
    let list = Action::new(move || listing.list_registry());
    ui.add(
        &login,
        ops_common::text_box(
            theme,
            "Registry URL",
            &vm.registry_url,
            "https://registry.example.com",
        )
        .with_submit_command(list.clone()),
    )?;
    ui.add(
        &login,
        ops_common::text_box(theme, "Username", &vm.registry_user, "Username")
            .with_submit_command(list.clone()),
    )?;
    ui.add(
        &login,
        PasswordBox::new("Password or token", binding(&vm.registry_password))
            .with_placeholder("Password or token")
            .with_width(130.)
            .with_theme(theme.clone(), None),
    )?;
    ui.add(
        &login,
        ops_common::spinner(theme, "Loading registry", &vm.registry_loading)?,
    )?;
    let idle = vm.clone();
    let list_button = ops_common::button(
        theme,
        "List",
        list.enabled_when(move || !idle.registry_loading.get()),
    )?;
    ui.add(
        &login,
        hint(theme, list_button, "List the images in this registry"),
    )?;
    let found = ui.container(
        &registry,
        Panel::row("Registry filters", vec![Track::Fill(1.), Track::Px(80.)]).gap(8.),
    )?;
    ui.add(
        &found,
        ops_common::text_box(
            theme,
            "Filter registry",
            &vm.registry_filter,
            "Filter by repository or tag...",
        ),
    )?;
    let listed = vm.clone();
    ui.add(
        &found,
        Label::new(theme, move || {
            format!("{} images", listed.registry_images.get().len())
        })
        .secondary()
        .align_right(),
    )?;

    let remote = tab_panel(
        ui,
        &holder,
        vm,
        3,
        Panel::column("Remote", vec![Track::Px(20.), Track::Px(32.)]),
    )?;
    let current = vm.clone();
    ui.add(
        &remote,
        Label::new(theme, move || match current.host.get() {
            Some(host) => format!("Current command: ssh {host} docker ps"),
            None => "Current command: Enter a remote target".into(),
        })
        .size(12.)
        .secondary(),
    )?;
    let target = ui.container(
        &remote,
        Panel::row(
            "Remote target",
            vec![Track::Fill(1.), Track::Px(24.), Track::Px(96.)],
        )
        .gap(8.),
    )?;
    let connecting = vm.clone();
    let connect = Action::new(move || connecting.connect_host());
    ui.add(
        &target,
        TextBox::new("SSH target", binding(&vm.host_input))
            .with_placeholder("Enter SSH target or IP, e.g. andy@192.168.7.175")
            .with_stretch()
            .with_submit_command(connect.clone())
            .with_theme(theme.clone(), None),
    )?;
    ui.add(
        &target,
        ops_common::spinner(theme, "Connecting", &vm.loading)?,
    )?;
    let idle = vm.clone();
    let connect_button = ops_common::button(
        theme,
        "Connect",
        connect.enabled_when(move || !idle.loading.get()),
    )?;
    ui.add(
        &target,
        hint(theme, connect_button, "List containers on the SSH host"),
    )?;
    Ok(())
}

fn content(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    // Only one of these is visible at a time.
    let holder = ui.container(parent, Panel::column("Content", vec![Track::Fill(1.)]))?;
    let slot =
        |ui: &mut ControlTreeBuilder, name: &'static str, shown: fn(&DockerViewModel) -> bool| {
            let vm = vm.clone();
            ui.container(
                &holder,
                Panel::column(name, vec![Track::Fill(1.)]).visible_when(move || shown(&vm)),
            )
        };

    let containers = slot(ui, "Containers", |vm| {
        lists_containers(vm) && !not_installed(vm)
    })?;
    container_table(ui, &containers, theme, vm)?;

    let images = slot(ui, "Images", |vm| vm.tab.get() == 1 && !not_installed(vm))?;
    image_table(ui, &images, theme, vm)?;

    let registry = slot(ui, "Registry images", |vm| vm.tab.get() == 2)?;
    registry_table(ui, &registry, theme, vm)?;

    let remote = slot(ui, "Remote Docker", |vm| {
        vm.tab.get() == 3 && vm.host.get().is_none()
    })?;
    ui.add(
        &remote,
        EmptyState::new(theme, bi("hdd-network"), "Remote Docker Target")
            .with_message("Enter an SSH target above to list containers on a remote host."),
    )?;

    let missing = slot(ui, "Docker missing", |vm| {
        not_installed(vm) && vm.host.get().is_none() && vm.tab.get() < 2
    })?;
    let missing_remote = slot(ui, "Remote Docker missing", |vm| {
        not_installed(vm) && vm.host.get().is_some() && vm.tab.get() != 2
    })?;
    for (panel, title, message) in [
        (
            missing,
            "Docker is not installed",
            "Docker CLI is not installed.",
        ),
        (
            missing_remote,
            "Remote Docker unavailable",
            "SSH or remote Docker CLI is not available.",
        ),
    ] {
        let load = vm.clone();
        let empty = EmptyState::new(theme, bi("box-seam"), title)
            .with_message(message)
            .with_action("Refresh", Action::new(move || load.load()));
        ui.add(&panel, hint(theme, empty, "Check for Docker again"))?;
    }
    Ok(())
}

/// The containers passing the search and the running switch.
fn visible_containers(vm: &DockerViewModel, containers: &[DockerContainer]) -> Vec<usize> {
    let filter = vm.filter.value().trim().to_lowercase();
    let only_running = vm.only_running.get();
    containers
        .iter()
        .enumerate()
        .filter(|(_, c)| !only_running || c.running)
        .filter(|(_, c)| {
            filter.is_empty()
                || [&c.name, &c.id, &c.image, &c.ports, &c.state, &c.status]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&filter))
                || c.parent_name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&filter)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Published ports, with the local URL of each TCP one.
fn port_links(ports: &str) -> Vec<(String, Option<String>)> {
    ports
        .split(',')
        .map(str::trim)
        .filter(|entry| {
            !entry.is_empty() && !entry.starts_with(":::") && !entry.starts_with("[::]")
        })
        .map(|entry| {
            let url = entry.split("->").next().and_then(|host| {
                (entry.contains("->") && entry.ends_with("/tcp"))
                    .then(|| host.rsplit(':').next())
                    .flatten()
                    .filter(|port| port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty())
                    .map(|port| format!("http://localhost:{port}"))
            });
            (entry.to_string(), url)
        })
        .collect()
}

fn actions(running: bool, acting: bool, all: bool) -> Cell {
    let (start, restart) = if all {
        ("Start all", "Restart all")
    } else {
        ("Start", "Restart")
    };
    Cell::Actions(vec![
        ActionButton {
            glyph: "play-fill",
            label: start,
            enabled: !running && !acting,
        },
        ActionButton {
            glyph: "arrow-clockwise",
            label: restart,
            enabled: running && !acting,
        },
    ])
}

/// Runs the start or restart button of a row.
fn run_row_action(vm: &Rc<DockerViewModel>, ids: &[String], part: usize) {
    let action = if part == 0 { "start" } else { "restart" };
    vm.container_action(ids.to_vec(), action);
}

fn group_row(vm: &Rc<DockerViewModel>, name: &str, members: &[&DockerContainer]) -> Row {
    let ids: Vec<String> = members.iter().map(|c| c.id.clone()).collect();
    let running = members.iter().any(|c| c.running);
    let checked = {
        let checked = vm.checked.get();
        ids.iter().all(|id| checked.contains(id))
    };
    let mut title = Text::new(name);
    title.strong = true;
    let model = vm.clone();
    let key = name.to_owned();
    Row {
        key: id_of(&format!("group\n{name}")),
        selected: false,
        selectable: false,
        hint: Some(if vm.collapsed.get().contains(name) {
            "Expand"
        } else {
            "Collapse"
        }),
        cells: vec![
            Cell::Check(checked),
            Cell::Chevron(!vm.collapsed.get().contains(name)),
            Cell::Dot(running),
            Cell::Text(title),
            Cell::Text(Text::new("-").secondary()),
            Cell::Empty,
            Cell::Empty,
            actions(running, vm.acting.get(), true),
        ],
        click: Box::new(move |hit| match hit {
            Hit::Part { column: 0, .. } => model.set_checked(&ids, !checked),
            Hit::Part { column: 7, part } => run_row_action(&model, &ids, part),
            _ => model.toggle_group(&key),
        }),
    }
}

fn container_row(vm: &Rc<DockerViewModel>, container: &DockerContainer, child: bool) -> Row {
    let id = container.id.clone();
    let checked = vm.checked.get().contains(&id);
    let mut name = Text::new(container.name.clone());
    name.link = Some("Show logs");
    name.indent = if child { 20. } else { 0. };
    name.tag = container.service_name.clone();
    let links = port_links(&container.ports);
    let lines = links
        .iter()
        .map(|(label, url)| (label.clone(), url.is_some()))
        .collect();
    let model = vm.clone();
    let log_name = container.name.clone();
    Row {
        key: id_of(&id),
        selected: vm.selected_container.get().as_ref() == Some(&id),
        selectable: true,
        hint: Some("Show details"),
        cells: vec![
            Cell::Check(checked),
            Cell::Empty,
            Cell::Dot(container.running),
            Cell::Text(name),
            Cell::Text(Text::new(container.id.clone()).mono()),
            Cell::Lines(lines),
            Cell::Text(Text::new(container.image.clone()).accent()),
            actions(container.running, vm.acting.get(), false),
        ],
        click: Box::new(move |hit| match hit {
            Hit::Part { column: 0, .. } => model.set_checked(std::slice::from_ref(&id), !checked),
            Hit::Part { column: 3, .. } => model.show_logs(id.clone(), log_name.clone()),
            Hit::Part { column: 5, part } => {
                if let Some(url) = links.get(part).and_then(|(_, url)| url.as_ref()) {
                    platform::open_url(url);
                }
            }
            Hit::Part { column: 7, part } => {
                run_row_action(&model, std::slice::from_ref(&id), part)
            }
            _ => {
                model.selected_container.set(Some(id.clone()));
            }
        }),
    }
}

/// A container column's value; the columns after the chevron and dot.
fn container_value(container: &DockerContainer, column: usize) -> String {
    match column {
        3 => container.name.clone(),
        4 => container.id.clone(),
        5 => container.ports.clone(),
        6 => container.image.clone(),
        _ => String::new(),
    }
}

/// Compose groups first, then the standalone containers; a sort orders them
/// together and each group's members.
fn container_rows(vm: &Rc<DockerViewModel>) -> Vec<Row> {
    let Some(dashboard) = vm.dashboard.get() else {
        return Vec::new();
    };
    let containers = &dashboard.containers;
    let visible = visible_containers(vm, containers);
    let collapsed = vm.collapsed.get();
    let mut entries: Vec<(Option<&String>, Vec<&DockerContainer>)> = Vec::new();
    for index in &visible {
        let container = &containers[*index];
        let Some(parent) = &container.parent_name else {
            continue;
        };
        match entries.iter_mut().find(|(name, _)| *name == Some(parent)) {
            Some((_, members)) => members.push(container),
            None => entries.push((Some(parent), vec![container])),
        }
    }
    entries.extend(
        visible
            .iter()
            .map(|index| &containers[*index])
            .filter(|c| c.parent_name.is_none())
            .map(|c| (None, vec![c])),
    );
    let table = &vm.containers_table;
    for (_, members) in &mut entries {
        table.sort_by(members, |c, column| container_value(c, column));
    }
    table.sort_by(&mut entries, |(parent, members), column| {
        match (parent, column) {
            (Some(name), 3) => (*name).clone(),
            _ => container_value(members[0], column),
        }
    });
    let mut rows = Vec::new();
    for (parent, members) in entries {
        match parent {
            Some(parent) => {
                rows.push(group_row(vm, parent, &members));
                if !collapsed.contains(parent) {
                    rows.extend(members.into_iter().map(|c| container_row(vm, c, true)));
                }
            }
            None => rows.push(container_row(vm, members[0], false)),
        }
    }
    rows
}

fn container_table(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let rows = vm.clone();
    let empty = vm.clone();
    ui.add(
        parent,
        OpsTable::new(
            "Containers",
            theme.clone(),
            || {
                vec![
                    Column::fixed("", 34.),
                    Column::fixed("", 24.),
                    Column::fixed("", 24.),
                    Column::shared("Name", 260., 120.),
                    Column::fixed("Container ID", 116.),
                    Column::shared("Port(s)", 200., 105.),
                    Column::shared("Image", 200., 100.),
                    Column::fixed("Actions", 76.).unsortable(),
                ]
            },
            move || container_rows(&rows),
            move || {
                if empty.loading.get() {
                    "Loading containers..."
                } else {
                    "No Docker containers found."
                }
            },
        )
        .with_state(vm.containers_table.clone())
        .hinted(),
    )?;
    Ok(())
}

fn filtered_images(vm: &DockerViewModel) -> Vec<DockerImage> {
    let filter = vm.image_filter.value().trim().to_lowercase();
    let Some(dashboard) = vm.dashboard.get() else {
        return Vec::new();
    };
    dashboard
        .images
        .iter()
        .filter(|i| {
            filter.is_empty()
                || [&i.repository, &i.tag, &i.id, &i.size]
                    .iter()
                    .any(|v| v.to_lowercase().contains(&filter))
        })
        .cloned()
        .collect()
}

/// An image id repeats across its tags, so rows are keyed by all three.
fn image_key(image: &DockerImage) -> StableId {
    id_of(&format!(
        "{}\n{}\n{}",
        image.repository, image.tag, image.id
    ))
}

fn image_table(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let rows = vm.clone();
    let table = OpsTable::new(
        "Docker images",
        theme.clone(),
        || {
            vec![
                Column::shared("Repository", 150., 120.),
                Column::fixed("Tag", 100.),
                Column::fixed("Image ID", 120.),
                Column::fixed("Size", 80.),
                Column::shared("Created", 130., 100.),
            ]
        },
        move || {
            let mut images = filtered_images(&rows);
            rows.images_table.sort_by(&mut images, |image, column| {
                [
                    &image.repository,
                    &image.tag,
                    &image.id,
                    &image.size,
                    &image.created,
                ][column]
                    .clone()
            });
            let selected = rows.selected_image.get();
            images
                .into_iter()
                .map(|image| {
                    let key = image_key(&image);
                    let model = rows.clone();
                    let id = image.id.clone();
                    Row {
                        key,
                        selected: selected.as_ref() == Some(&image.id),
                        selectable: true,
                        hint: Some("Show details"),
                        cells: vec![
                            Cell::Text(Text::new(image.repository)),
                            Cell::Text(Text::new(image.tag)),
                            Cell::Text(Text::new(image.id).mono()),
                            Cell::Text(Text::new(image.size)),
                            Cell::Text(Text::new(image.created).secondary()),
                        ],
                        click: Box::new(move |_| {
                            model.selected_image.set(Some(id.clone()));
                        }),
                    }
                })
                .collect()
        },
        || "No Docker images found.",
    )
    .with_state(vm.images_table.clone());
    ui.add(parent, table.hinted())?;
    Ok(())
}

fn registry_table(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let rows = vm.clone();
    let table = OpsTable::new(
        "Registry images",
        theme.clone(),
        || {
            vec![
                Column::shared("Repository", 200., 120.),
                Column::shared("Tags", 260., 120.),
            ]
        },
        move || {
            let filter = rows.registry_filter.value().trim().to_lowercase();
            let mut images: Vec<(String, String)> = rows
                .registry_images
                .get()
                .iter()
                .filter(|i| {
                    filter.is_empty()
                        || i.repository.to_lowercase().contains(&filter)
                        || i.tags.iter().any(|t| t.to_lowercase().contains(&filter))
                })
                .map(|i| (i.repository.clone(), i.tags.join(", ")))
                .collect();
            rows.registry_table
                .sort_by(&mut images, |(repository, tags), column| {
                    if column == 0 {
                        repository.clone()
                    } else {
                        tags.clone()
                    }
                });
            let selected = rows.selected_registry.get();
            images
                .into_iter()
                .map(|(repository, tags)| {
                    let model = rows.clone();
                    let name = repository.clone();
                    Row {
                        key: id_of(&repository),
                        selected: selected.as_ref() == Some(&repository),
                        selectable: true,
                        hint: Some("Show details"),
                        cells: vec![
                            Cell::Text(Text::new(repository)),
                            Cell::Text(Text::new(tags)),
                        ],
                        click: Box::new(move |_| {
                            model.selected_registry.set(Some(name.clone()));
                        }),
                    }
                })
                .collect()
        },
        || "No registry images loaded.",
    )
    .with_state(vm.registry_table.clone());
    ui.add(parent, table.hinted())?;
    Ok(())
}

fn logs(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
    keep: &mut Subscriptions,
    shown: fn(&DockerViewModel) -> bool,
) -> Result<(), BindError> {
    let buffer = TerminalBuffer::new(5000);
    let write: Rc<dyn Fn()> = {
        let buffer = buffer.clone();
        let vm = vm.clone();
        Rc::new(move || {
            buffer.clear();
            if vm.logs_loading.get() {
                buffer.write("Loading logs...");
            } else {
                buffer.write(&vm.logs_text.get());
            }
        })
    };
    write();
    let on_text = write.clone();
    keep.push(Box::new(vm.logs_text.subscribe(move |_| on_text())));
    keep.push(Box::new(vm.logs_loading.subscribe(move |_| write())));

    let visible = vm.clone();
    let panel = ui.container(
        parent,
        Panel::column("Recent Logs", vec![Track::Px(40.), Track::Fill(1.)])
            .visible_when(move || shown(&visible)),
    )?;
    let header = ui.container(
        &panel,
        Panel::row(
            "Logs heading",
            vec![Track::Px(90.), Track::Fill(1.), Track::Px(40.)],
        )
        .gap(8.)
        .padding_each([12., 4., 4., 4.]),
    )?;
    ui.add(
        &header,
        Label::fixed(theme, "Recent Logs").size(13.).strong(),
    )?;
    let name = vm.clone();
    ui.add(
        &header,
        Label::new(theme, move || {
            name.logs.get().map(|(_, name)| name).unwrap_or_default()
        })
        .size(12.)
        .secondary(),
    )?;
    let close = vm.clone();
    let close_button = Button::icon_only(
        "Close logs",
        bi("x-lg"),
        Action::new(move || {
            close.logs.set(None);
        }),
    )?
    .with_icon_size(12.)
    .with_appearance(ButtonAppearance::Subtle)
    .with_theme(theme.clone(), None);
    ui.add(&header, hint(theme, close_button, "Close logs"))?;
    ui.add(
        &panel,
        TerminalView::new("Container logs", &buffer)?
            .with_font_size(12.)?
            .with_theme(theme.clone()),
    )?;
    Ok(())
}

fn selected_container(vm: &DockerViewModel) -> Option<DockerContainer> {
    let selected = vm.selected_container.get()?;
    vm.dashboard
        .get()?
        .containers
        .iter()
        .find(|c| c.id == selected)
        .cloned()
}

fn selected_image(vm: &DockerViewModel) -> Option<DockerImage> {
    let selected = vm.selected_image.get()?;
    vm.dashboard
        .get()?
        .images
        .iter()
        .find(|i| i.id == selected)
        .cloned()
}

fn selected_registry(vm: &DockerViewModel) -> Option<DockerRegistryImage> {
    let selected = vm.selected_registry.get()?;
    vm.registry_images
        .get()
        .iter()
        .find(|i| i.repository == selected)
        .cloned()
}

/// A live value of the selection, shortened to the room in the aside's lists,
/// which draw values whole.
fn value<T: 'static>(
    vm: &Rc<DockerViewModel>,
    selected: fn(&DockerViewModel) -> Option<T>,
    pick: fn(T) -> String,
) -> impl Fn() -> String + 'static {
    let vm = vm.clone();
    move || {
        let text = selected(&vm).map(pick).unwrap_or_default();
        fit(&text, 14., TextStyle::BODY, VALUE_WIDTH).into_owned()
    }
}

fn aside(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    let tab = vm.clone();
    let card = side_pane(
        ui,
        parent,
        theme,
        &vm.app,
        ASIDE_PANE,
        Side::Right,
        move || {
            match tab.tab.get() {
                1 => "Image Details",
                2 => "Registry Image Details",
                _ => "Container Actions",
            }
            .into()
        },
        || true,
    )?;
    let width = ASIDE_WIDTH - 2.;
    let scroll = ops_common::scroll_area(ui, &card, theme, "Selection", width, ASIDE_HEIGHT)?;
    // Only one of these is visible at a time.
    let holder = ui.container(
        &scroll,
        Panel::column("Selected", vec![Track::Fill(1.)]).padding(12.),
    )?;
    let on_containers = |vm: &DockerViewModel| matches!(vm.tab.get(), 0 | 3);

    for (tab, message) in [
        (0, "Select a container."),
        (1, "Select an image."),
        (2, "Select a registry image."),
    ] {
        let shown = vm.clone();
        let panel = ui.container(
            &holder,
            Panel::column(message, vec![Track::Px(80.)]).visible_when(move || match tab {
                0 => on_containers(&shown) && selected_container(&shown).is_none(),
                1 => shown.tab.get() == 1 && selected_image(&shown).is_none(),
                _ => shown.tab.get() == 2 && selected_registry(&shown).is_none(),
            }),
        )?;
        ui.add(&panel, Label::fixed(theme, message).secondary())?;
    }

    let shown = vm.clone();
    let container = ui.container(
        &holder,
        Panel::column(
            "Selected Container",
            vec![
                Track::Px(18.),
                Track::Px(24.),
                Track::Px(18.),
                Track::Px(216.),
                Track::Px(32.),
                Track::Px(32.),
                Track::Px(32.),
                Track::Px(32.),
            ],
        )
        .gap(8.)
        .visible_when(move || on_containers(&shown) && selected_container(&shown).is_some()),
    )?;
    container_details(ui, &container, theme, vm)?;

    let shown = vm.clone();
    let image = ui.container(
        &holder,
        Panel::column("Selected image", vec![Track::Px(180.), Track::Px(32.)])
            .gap(12.)
            .visible_when(move || shown.tab.get() == 1 && selected_image(&shown).is_some()),
    )?;
    ui.add(
        &image,
        DescriptionList::new(theme, "Image properties")
            .live_row("Repository", value(vm, selected_image, |i| i.repository))
            .live_row("Tag", value(vm, selected_image, |i| i.tag))
            .live_row("Image ID", value(vm, selected_image, |i| i.id))
            .live_row("Size", value(vm, selected_image, |i| i.size))
            .live_row("Created", value(vm, selected_image, |i| i.created)),
    )?;
    ui.add(
        &image,
        hint(
            theme,
            remove_image_button(theme, vm)?,
            "Delete this image from the Docker host",
        ),
    )?;

    let shown = vm.clone();
    let registry = ui.container(
        &holder,
        Panel::column("Selected registry image", vec![Track::Px(72.)])
            .visible_when(move || shown.tab.get() == 2 && selected_registry(&shown).is_some()),
    )?;
    ui.add(
        &registry,
        DescriptionList::new(theme, "Registry image properties")
            .live_row("Repository", value(vm, selected_registry, |i| i.repository))
            .live_row("Tags", value(vm, selected_registry, |i| i.tags.join(", "))),
    )?;
    Ok(())
}

fn remove_image_button(theme: &ThemeService, vm: &Rc<DockerViewModel>) -> Result<Button, GafError> {
    let model = vm.clone();
    let idle = vm.clone();
    let remove = Action::new(move || {
        let Some(image) = selected_image(&model) else {
            return;
        };
        let id = image.id;
        let name = format!("{}:{}", image.repository, image.tag);
        let remove = model.clone();
        model.app.ask(Confirm {
            heading: "Remove image",
            title: format!("Remove {name}?"),
            message: "The image will be deleted from the Docker host.".into(),
            detail: None,
            label: "Remove".into(),
            icon: "trash3",
            color: 0xff4b43,
            action: Box::new(move |_| remove.remove_image(id.clone())),
        });
    })
    .enabled_when(move || !idle.acting.get());
    Ok(ops_common::button(theme, "Remove image", remove)?
        .with_icon(bi("trash3"))
        .with_appearance(ButtonAppearance::Critical))
}

fn container_details(
    ui: &mut ControlTreeBuilder,
    panel: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<DockerViewModel>,
) -> Result<(), BindError> {
    ui.add(
        panel,
        Label::fixed(theme, "Selected Container")
            .size(12.)
            .secondary(),
    )?;
    let name = vm.clone();
    ui.add(
        panel,
        Label::new(theme, move || {
            selected_container(&name)
                .map(|c| c.name)
                .unwrap_or_default()
        })
        .size(18.)
        .strong(),
    )?;
    let image = vm.clone();
    ui.add(
        panel,
        Label::new(theme, move || {
            selected_container(&image)
                .map(|c| c.image)
                .unwrap_or_default()
        })
        .size(12.)
        .secondary(),
    )?;
    let row = |pick| value(vm, selected_container, pick);
    ui.add(
        panel,
        DescriptionList::new(theme, "Container properties")
            .live_row("State", row(|c| c.state))
            .live_row(
                "Parent",
                row(|c| c.parent_name.unwrap_or_else(|| "Standalone".into())),
            )
            .live_row(
                "Service",
                row(|c| c.service_name.unwrap_or_else(|| "-".into())),
            )
            .live_row("Status", row(|c| c.status))
            .live_row("Ports", row(|c| c.ports))
            .live_row("ID", row(|c| c.id)),
    )?;
    // Each action is possible only while the container is or is not running.
    for (label, glyph, action, needs_running) in [
        ("Start", "play-fill", "start", false),
        ("Stop", "stop-fill", "stop", true),
        ("Restart", "arrow-clockwise", "restart", true),
    ] {
        let model = vm.clone();
        let can = vm.clone();
        let run = Action::new(move || {
            if let Some(container) = selected_container(&model) {
                model.container_action(vec![container.id], action);
            }
        })
        .enabled_when(move || {
            !can.acting.get()
                && selected_container(&can).is_some_and(|c| c.running == needs_running)
        });
        let button = ops_common::button(theme, label, run)?.with_icon(bi(glyph));
        ui.add(
            panel,
            hint(theme, button, format!("{label} this container")),
        )?;
    }
    let model = vm.clone();
    let idle = vm.clone();
    let remove = Action::new(move || {
        let Some(container) = selected_container(&model) else {
            return;
        };
        let id = container.id;
        let remove = model.clone();
        model.app.ask(Confirm {
            heading: "Remove container",
            title: format!("Remove {}?", container.name),
            message: "The container and its writable layer will be deleted.".into(),
            detail: None,
            label: "Remove".into(),
            icon: "trash3",
            color: 0xff4b43,
            action: Box::new(move |_| remove.remove_container(id.clone())),
        });
    })
    .enabled_when(move || !idle.acting.get());
    let remove_button = ops_common::button(theme, "Remove container", remove)?
        .with_icon(bi("trash3"))
        .with_appearance(ButtonAppearance::Critical);
    ui.add(
        panel,
        hint(theme, remove_button, "Delete this container and its data"),
    )?;
    Ok(())
}
