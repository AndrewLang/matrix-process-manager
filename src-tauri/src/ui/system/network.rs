//! The System theme's Network page: devices on the local network and the
//! selected device's details.

use super::{
    hint::hint,
    scan::{action_button, details_card, fitted, scanned_at, Filter, ScanPage, ScanTable, Stat},
    widgets::Action,
};
use crate::{models::NetworkDevice, ui::view_models::NetworkViewModel};
use gaf::{BindError, DescriptionList, TableColumnWidth, ThemeService, View, ViewBuilder};
use std::rc::Rc;

pub struct NetworkPage;

/// A reading of the selected device, empty without one.
fn selected(
    vm: &Rc<NetworkViewModel>,
    read: impl Fn(NetworkDevice) -> String + 'static,
) -> impl Fn() -> String + 'static {
    let vm = vm.clone();
    move || vm.selected_device().map(&read).unwrap_or_default()
}

/// The number of scanned devices matching `matches`.
fn devices(vm: &NetworkViewModel, matches: impl Fn(&NetworkDevice) -> bool) -> usize {
    vm.scan.get().map_or(0, |scan| {
        scan.devices.iter().filter(|device| matches(device)).count()
    })
}

fn stats(theme: &ThemeService, vm: &Rc<NetworkViewModel>) -> Vec<Stat> {
    let (total, scanned) = (vm.clone(), vm.clone());
    let reachable = vm.clone();
    let macs = vm.clone();
    let (networks, local) = (vm.clone(), vm.clone());
    vec![
        Stat::new(
            theme,
            "Devices",
            move || devices(&total, |_| true).to_string(),
            move || {
                let scan = scanned.scan.get();
                let at = scanned_at(scan.as_ref().map(|s| s.scanned_at.as_str()));
                format!("Last scan {at}")
            },
        ),
        Stat::new(
            theme,
            "Reachable",
            move || devices(&reachable, |d| d.reachable).to_string(),
            || "Answered ping sweep".into(),
        )
        .color(|palette| palette.success),
        Stat::new(
            theme,
            "Known MACs",
            move || devices(&macs, |d| d.mac_address.is_some()).to_string(),
            || "From neighbor cache".into(),
        )
        .color(|palette| palette.accent_text),
        Stat::new(
            theme,
            "Networks",
            move || {
                networks
                    .scan
                    .get()
                    .map_or(0, |s| s.network_count)
                    .to_string()
            },
            move || {
                let count = devices(&local, |d| d.source == "Local adapter");
                format!("{count} local adapters")
            },
        )
        .color(|palette| palette.warning),
    ]
}

impl View<NetworkViewModel> for NetworkPage {
    fn build(&self, view: &mut ViewBuilder<'_, NetworkViewModel>) -> Result<(), BindError> {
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
            "Network devices",
            &[
                ("IP Address", TableColumnWidth::Star(112.)),
                ("Host", TableColumnWidth::Star(100.)),
                ("MAC Address", TableColumnWidth::Star(136.)),
                ("Interface", TableColumnWidth::Star(100.)),
                ("State", TableColumnWidth::Fixed(108.)),
                ("Source", TableColumnWidth::Star(100.)),
            ],
            move || {
                let rows = rows.grid.rows.get();
                rows.iter()
                    .map(|row| {
                        let mut cells = row.cells.clone();
                        let dot = if row.online { '\u{25CF}' } else { '\u{25CB}' };
                        cells[4] = format!("{dot} {}", cells[4]);
                        (row.key.clone(), cells)
                    })
                    .collect()
            },
            vm.grid.sort.clone(),
            move |column| sorter.grid.toggle_sort(column),
            vm.grid.selected.clone(),
            move |key| selector.select(key),
            move || {
                if empty.loading.get() {
                    "Scanning network devices..."
                } else {
                    "No network devices matched."
                }
            },
        )?;

        let count = vm.clone();
        let filter = vm.clone();
        let refresh = vm.clone();
        let body = ScanPage {
            name: "Network devices",
            stats: stats(&theme, &vm),
            error: vm.error.clone(),
            message: vm.app.message.clone(),
            loading: vm.loading.clone(),
            scanning: "Scanning network devices...",
            count: Box::new(move || format!("{} matching devices", count.grid.rows.get().len())),
            query: vm.query.text(),
            placeholder: "Search IP, host, MAC, interface...",
            filters: vec![Filter {
                name: "Devices",
                options: ["All devices", "Reachable", "Local adapters"],
                width: 160.,
                index: vm.filter.get(),
                set: Box::new(move |index| filter.set_filter(index)),
            }],
            refresh: Rc::new(move || refresh.load()),
            table,
            app: vm.app.clone(),
            pane: "network",
        }
        .build(ui, &scope, &theme)?;

        let shown = vm.clone();
        let content = details_card(
            ui,
            &body,
            &theme,
            &vm.app,
            "network",
            "hdd-network",
            "Select a device.",
            move || shown.selected_device().is_some(),
            (
                "Address",
                selected(&vm, |device| device.ip_address),
                selected(&vm, |device| {
                    device.hostname.unwrap_or_else(|| "Unknown host".into())
                }),
            ),
            4,
            1,
        )?;
        ui.add(
            &content,
            DescriptionList::new(&theme, "Device details")
                .live_row(
                    "MAC",
                    fitted(
                        "MAC",
                        selected(&vm, |device| {
                            device.mac_address.unwrap_or_else(|| "Unavailable".into())
                        }),
                    ),
                )
                .live_row(
                    "Interface",
                    fitted(
                        "Interface",
                        selected(&vm, |device| {
                            if device.interface_name.is_empty() {
                                "-".into()
                            } else {
                                device.interface_name
                            }
                        }),
                    ),
                )
                .live_row(
                    "State",
                    fitted("State", selected(&vm, |device| device.state)),
                )
                .live_row(
                    "Source",
                    fitted("Source", selected(&vm, |device| device.source)),
                ),
        )?;

        let copy = vm.clone();
        let copy_button = action_button(
            &theme,
            "Copy IP address",
            "copy",
            Action::new(move || {
                if let Some(device) = copy.selected_device() {
                    copy.copy_address(&device.ip_address);
                }
            }),
        )?;
        ui.add(
            &content,
            hint(&theme, copy_button, "Copy the IP address to the clipboard"),
        )?;
        Ok(())
    }
}
