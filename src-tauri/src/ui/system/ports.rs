//! The System theme's Ports page: used ports, their owning apps and actions on
//! the selected endpoint.

use super::{
    hint::hint,
    scan::{action_button, details_card, fitted, scanned_at, Filter, ScanPage, ScanTable, Stat},
    widgets::Action,
};
use crate::{
    models::PortUsage,
    ui::{platform, view_models::PortsViewModel},
};
use gaf::{BindError, DescriptionList, TableColumnWidth, ThemeService, Tone, View, ViewBuilder};
use std::{path::Path, rc::Rc};

pub struct PortsPage;

/// A reading of the selected port, empty without one.
fn selected(
    vm: &Rc<PortsViewModel>,
    read: impl Fn(PortUsage) -> String + 'static,
) -> impl Fn() -> String + 'static {
    let vm = vm.clone();
    move || vm.selected_port().map(&read).unwrap_or_default()
}

fn stats(theme: &ThemeService, vm: &Rc<PortsViewModel>) -> Vec<Stat> {
    let (total, scanned) = (vm.clone(), vm.clone());
    let listening = vm.clone();
    let established = vm.clone();
    let (public, apps) = (vm.clone(), vm.clone());
    vec![
        Stat::new(
            theme,
            "Used Ports",
            move || total.scan.get().map_or(0, |s| s.ports.len()).to_string(),
            move || {
                let scan = scanned.scan.get();
                let at = scanned_at(scan.as_ref().map(|s| s.scanned_at.as_str()));
                format!("Last scan {at}")
            },
        ),
        Stat::new(
            theme,
            "Listening/Open",
            move || listening.summary().listening.to_string(),
            || "Local services and UDP endpoints".into(),
        )
        .color(|palette| palette.success),
        Stat::new(
            theme,
            "Established",
            move || established.summary().established.to_string(),
            || "Active TCP connections".into(),
        )
        .color(|palette| palette.accent_text),
        Stat::new(
            theme,
            "Public Bindings",
            move || public.summary().public.to_string(),
            move || format!("{} owning apps", apps.summary().apps),
        )
        .color(|palette| palette.warning),
    ]
}

impl View<PortsViewModel> for PortsPage {
    fn build(&self, view: &mut ViewBuilder<'_, PortsViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();

        let rows = vm.clone();
        let sorter = vm.clone();
        let selector = vm.clone();
        let empty = vm.clone();
        let table = ScanTable::new(
            &theme,
            "Used ports",
            &[
                ("Port", TableColumnWidth::Fixed(64.)),
                ("Protocol", TableColumnWidth::Fixed(88.)),
                ("Local Address", TableColumnWidth::Star(120.)),
                ("Remote", TableColumnWidth::Star(120.)),
                ("State", TableColumnWidth::Fixed(104.)),
                ("App", TableColumnWidth::Star(110.)),
                ("PID", TableColumnWidth::Fixed(64.)),
            ],
            move || {
                let rows = rows.grid.rows.get();
                rows.iter()
                    .map(|row| (row.key.clone(), row.cells.clone()))
                    .collect()
            },
            vm.grid.sort.clone(),
            move |column| sorter.grid.toggle_sort(column),
            vm.grid.selected.clone(),
            move |key| selector.select(key),
            move || {
                if empty.loading.get() {
                    "Scanning ports..."
                } else {
                    "No ports matched."
                }
            },
        )?;

        let count = vm.clone();
        let protocol = vm.clone();
        let state = vm.clone();
        let refresh = vm.clone();
        let body = ScanPage {
            name: "Ports",
            stats: stats(&theme, &vm),
            error: vm.error.clone(),
            message: vm.app.message.clone(),
            loading: vm.loading.clone(),
            scanning: "Scanning ports...",
            count: Box::new(move || format!("{} matching ports", count.grid.rows.get().len())),
            query: vm.query.text(),
            placeholder: "Search port, process, PID, address...",
            filters: vec![
                Filter {
                    name: "Protocol",
                    options: ["All protocols", "TCP", "UDP"],
                    width: 140.,
                    index: vm.protocol.get(),
                    set: Box::new(move |index| protocol.set_protocol(index)),
                },
                Filter {
                    name: "State",
                    options: ["All states", "Listening/Open", "Established"],
                    width: 160.,
                    index: vm.state.get(),
                    set: Box::new(move |index| state.set_state(index)),
                },
            ],
            refresh: Rc::new(move || refresh.load()),
            table,
            app: vm.app.clone(),
            pane: "ports",
        }
        .build(ui, &scope, &theme)?;

        let shown = vm.clone();
        let content = details_card(
            ui,
            &body,
            &theme,
            &vm.app,
            "ports",
            "ethernet",
            "Select a port.",
            move || shown.selected_port().is_some(),
            (
                "Endpoint",
                selected(&vm, |port| PortsViewModel::endpoint(&port)),
                selected(&vm, |port| format!("{} / {}", port.protocol, port.state)),
            ),
            4,
            4,
        )?;
        ui.add(
            &content,
            DescriptionList::new(&theme, "Port details")
                .live_row(
                    "App",
                    fitted("App", selected(&vm, |port| port.process_name)),
                )
                .live_row(
                    "PID",
                    selected(&vm, |port| {
                        port.pid.map_or_else(|| "-".into(), |pid| pid.to_string())
                    }),
                )
                .live_row(
                    "Remote",
                    fitted(
                        "Remote",
                        selected(&vm, |port| PortsViewModel::remote_endpoint(&port)),
                    ),
                )
                .live_row(
                    "Path",
                    fitted(
                        "Path",
                        selected(&vm, |port| {
                            port.process_path.unwrap_or_else(|| "Unavailable".into())
                        }),
                    ),
                ),
        )?;

        let copy = vm.clone();
        let copy_button = action_button(
            &theme,
            "Copy endpoint",
            "copy",
            Action::new(move || {
                if let Some(port) = copy.selected_port() {
                    copy.copy_endpoint(&port);
                }
            }),
        )?;
        ui.add(
            &content,
            hint(&theme, copy_button, "Copy address:port to the clipboard"),
        )?;
        let open = vm.clone();
        let tcp = vm.clone();
        let browse = action_button(
            &theme,
            "Open localhost URL",
            "box-arrow-up-right",
            Action::new(move || {
                if let Some(port) = open.selected_port() {
                    platform::open_url(&format!("http://localhost:{}", port.local_port));
                }
            })
            .enabled_when(move || {
                tcp.selected_port()
                    .is_some_and(|port| port.protocol == "TCP")
            }),
        )?;
        ui.add(
            &content,
            hint(&theme, browse, "Open this TCP port in the browser"),
        )?;
        let reveal = vm.clone();
        let located = vm.clone();
        let locate = action_button(
            &theme,
            "Open app location",
            "folder2-open",
            Action::new(move || {
                if let Some(path) = reveal.selected_port().and_then(|port| port.process_path) {
                    platform::reveal_path(Path::new(&path));
                }
            })
            .enabled_when(move || {
                located
                    .selected_port()
                    .is_some_and(|port| port.process_path.is_some())
            }),
        )?;
        ui.add(
            &content,
            hint(&theme, locate, "Show the program file in its folder"),
        )?;
        let end = vm.clone();
        let can_end = vm.clone();
        let kill = action_button(
            &theme,
            "End process",
            "x-lg",
            Action::new(move || {
                if let Some(port) = end.selected_port() {
                    if let Some(pid) = port.pid {
                        end.end_process(pid, port.process_name);
                    }
                }
            })
            .enabled_when(move || {
                !can_end.loading.get()
                    && can_end
                        .selected_port()
                        .is_some_and(|port| port.pid.is_some())
            }),
        )?
        .with_tone(Tone::Danger);
        ui.add(
            &content,
            hint(&theme, kill, "End the process using this port"),
        )?;
        Ok(())
    }
}
