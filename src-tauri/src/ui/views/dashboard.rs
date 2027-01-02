use crate::{
    models::ProcessRow,
    ui::{fmt, kit::*, theme::*, view_models::DashboardViewModel},
};
use std::rc::Rc;

const LABELS: [&str; 5] = ["CPU", "GPU", "Memory", "Disk", "Network"];

type Section = (&'static str, u32, f32, Vec<(&'static str, String)>);

pub fn view(vm: &Rc<DashboardViewModel>, _cx: &mut Cx) -> El {
    let monitor = &vm.monitor;
    let percents = monitor.metric_percents();
    let details = monitor.metric_details();
    let value = |index: usize| format!("{:.0}%", percents[index]);
    let chart_card = |index: usize,
                      suffix: &str,
                      subtitle: String,
                      height: f32,
                      cell: (f32, f32),
                      pad: f32| {
        let vm = vm.clone();
        card()
            .id(format!("dashboard-chart-{index}"))
            .flex_1()
            .min_w_0()
            .p(px(12.))
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb(px(8.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENTS[index]))
                            .child(format!("{} {suffix}", LABELS[index])),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child(subtitle),
                    ),
            )
            .child(
                div().h(px(height)).child(
                    chart_box(
                        &vm.monitor.series(index),
                        ACCENTS[index],
                        cell,
                        (pad, pad),
                    )
                    .size_full(),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .mt(px(6.))
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child("5m")
                    .child("Now"),
            )
            .on_click(move |event, _| {
                if event.click_count == 2 {
                    vm.open_performance(index);
                }
            })
    };
    let top = vm.top_consumers();
    let summary = vm.system_summary();
    let main = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .gap(px(10.))
        .child(page_title(
            "Performance",
            "Real-time system performance and resource usage",
        ))
        .child(
            div()
                .id("dashboard-cards")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .pr(px(4.))
                .overflow_y_scroll()
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .gap(px(10.))
                        .child(chart_card(
                            0,
                            "Usage",
                            value(0),
                            192.,
                            (32., 28.),
                            8. / 112.,
                        ))
                        .child(chart_card(
                            1,
                            "Usage",
                            value(1),
                            192.,
                            (32., 28.),
                            8. / 112.,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .gap(px(10.))
                        .child(chart_card(
                            2,
                            "Activity",
                            details[2].clone(),
                            144.,
                            (28., 24.),
                            8. / 96.,
                        ))
                        .child(chart_card(
                            3,
                            "Activity",
                            details[3].clone(),
                            144.,
                            (28., 24.),
                            8. / 96.,
                        ))
                        .child(chart_card(
                            4,
                            "Activity",
                            details[4].clone(),
                            144.,
                            (28., 24.),
                            8. / 96.,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            card()
                                .flex_1()
                                .min_w_0()
                                .p(px(12.))
                                .child(div().mb(px(8.)).child(heading("Top Resource Consumers")))
                                .child(consumer_header())
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.))
                                        .mt(px(8.))
                                        .children(top.iter().map(|row| consumer_row(vm, row))),
                                ),
                        )
                        .child(
                            card()
                                .flex_1()
                                .min_w_0()
                                .p(px(12.))
                                .child(heading("System Summary"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.))
                                        .mt(px(12.))
                                        .text_color(rgb(0xaab8c6))
                                        .children(summary.into_iter().map(|(label, value)| {
                                            div().flex().child(label).child(
                                                div()
                                                    .ml(px(8.))
                                                    .text_color(rgb(0xe5eef7))
                                                    .child(value),
                                            )
                                        })),
                                ),
                        ),
                ),
        );
    div()
        .flex()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .child(main)
        .when(!vm.details_closed.get(), |page| {
            page.child(details_panel(vm, sections(vm)))
        })
}

fn consumer_header() -> El {
    let cell = |label: &'static str, width: Option<f32>| {
        let element = div().text_size(px(11.)).text_color(rgb(MUTED)).child(label);
        match width {
            Some(width) => element.w(px(width)).flex_none(),
            None => element.flex_1().min_w_0(),
        }
    };
    div()
        .flex()
        .gap(px(8.))
        .pb(px(6.))
        .border_b_1()
        .border_color(alpha(0xffffff, 0.06))
        .child(cell("Process", None))
        .child(cell("CPU", Some(48.)))
        .child(cell("Memory", Some(72.)))
        .child(cell("Disk", Some(70.)))
        .child(cell("Network", Some(70.)))
}

fn consumer_row(vm: &DashboardViewModel, row: &ProcessRow) -> El {
    let cell = |value: String, width: f32| {
        div()
            .w(px(width))
            .flex_none()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(value)
    };
    let icon = row
        .info
        .icon_data_url
        .as_ref()
        .and_then(|url| vm.monitor.icon(url));
    div()
        .flex()
        .gap(px(8.))
        .text_color(rgb(0xaab8c6))
        .child(
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(match icon {
                    Some(image) => div().mr(px(6.)).child(img(image).size(px(14.))),
                    None => div()
                        .mr(px(6.))
                        .child(icon_view("window", 12., rgb(BLUE))),
                })
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(row.info.name.clone()),
                ),
        )
        .child(
            div()
                .w(px(48.))
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(BLUE))
                .child(format!("{:.1}%", row.metrics.cpu_percent)),
        )
        .child(cell(fmt::bytes_precise(row.metrics.memory_bytes), 72.))
        .child(cell(
            fmt::bytes_rate(row.metrics.disk_read_bytes + row.metrics.disk_written_bytes),
            70.,
        ))
        .child(cell("0 Mbps".into(), 70.))
}

fn sections(vm: &DashboardViewModel) -> Vec<Section> {
    let percents = vm.monitor.metric_percents();
    let unavailable = || "Unavailable".to_string();
    let Some(snapshot) = vm.monitor.snapshot() else {
        return vec![];
    };
    let memory = &snapshot.memory_info;
    let read: u64 = snapshot
        .disk_drives
        .iter()
        .map(|d| d.read_bytes_per_sec)
        .sum();
    let write: u64 = snapshot
        .disk_drives
        .iter()
        .map(|d| d.write_bytes_per_sec)
        .sum();
    let receive: u64 = snapshot
        .network_adapters
        .iter()
        .map(|a| a.receive_bytes_per_sec)
        .sum();
    let send: u64 = snapshot
        .network_adapters
        .iter()
        .map(|a| a.send_bytes_per_sec)
        .sum();
    let engines: usize = snapshot.gpu_adapters.iter().map(|a| a.engines.len()).sum();
    let rate = |value: u64| format!("{}/s", fmt::bytes_compact(value));
    vec![
        (
            "CPU",
            BLUE,
            percents[0],
            vec![
                ("Utilization", format!("{:.0}%", percents[0])),
                (
                    "Speed",
                    fmt::megahertz(snapshot.cpu_info.current_speed_mhz),
                ),
                ("Processes", snapshot.total_processes.to_string()),
                ("Threads", snapshot.cpu_info.total_threads.to_string()),
                (
                    "Handles",
                    snapshot
                        .cpu_info
                        .total_handles
                        .map(|v| v.to_string())
                        .unwrap_or_else(unavailable),
                ),
            ],
        ),
        (
            "Memory",
            VIOLET,
            percents[2],
            vec![
                ("In Use", fmt::bytes_compact(memory.in_use_bytes)),
                ("Available", fmt::bytes_compact(memory.available_bytes)),
                (
                    "Committed",
                    format!(
                        "{} / {}",
                        fmt::bytes_compact(memory.committed_bytes),
                        fmt::bytes_compact(memory.commit_limit_bytes)
                    ),
                ),
                ("Cached", fmt::bytes_compact(memory.cached_bytes)),
                ("Paged Pool", fmt::bytes_compact(memory.paged_pool_bytes)),
                (
                    "Non-paged Pool",
                    fmt::bytes_compact(memory.non_paged_pool_bytes),
                ),
            ],
        ),
        (
            "GPU",
            CYAN,
            percents[1],
            vec![
                ("Utilization", format!("{:.0}%", percents[1])),
                ("Adapters", snapshot.gpu_adapters.len().to_string()),
                ("Engines", engines.to_string()),
            ],
        ),
        (
            "Disk",
            GREEN,
            percents[3],
            vec![
                ("Active Time", format!("{:.0}%", percents[3])),
                ("Read Speed", rate(read)),
                ("Write Speed", rate(write)),
                ("Drives", snapshot.disk_drives.len().to_string()),
            ],
        ),
        (
            "Network",
            ORANGE,
            percents[4],
            vec![
                ("Send", rate(send)),
                ("Receive", rate(receive)),
                ("Adapters", snapshot.network_adapters.len().to_string()),
            ],
        ),
    ]
}

fn details_panel(vm: &Rc<DashboardViewModel>, sections: Vec<Section>) -> El {
    let count = sections.len();
    let close = vm.clone();
    side_card()
        .w(px(236.))
        .flex_none()
        .h_full()
        .min_h_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .p(px(12.))
                .border_b_1()
                .border_color(border())
                .child(heading("Details"))
                .child(
                    div()
                        .id("dashboard-details-close")
                        .cursor_pointer()
                        .child(icon_view("x-lg", 12., rgb(MUTED)))
                        .on_click(move |_, _| {
                            close.details_closed.set(true);
                        }),
                ),
        )
        .child(
            div()
                .id("dashboard-details-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(12.))
                .children(sections.into_iter().enumerate().map(
                    |(index, (title, color, percent, rows))| {
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap(px(10.))
                            .when(index > 0, |section| section.mt(px(12.)))
                            .when(index + 1 < count, |section| {
                                section
                                    .pb(px(12.))
                                    .border_b_1()
                                    .border_color(alpha(0xffffff, 0.06))
                            })
                            .child(heading(title))
                            .child(progress(percent, color))
                            .children(
                                rows.into_iter()
                                    .map(|(label, value)| key_value(label, value)),
                            )
                    },
                )),
        )
}
