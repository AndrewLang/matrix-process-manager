use crate::{
    models::PortUsage,
    ui::{
        kit::*,
        platform,
        theme::*,
        view_models::PortsViewModel,
        views::{
            common::{
                aside_button, aside_card, details_list, empty_hint, filter_input, list_card,
                page_header, refresh_button, select, spinner, stat_card, summary_box,
            },
            grid::{self, scanned_at, Cell, Column, Grid},
        },
    },
};
use std::{path::Path, rc::Rc};

const COLUMNS: [Column; 7] = [
    Column {
        label: "Port",
        width: 92.,
        min: 80.,
        right: false,
    },
    Column {
        label: "Protocol",
        width: 96.,
        min: 82.,
        right: false,
    },
    Column {
        label: "Local Address",
        width: 170.,
        min: 128.,
        right: false,
    },
    Column {
        label: "Remote",
        width: 190.,
        min: 132.,
        right: false,
    },
    Column {
        label: "State",
        width: 122.,
        min: 92.,
        right: false,
    },
    Column {
        label: "App",
        width: 190.,
        min: 130.,
        right: false,
    },
    Column {
        label: "PID",
        width: 88.,
        min: 72.,
        right: true,
    },
];

const PROTOCOLS: [&str; 3] = ["All protocols", "TCP", "UDP"];
const STATES: [&str; 3] = ["All states", "Listening/Open", "Established"];

pub fn view(vm: &Rc<PortsViewModel>, _cx: &mut Cx) -> El {
    let scan = vm.scan.get();
    let summary = vm.summary();
    let loading = vm.loading.get();
    let stats = vec![
        stat_card(
            "Used Ports",
            scan.as_ref().map_or(0, |s| s.ports.len()).to_string(),
            0xe6f0fa,
            format!(
                "Last scan {}",
                scanned_at(scan.as_ref().map(|s| s.scanned_at.as_str()))
            ),
            24.,
        ),
        stat_card(
            "Listening/Open",
            summary.listening.to_string(),
            GREEN,
            "Local services and UDP endpoints",
            24.,
        ),
        stat_card(
            "Established",
            summary.established.to_string(),
            BLUE,
            "Active TCP connections",
            24.,
        ),
        stat_card(
            "Public Bindings",
            summary.public.to_string(),
            ORANGE,
            format!("{} owning apps", summary.apps),
            24.,
        ),
    ];
    let refresh = {
        let vm = vm.clone();
        refresh_button("ports-refresh", loading, "Scanning").on_click(move |_, _| vm.load())
    };
    let protocol = {
        let model = vm.clone();
        select(
            &vm.app,
            "ports-protocol",
            PROTOCOLS[vm.protocol.get()],
            &PROTOCOLS,
            32.,
            move |index, _| model.set_protocol(index),
        )
    };
    let state = {
        let model = vm.clone();
        select(
            &vm.app,
            "ports-state",
            STATES[vm.state.get()],
            &STATES,
            32.,
            move |index, _| model.set_state(index),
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
                .child(protocol)
                .child(state),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_color(rgb(MUTED))
                .when(loading, |row| {
                    row.child(spinner(12., 0x2d9cff)).child("Scanning ports...")
                })
                .when(!loading, |row| row.child(format!("{count} matching ports"))),
        );
    let sorter = vm.clone();
    let selector = vm.clone();
    let table = grid::render(
        Grid {
            id: "ports-grid",
            columns: &COLUMNS,
            widths: vm.grid.widths.clone(),
            sort: vm.grid.sort.get(),
            selected: vm.grid.selected.get(),
            count,
            row: Box::new(move |index| {
                let row = &rows[index];
                let text = &row.cells;
                let cells = vec![
                    Cell::mono(&text[0], Some(0xe6f0fa)),
                    Cell::text(&text[1]),
                    Cell::mono(&text[2], None),
                    Cell::mono(&text[3], Some(MUTED)),
                    Cell::text(&text[4]),
                    Cell::text(&text[5]),
                    Cell::mono(&text[6], Some(MUTED)),
                ];
                (row.key.clone(), cells)
            }),
            on_sort: Box::new(move |column| sorter.grid.toggle_sort(column)),
            on_select: Box::new(move |key| selector.select(key)),
        },
        loading,
        "Scanning ports...",
        "No ports matched.",
    );
    let aside = match vm.selected_port() {
        Some(port) => port_details(vm, port, loading),
        None => div().child(empty_hint("Select a port.")),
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
            "Ports",
            "Used local ports and the apps that own them",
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
                    "Port Actions",
                    "Inspect and act on the selected endpoint.",
                    aside,
                )),
        )
}

fn port_details(vm: &Rc<PortsViewModel>, port: PortUsage, loading: bool) -> El {
    let endpoint = PortsViewModel::endpoint(&port);
    let remote = PortsViewModel::remote_endpoint(&port);
    let tcp = port.protocol == "TCP";
    let url = format!("http://localhost:{}", port.local_port);
    let location = port.process_path.clone();
    let pid = port.pid;
    let summary = summary_box(
        "Endpoint",
        endpoint,
        format!("{} / {}", port.protocol, port.state),
        18.,
    );
    let details = details_list(
        86.,
        vec![
            ("App", port.process_name.clone(), false),
            (
                "PID",
                pid.map(|p| p.to_string()).unwrap_or_else(|| "-".into()),
                false,
            ),
            ("Remote", remote, true),
            (
                "Path",
                location.clone().unwrap_or_else(|| "Unavailable".into()),
                false,
            ),
        ],
    );
    let copy = {
        let vm = vm.clone();
        let port = port.clone();
        aside_button("port-copy", "copy", "Copy endpoint", true, false)
            .on_click(move |_, _| vm.copy_endpoint(&port))
    };
    let open = aside_button(
        "port-open",
        "box-arrow-up-right",
        "Open localhost URL",
        tcp,
        false,
    )
    .on_click(move |_, _| {
        if tcp {
            platform::open_url(&url);
        }
    });
    let reveal = aside_button(
        "port-location",
        "folder2-open",
        "Open app location",
        location.is_some(),
        false,
    )
    .on_click(move |_, _| {
        if let Some(path) = &location {
            platform::reveal_path(Path::new(path));
        }
    });
    let end = {
        let vm = vm.clone();
        let name = port.process_name.clone();
        aside_button(
            "port-end",
            "x-octagon",
            "End process",
            pid.is_some() && !loading,
            true,
        )
        .on_click(move |_, _| {
            if let Some(pid) = pid {
                vm.end_process(pid, name.clone());
            }
        })
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(summary)
        .child(details)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(copy)
                .child(open)
                .child(reveal)
                .child(end),
        )
}
