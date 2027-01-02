use crate::{
    models::SshKeyInfo,
    ui::{
        kit::*,
        platform,
        theme::*,
        view_models::SshViewModel,
        views::{
            common::{
                aside_button, details_list, empty_hint, form_input, list_card, locale_time,
                page_header, refresh_button, select, stat_card, summary_box,
            },
            grid::{self, Cell, Column, Grid},
        },
    },
};
use std::{path::Path, rc::Rc};

const COLUMNS: [Column; 5] = [
    Column {
        label: "Name",
        width: 190.,
        min: 130.,
        right: false,
    },
    Column {
        label: "Type",
        width: 120.,
        min: 90.,
        right: false,
    },
    Column {
        label: "Comment",
        width: 220.,
        min: 140.,
        right: false,
    },
    Column {
        label: "Fingerprint",
        width: 360.,
        min: 220.,
        right: false,
    },
    Column {
        label: "Status",
        width: 120.,
        min: 96.,
        right: false,
    },
];

const KEY_TYPES: [&str; 2] = ["ed25519", "rsa 4096"];

pub fn view(vm: &Rc<SshViewModel>, _cx: &mut Cx) -> El {
    let keys = vm.keys.get();
    let pairs = keys.iter().filter(|k| k.has_private_key).count();
    let stats = vec![
        stat_card(
            "Public Keys",
            keys.len().to_string(),
            0xe6f0fa,
            "From your .ssh folder",
            24.,
        ),
        stat_card(
            "Private Pairs",
            pairs.to_string(),
            GREEN,
            "Public and private key present",
            24.,
        ),
        stat_card(
            "Public Only",
            (keys.len() - pairs).to_string(),
            ORANGE,
            "Missing private key beside .pub",
            24.,
        ),
    ];
    let loading = vm.loading.get();
    let refresh = {
        let vm = vm.clone();
        refresh_button("ssh-refresh", loading, "Loading").on_click(move |_, _| vm.load())
    };
    let top = div().p(px(12.)).child(heading("Key List")).child(
        div()
            .text_color(rgb(MUTED))
            .child("Public keys found in your SSH directory."),
    );
    let rows = vm.grid.rows.get();
    let sorter = vm.clone();
    let selector = vm.clone();
    let table = grid::render(
        Grid {
            id: "ssh-grid",
            columns: &COLUMNS,
            widths: vm.grid.widths.clone(),
            sort: vm.grid.sort.get(),
            selected: vm.grid.selected.get(),
            count: rows.len(),
            row: Box::new(move |index| {
                let row = &rows[index];
                let text = &row.cells;
                let cells = vec![
                    Cell::mono(&text[0], Some(0xe6f0fa)),
                    Cell::text(&text[1]),
                    Cell::text(&text[2]),
                    Cell::mono(&text[3], Some(MUTED)),
                    Cell::text(&text[4]),
                ];
                (row.key.clone(), cells)
            }),
            on_sort: Box::new(move |column| sorter.grid.toggle_sort(column)),
            on_select: Box::new(move |key| selector.select(key)),
        },
        loading,
        "Loading SSH keys...",
        "No public SSH keys found.",
    );
    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .child(page_header(
            "SSH Keys",
            "List keys, generate new keys, and copy public keys",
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
                .child(aside(vm)),
        )
}

fn aside(vm: &Rc<SshViewModel>) -> El {
    let generating = vm.generating.get();
    let key_type = {
        let model = vm.clone();
        select(
            &vm.app,
            "ssh-key-type",
            KEY_TYPES[vm.key_type.get()],
            &KEY_TYPES,
            32.,
            move |index, _| {
                model.key_type.set(index);
            },
        )
    };
    let field = |label: &str, control: El| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_color(rgb(MUTED)).child(label))
            .child(control)
    };
    let generate = vm.clone();
    let selected = match vm.selected_key() {
        Some(key) => key_details(vm, key),
        None => empty_hint("Select or generate a key.").h(px(200.)),
    };
    card()
        .flex_none()
        .w(px(360.))
        .min_h_0()
        .overflow_hidden()
        .child(
            div()
                .p(px(12.))
                .border_b_1()
                .border_color(border())
                .child(heading("Generate Key"))
                .child(
                    div()
                        .text_color(rgb(MUTED))
                        .child("Creates a key pair in your .ssh folder."),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(12.))
                .border_b_1()
                .border_color(border())
                .child(field("File name", form_input(&vm.file_name)))
                .child(field("Key type", div().child(key_type)))
                .child(field("Comment", form_input(&vm.comment)))
                .child(
                    primary_button(
                        "ssh-generate",
                        Some("plus-lg"),
                        if generating {
                            "Generating"
                        } else {
                            "Generate key"
                        },
                    )
                    .h(px(32.))
                    .rounded(px(6.))
                    .when(generating, |button| button.opacity(0.55).cursor_default())
                    .on_click(move |_, _| generate.generate()),
                ),
        )
        .child(
            div()
                .id("ssh-selected")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(12.))
                .child(selected),
        )
}

fn key_details(vm: &Rc<SshViewModel>, key: SshKeyInfo) -> El {
    let vm = vm.clone();
    let public_key = key.public_key;
    let location = key
        .private_key_path
        .clone()
        .unwrap_or_else(|| key.public_key_path.clone());
    let modified = key
        .modified_at
        .as_deref()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v > 0)
        .map(|v| locale_time(v, true))
        .unwrap_or_else(|| "Unknown".into());
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(summary_box(
            "Selected Key",
            &key.name,
            format!("Modified {modified}"),
            18.,
        ))
        .child(details_list(
            82.,
            vec![
                ("Type", key.key_type, false),
                ("Comment", key.comment.unwrap_or_else(|| "-".into()), false),
                ("Public", key.public_key_path, false),
                (
                    "Private",
                    key.private_key_path.unwrap_or_else(|| "Unavailable".into()),
                    false,
                ),
            ],
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    aside_button("ssh-copy", "copy", "Copy public key", true, false)
                        .on_click(move |_, _| vm.copy_public_key(&public_key)),
                )
                .child(
                    aside_button(
                        "ssh-location",
                        "folder2-open",
                        "Open key location",
                        true,
                        false,
                    )
                    .on_click(move |_, _| platform::reveal_path(Path::new(&location))),
                ),
        )
}
