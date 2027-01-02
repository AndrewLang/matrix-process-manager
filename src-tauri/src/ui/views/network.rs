use crate::{
    models::NetworkDevice,
    ui::{
        kit::*,
        theme::*,
        view_models::NetworkViewModel,
        views::{
            common::{
                aside_button, aside_card, details_list, empty_hint, filter_input, list_card,
                page_header, refresh_button, select, spinner, stat_card, summary_box,
            },
            grid::{self, scanned_at, Cell, Column, Grid},
        },
    },
};
use std::rc::Rc;

const COLUMNS: [Column; 6] = [
    Column {
        label: "IP Address",
        width: 160.,
        min: 120.,
        right: false,
    },
    Column {
        label: "Host",
        width: 180.,
        min: 120.,
        right: false,
    },
    Column {
        label: "MAC Address",
        width: 180.,
        min: 130.,
        right: false,
    },
    Column {
        label: "Interface",
        width: 190.,
        min: 130.,
        right: false,
    },
    Column {
        label: "State",
        width: 120.,
        min: 90.,
        right: false,
    },
    Column {
        label: "Source",
        width: 150.,
        min: 110.,
        right: false,
    },
];

const FILTERS: [&str; 3] = ["All devices", "Reachable", "Local adapters"];

pub fn view(vm: &Rc<NetworkViewModel>, _cx: &mut Cx) -> El {
    let scan = vm.scan.get();
    let devices: &[NetworkDevice] = scan.as_ref().map(|s| s.devices.as_slice()).unwrap_or(&[]);
    let reachable = devices.iter().filter(|d| d.reachable).count();
    let macs = devices.iter().filter(|d| d.mac_address.is_some()).count();
    let local = devices
        .iter()
        .filter(|d| d.source == "Local adapter")
        .count();
    let networks = scan.as_ref().map(|s| s.network_count).unwrap_or(0);
    let loading = vm.loading.get();
    let stats = vec![
        stat_card(
            "Devices",
            devices.len().to_string(),
            0xe6f0fa,
            format!(
                "Last scan {}",
                scanned_at(scan.as_ref().map(|s| s.scanned_at.as_str()))
            ),
            24.,
        ),
        stat_card(
            "Reachable",
            reachable.to_string(),
            GREEN,
            "Answered ping sweep",
            24.,
        ),
        stat_card(
            "Known MACs",
            macs.to_string(),
            BLUE,
            "From neighbor cache",
            24.,
        ),
        stat_card(
            "Networks",
            networks.to_string(),
            ORANGE,
            format!("{local} local adapters"),
            24.,
        ),
    ];
    let refresh = {
        let vm = vm.clone();
        refresh_button("network-refresh", loading, "Scanning").on_click(move |_, _| vm.load())
    };
    let filter = {
        let model = vm.clone();
        select(
            &vm.app,
            "network-filter",
            FILTERS[vm.filter.get()],
            &FILTERS,
            32.,
            move |index, _| model.set_filter(index),
        )
    };
    let rows = vm.grid.rows.get();
    let count = rows.len();
    let top = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(filter_input(&vm.query, None, 32.))
                .child(filter),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_color(rgb(MUTED))
                .when(loading, |row| {
                    row.child(spinner(12., 0x2d9cff))
                        .child("Scanning network devices...")
                })
                .when(!loading, |row| {
                    row.child(format!("{count} matching devices"))
                }),
        );
    let sorter = vm.clone();
    let selector = vm.clone();
    let table = grid::render(
        Grid {
            id: "network-grid",
            columns: &COLUMNS,
            widths: vm.grid.widths.clone(),
            sort: vm.grid.sort.get(),
            selected: vm.grid.selected.get(),
            count,
            row: Box::new(move |index| {
                let row = &rows[index];
                let text = &row.cells;
                let state_icon = if row.online {
                    ("circle-fill", 0x00b8a9)
                } else {
                    ("circle", 0x7ea1bb)
                };
                let cells = vec![
                    Cell::mono(&text[0], Some(0xe6f0fa)),
                    Cell::text(&text[1]),
                    Cell::mono(&text[2], Some(MUTED)),
                    Cell::text(&text[3]),
                    Cell {
                        icon: Some(state_icon),
                        ..Cell::text(&text[4])
                    },
                    Cell::text(&text[5]),
                ];
                (row.key.clone(), cells)
            }),
            on_sort: Box::new(move |column| sorter.grid.toggle_sort(column)),
            on_select: Box::new(move |key| selector.select(key)),
        },
        loading,
        "Scanning network devices...",
        "No network devices matched.",
    );
    let aside = match vm.selected_device() {
        Some(device) => device_details(vm, device),
        None => div().child(empty_hint("Select a device.")),
    };
    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .child(page_header(
            "Network Devices",
            "Devices discovered on the current local network",
            &vm.app.message.get(),
            &vm.error.get(),
            refresh,
            stats,
        ))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .child(list_card(top, table))
                .child(aside_card(
                    330.,
                    "Device Details",
                    "Inspect the selected network device.",
                    aside,
                )),
        )
}

fn device_details(vm: &Rc<NetworkViewModel>, device: NetworkDevice) -> El {
    let vm = vm.clone();
    let address = device.ip_address.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(summary_box(
            "Address",
            &device.ip_address,
            device.hostname.as_deref().unwrap_or("Unknown host"),
            18.,
        ))
        .child(details_list(
            86.,
            vec![
                (
                    "MAC",
                    device.mac_address.unwrap_or_else(|| "Unavailable".into()),
                    true,
                ),
                (
                    "Interface",
                    if device.interface_name.is_empty() {
                        "-".into()
                    } else {
                        device.interface_name
                    },
                    false,
                ),
                ("State", device.state, false),
                ("Source", device.source, false),
            ],
        ))
        .child(
            aside_button("device-copy", "copy", "Copy IP address", true, false)
                .on_click(move |_, _| vm.copy_address(&address)),
        )
}
