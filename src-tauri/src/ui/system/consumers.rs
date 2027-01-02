//! The top resource consumers of the Dashboard and Performance pages.

use super::{
    dashboard::Block,
    layout::{Panel, Track},
    ops_table::{Cell, Column, OpsTable, Picture, Row, Text},
};
use crate::{
    models::ProcessRow,
    ui::{
        fmt,
        view_models::{MonitorViewModel, TableState},
    },
};
use gaf::{BindError, ControlTreeBuilder, StableId, ThemeService, ViewScope};
use std::rc::Rc;

const ROW: f32 = 34.;
/// The header and five rows.
const HEIGHT: f32 = 36. + 5. * ROW;

/// Adds a table of the processes `top` returns, sortable and resizable.
pub fn consumer_table(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    monitor: &Rc<MonitorViewModel>,
    state: Rc<TableState>,
    top: impl Fn() -> Vec<ProcessRow> + 'static,
    network: bool,
) -> Result<(), BindError> {
    let block = ui.container(parent, Block::fixed("Top consumers", HEIGHT))?;
    let holder = ui.container(&block, Panel::column("Consumers", vec![Track::Fill(1.)]))?;
    let columns = move || {
        let mut columns = vec![
            Column::shared("Process", 200., 100.),
            Column::fixed("CPU", 64.).right(),
            Column::fixed("Memory", 88.).right(),
            Column::fixed("Disk", 88.).right(),
        ];
        if network {
            columns.push(Column::fixed("Network", 76.).right());
        }
        columns
    };
    let monitor = monitor.clone();
    let sorted = state.clone();
    let rows = move || rows(&monitor, &sorted, top(), network);
    ui.add(
        &holder,
        OpsTable::new(
            "Top resource consumers",
            theme.clone(),
            columns,
            rows,
            || "",
        )
        .with_state(state)
        .with_row_height(ROW)
        .hinted(),
    )?;
    Ok(())
}

fn rows(
    monitor: &MonitorViewModel,
    state: &TableState,
    mut processes: Vec<ProcessRow>,
    network: bool,
) -> Vec<Row> {
    let disk = |row: &ProcessRow| row.metrics.disk_read_bytes + row.metrics.disk_written_bytes;
    state.sort_by(&mut processes, |row, column| match column {
        0 => row.info.name.clone(),
        1 => row.metrics.cpu_percent.to_string(),
        2 => row.metrics.memory_bytes.to_string(),
        3 => disk(row).to_string(),
        _ => "0".into(),
    });
    processes
        .into_iter()
        .map(|process| {
            let mut name = Text::new(process.info.name.clone());
            name.picture = Some(
                process
                    .info
                    .icon_data_url
                    .as_ref()
                    .and_then(|url| monitor.icon(url))
                    .map_or(Picture::Glyph("window"), Picture::Image),
            );
            let text = |value: String| Cell::Text(Text::new(value));
            let mut cells = vec![
                Cell::Text(name),
                text(format!("{:.1}%", process.metrics.cpu_percent)),
                text(fmt::bytes_precise(process.metrics.memory_bytes)),
                text(fmt::bytes_rate(disk(&process))),
            ];
            if network {
                cells.push(text("0 Mbps".into()));
            }
            Row {
                key: StableId::new(u64::from(process.info.pid) + 1),
                selected: false,
                selectable: false,
                hint: None,
                cells,
                click: Box::new(|_| {}),
            }
        })
        .collect()
}
