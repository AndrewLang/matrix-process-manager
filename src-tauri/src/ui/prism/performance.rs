use super::*;
use crate::ui::theme::*;

#[derive(Default)]
pub struct State {
    pub selected: usize,
    pub gpu_adapter: usize,
    pub network_adapter: usize,
    pub disk_index: usize,
    pub sort_by_label: bool,
}

const NAV_ORDER: [(usize, &str, &str); 5] = [
    (0, "CPU", "cpu"),
    (1, "GPU", "gpu-card"),
    (2, "Memory", "memory"),
    (4, "Network", "ethernet"),
    (3, "Disk", "device-hdd"),
];

fn percent(value: f32) -> String {
    format!("{:.0}%", value.clamp(0., 100.))
}

fn unavailable_or(value: Option<String>) -> String {
    value.unwrap_or_else(|| "Unavailable".into())
}

fn adapter_bytes(value: u64) -> String {
    format!("{}/s", fmt::bytes_compact(value))
}

fn link_speed(bits: Option<u64>) -> String {
    match bits {
        None => "Unavailable".into(),
        Some(bits) if bits >= 1_000_000_000 => format!("{:.1} Gbps", bits as f64 / 1e9),
        Some(bits) if bits >= 1_000_000 => format!("{:.0} Mbps", bits as f64 / 1e6),
        Some(bits) if bits >= 1000 => format!("{:.0} Kbps", bits as f64 / 1e3),
        Some(bits) => format!("{bits} bps"),
    }
}

fn plain_bytes(value: Option<u64>) -> String {
    let Some(value) = value else {
        return "Unavailable".into();
    };
    if value == 0 {
        return "0 MB".into();
    }
    let mut amount = value as f64;
    let mut unit = 0;
    let units = ["B", "KB", "MB", "GB", "TB"];
    while amount >= 1024. && unit < units.len() - 1 {
        amount /= 1024.;
        unit += 1;
    }
    format!("{:.*} {}", if unit == 0 { 0 } else { 1 }, amount, units[unit])
}

fn disk_bytes(value: Option<u64>) -> String {
    match value {
        None => "Unavailable".into(),
        Some(value) if value >= 1 << 40 => format!("{:.1} TB", value as f64 / (1u64 << 40) as f64),
        Some(value) if value >= 1 << 30 => format!("{:.1} GB", value as f64 / (1u64 << 30) as f64),
        Some(value) if value >= 1 << 20 => format!("{:.0} MB", value as f64 / (1u64 << 20) as f64),
        Some(value) if value >= 1 << 10 => format!("{:.0} KB", value as f64 / 1024.),
        Some(value) => format!("{value} B"),
    }
}

fn yes_no(value: Option<bool>) -> String {
    match value {
        None => "Unavailable".into(),
        Some(true) => "Yes".into(),
        Some(false) => "No".into(),
    }
}

impl Prism {
    pub(super) fn render_performance(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let width = f32::from(window.bounds().size.width);
        let percents = self.metric_percents();
        let details = self.metric_details();
        let selected = self.performance.selected;
        let nav = side_nav(width, &percents, &details, selected, cx);
        let body = match selected {
            0 => self.cpu_panels(width),
            1 => self.gpu_panels(cx),
            2 => self.memory_panels(),
            3 => self.disk_panels(width, cx),
            _ => self.network_panels(width, cx),
        };
        let top = self.top_consumers();
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .px(px(10.))
            .py(px(12.))
            .child(div().mb(px(12.)).child(page_title(
                "Performance",
                "Real-time system performance and resource usage",
            )))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(10.))
                    .child(nav)
                    .child(
                        div()
                            .id("performance-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .gap(px(10.))
                            .pr(px(4.))
                            .overflow_y_scroll()
                            .children(body)
                            .child(
                                card()
                                    .flex_none()
                                    .p(px(12.))
                                    .child(heading("Top Resource Consumers"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(11.))
                                            .mt(px(14.))
                                            .children(top.into_iter().map(|row| self.mini_consumer(&row))),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn mini_consumer(&self, row: &ProcessRow) -> Div {
        let fixed = |text: String, width: f32| div().w(px(width)).flex_none().child(text);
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
                    .child(div().mr(px(6.)).child(icon_view("window", 12., rgb(BLUE))))
                    .child(div().whitespace_nowrap().child(row.info.name.clone())),
            )
            .child(
                div()
                    .w(px(48.))
                    .flex_none()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(BLUE))
                    .child(format!("{:.1}%", row.metrics.cpu_percent)),
            )
            .child(fixed(fmt::bytes_precise(row.metrics.memory_bytes), 70.))
            .child(fixed(
                fmt::bytes_rate(row.metrics.disk_read_bytes + row.metrics.disk_written_bytes),
                70.,
            ))
    }

    fn monitor(&self, metric: usize, label: &str, detail: String, value: String) -> Div {
        card()
            .flex_none()
            .min_h(px(420.))
            .p(px(16.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .mb(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(heading(label.to_string()))
                            .child(div().mt(px(4.)).text_color(rgb(MUTED)).child(detail)),
                    )
                    .child(
                        div()
                            .text_size(px(30.))
                            .line_height(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ACCENTS[metric]))
                            .child(value),
                    ),
            )
            .child(
                div().h(px(304.)).child(
                    chart_box(&self.series(metric), ACCENTS[metric], (32., 28.), (8. / 112., 8. / 112.))
                        .size_full()
                        .rounded(px(5.)),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .mt(px(8.))
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child("60 seconds")
                    .child("Now"),
            )
    }

    fn cpu_panels(&self, width: f32) -> Vec<Div> {
        let Some(snapshot) = &self.snapshot else {
            return vec![];
        };
        let info = &snapshot.cpu_info;
        let percents = self.metric_percents();
        let cores = info.logical_processors.clamp(1, 32);
        let columns = if width < 1120. { 4 } else { 8 };
        let history = self.series(0);
        let core_values = |core: usize| -> Vec<f32> {
            history
                .iter()
                .enumerate()
                .map(|(index, sample)| {
                    let variation = (index as f32 + core as f32 * 1.7).sin() * 9.
                        + (index as f32 * 0.6 + core as f32).cos() * 6.;
                    (sample + variation).clamp(0., 100.)
                })
                .collect()
        };
        let rows: Vec<Vec<usize>> = (0..cores).collect::<Vec<_>>().chunks(columns).map(|c| c.to_vec()).collect();
        let big = |label: &'static str, value: String, size: f32| {
            div()
                .flex()
                .flex_col()
                .child(div().text_color(rgb(MUTED)).child(label))
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(px(size))
                        .line_height(px(size))
                        .font_weight(FontWeight::BOLD)
                        .child(value),
                )
        };
        let facts = [
            ("CPU model:", info.model.clone()),
            ("Base speed:", fmt::megahertz(info.base_speed_mhz)),
            ("Sockets:", info.sockets.to_string()),
            ("Cores:", info.cores.to_string()),
            ("Logical processors:", info.logical_processors.to_string()),
            ("Virtualization:", unavailable_or(info.virtualization.clone())),
            ("L1 cache:", info.l1_cache_bytes.map(fmt::bytes_precise).unwrap_or_else(|| "Unavailable".into())),
            ("L2 cache:", info.l2_cache_bytes.map(fmt::bytes_precise).unwrap_or_else(|| "Unavailable".into())),
            ("L3 cache:", info.l3_cache_bytes.map(fmt::bytes_precise).unwrap_or_else(|| "Unavailable".into())),
        ];
        vec![
            card()
                .flex_none()
                .p(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(heading("CPU Logical Processors"))
                                .child(div().mt(px(4.)).text_color(rgb(MUTED)).child(info.model.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(format!("{cores} cores/threads")),
                        ),
                )
                .child(
                    div().flex().flex_col().gap(px(8.)).mt(px(12.)).children(rows.into_iter().map(|row| {
                        div().flex().gap(px(8.)).children((0..columns).map(|slot| {
                            let cell = div().flex_1().min_w_0().h(px(80.));
                            match row.get(slot) {
                                Some(core) => cell.child(
                                    chart_box(&core_values(*core), 0x20c8f2, (20., 16.), (8. / 64., 4. / 64.))
                                        .size_full(),
                                ),
                                None => cell,
                            }
                        }))
                    })),
                ),
            card()
                .flex_none()
                .p(px(16.))
                .text_size(px(13.))
                .child(
                    div()
                        .flex()
                        .gap(px(20.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(16.))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(24.))
                                        .child(div().flex_1().child(big("Utilization", percent(percents[0]), 24.)))
                                        .child(div().flex_1().child(big("Speed", fmt::megahertz(info.current_speed_mhz), 24.)))
                                        .child(div().flex_1()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(24.))
                                        .child(div().flex_1().child(big("Processes", snapshot.total_processes.to_string(), 20.)))
                                        .child(div().flex_1().child(big("Threads", info.total_threads.to_string(), 20.)))
                                        .child(div().flex_1().child(big(
                                            "Handles",
                                            info.total_handles.map(|v| v.to_string()).unwrap_or_else(|| "Unavailable".into()),
                                            20.,
                                        ))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(24.))
                                        .child(div().flex_1().child(big("Up time", fmt::duration(info.uptime_seconds), 20.)))
                                        .child(div().flex_1())
                                        .child(div().flex_1()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_none()
                                .w(relative(0.5))
                                .min_w_0()
                                .gap(px(8.))
                                .children(facts.into_iter().map(|(label, value)| {
                                    div()
                                        .flex()
                                        .gap(px(24.))
                                        .child(div().w(px(140.)).flex_none().text_color(rgb(MUTED)).child(label))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .whitespace_nowrap()
                                                .text_color(rgb(0xe5eef7))
                                                .child(value),
                                        )
                                })),
                        ),
                ),
        ]
    }

    fn gpu_panels(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let percents = self.metric_percents();
        let adapters: Vec<GpuAdapterUsage> = self
            .snapshot
            .as_ref()
            .map(|s| s.gpu_adapters.clone())
            .unwrap_or_default();
        let selected = adapters
            .iter()
            .find(|adapter| adapter.adapter_index == self.performance.gpu_adapter)
            .or(adapters.first())
            .cloned();
        let engine_history = |adapter_index: usize, name: &str| -> Vec<f32> {
            self.adapter_history
                .iter()
                .map(|sample| {
                    sample
                        .gpus
                        .iter()
                        .find(|gpu| gpu.adapter_index == adapter_index)
                        .and_then(|gpu| gpu.engines.iter().find(|engine| engine.name == name))
                        .map(|engine| engine.utilization_percent)
                        .unwrap_or(0.)
                })
                .collect()
        };
        let mut panel = card()
            .flex_none()
            .p(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading("GPU Engines"))
                    .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(percent(percents[1]))),
            );
        if adapters.is_empty() {
            panel = panel.child(
                div()
                    .mt(px(12.))
                    .p(px(12.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .bg(alpha(0x000000, 0.1))
                    .text_color(rgb(MUTED))
                    .child("GPU engine sampling unavailable"),
            );
        } else {
            let selected_index = selected.as_ref().map(|a| a.adapter_index);
            panel = panel.child(
                div()
                    .flex()
                    .gap(px(4.))
                    .mt(px(8.))
                    .border_b_1()
                    .border_color(alpha(0xffffff, 0.08))
                    .children(adapters.iter().map(|adapter| {
                        let active = Some(adapter.adapter_index) == selected_index;
                        let index = adapter.adapter_index;
                        div()
                            .id(("gpu-adapter", index))
                            .flex()
                            .flex_col()
                            .min_w(px(96.))
                            .px(px(10.))
                            .py(px(6.))
                            .cursor_pointer()
                            .border_b_2()
                            .border_color(if active { rgb(CYAN).into() } else { alpha(0, 0.) })
                            .text_color(if active { rgb(0xe5eef7) } else { rgb(MUTED) })
                            .child(adapter.name.clone())
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(CYAN))
                                    .child(percent(adapter.utilization_percent)),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.performance.gpu_adapter = index;
                                cx.notify();
                            }))
                    })),
            );
            if let Some(adapter) = selected {
                panel = panel.child(
                    div()
                        .mt(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .mb(px(6.))
                                .child(adapter.name.clone())
                                .child(div().text_color(rgb(CYAN)).child(percent(adapter.utilization_percent))),
                        )
                        .child(div().flex().flex_col().gap(px(6.)).children(
                            adapter.engines.chunks(2).map(|pair| {
                                div().flex().gap(px(6.)).children((0..2).map(|slot| {
                                    let cell = div().flex_1().min_w_0();
                                    match pair.get(slot) {
                                        Some(engine) => cell
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .mb(px(4.))
                                                    .text_size(px(11.))
                                                    .child(engine.name.clone())
                                                    .child(
                                                        div()
                                                            .text_color(rgb(MUTED))
                                                            .child(percent(engine.utilization_percent)),
                                                    ),
                                            )
                                            .child(div().h(px(32.)).child(
                                                chart_box(
                                                    &engine_history(adapter.adapter_index, &engine.name),
                                                    CYAN,
                                                    (24., 18.),
                                                    (8. / 64., 4. / 64.),
                                                )
                                                .size_full(),
                                            )),
                                        None => cell,
                                    }
                                }))
                            }),
                        )),
                );
            }
        }
        vec![
            self.monitor(1, "GPU", "GPU engine utilization".into(), percent(percents[1])),
            panel,
        ]
    }

    fn memory_panels(&self) -> Vec<Div> {
        let percents = self.metric_percents();
        let details = self.metric_details();
        let Some(snapshot) = &self.snapshot else {
            return vec![];
        };
        let memory = &snapshot.memory_info;
        let value = |bytes: u64| plain_bytes(Some(bytes));
        let in_use = format!(
            "{}{}",
            value(memory.in_use_bytes),
            memory
                .compressed_bytes
                .map(|bytes| format!(" ({})", value(bytes)))
                .unwrap_or_default()
        );
        let stats = [
            ("In use (Compressed)", in_use),
            ("Available", value(memory.available_bytes)),
            (
                "Committed",
                format!("{}/{}", value(memory.committed_bytes), value(memory.commit_limit_bytes)),
            ),
            ("Cached", value(memory.cached_bytes)),
            ("Paged pool", value(memory.paged_pool_bytes)),
            ("Non-paged pool", value(memory.non_paged_pool_bytes)),
        ];
        let facts = [
            ("Installed:", plain_bytes(memory.installed_bytes)),
            (
                "Speed:",
                memory.speed_mhz.map(|s| format!("{s} MT/s")).unwrap_or_else(|| "Unavailable".into()),
            ),
            (
                "Slots used:",
                match (memory.slots_used, memory.slots_total) {
                    (Some(used), Some(total)) if used > 0 && total > 0 => format!("{used} of {total}"),
                    _ => "Unavailable".into(),
                },
            ),
            ("Form factor:", unavailable_or(memory.form_factor.clone())),
            ("Hardware reserved:", plain_bytes(memory.hardware_reserved_bytes)),
        ];
        vec![
            self.monitor(2, "Memory", details[2].clone(), percent(percents[2])),
            card()
                .flex_none()
                .p(px(16.))
                .text_size(px(13.))
                .text_color(rgb(0xffffff))
                .child(
                    div()
                        .flex()
                        .gap(px(32.))
                        .child(
                            div().flex().flex_wrap().flex_1().min_w_0().gap_x(px(32.)).gap_y(px(20.)).children(
                                stats.into_iter().map(|(label, value)| {
                                    div()
                                        .w(relative(0.47))
                                        .child(div().text_color(rgb(MUTED)).child(label))
                                        .child(
                                            div()
                                                .mt(px(4.))
                                                .text_size(px(20.))
                                                .line_height(px(20.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(value),
                                        )
                                }),
                            ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w(relative(0.3))
                                .min_w(px(220.))
                                .gap(px(10.))
                                .text_size(px(14.))
                                .children(facts.into_iter().map(|(label, value)| {
                                    div()
                                        .flex()
                                        .gap(px(20.))
                                        .child(div().w(px(130.)).flex_none().text_color(rgb(MUTED)).child(label))
                                        .child(div().font_weight(FontWeight::MEDIUM).child(value))
                                })),
                        ),
                ),
        ]
    }

    fn adapter_columns(width: f32) -> usize {
        if width >= 1536. {
            4
        } else if width >= 1280. {
            3
        } else {
            2
        }
    }

    fn adapter_grid(cards: Vec<Stateful<Div>>, columns: usize) -> Div {
        let mut rows = vec![];
        let mut iter = cards.into_iter();
        loop {
            let chunk: Vec<_> = iter.by_ref().take(columns).collect();
            if chunk.is_empty() {
                break;
            }
            rows.push(chunk);
        }
        div().flex().flex_col().gap(px(8.)).mt(px(12.)).children(rows.into_iter().map(|row| {
            let count = row.len();
            div().flex().gap(px(8.)).children(row.into_iter().map(|card| card.flex_1().min_w_0())).children(
                (count..columns).map(|_| div().flex_1().min_w_0()),
            )
        }))
    }

    fn adapter_card(
        &self,
        id: impl Into<ElementId>,
        selected: bool,
        accent: u32,
        title: Div,
        value: String,
        values: Vec<f32>,
        rows: Vec<(&'static str, String)>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_col()
            .p(px(8.))
            .rounded(px(4.))
            .border_1()
            .cursor_pointer()
            .border_color(if selected { rgb(accent).into() } else { alpha(0xffffff, 0.06) })
            .bg(if selected { alpha(0xffffff, 0.05) } else { alpha(0x000000, 0.1) })
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(8.))
                    .child(title)
                    .child(div().font_weight(FontWeight::BOLD).text_color(rgb(accent)).child(value)),
            )
            .child(
                div().mt(px(8.)).h(px(40.)).child(
                    chart_box(&values, accent, (24., 18.), (8. / 64., 4. / 64.)).size_full(),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .mt(px(8.))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .text_size(px(11.))
                    .children(rows.into_iter().map(|(label, value)| {
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(div().w(px(96.)).flex_none().text_color(rgb(MUTED)).child(label))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_color(rgb(0xe5eef7))
                                    .child(value),
                            )
                    })),
            )
    }

    fn network_panels(&mut self, width: f32, cx: &mut Context<Self>) -> Vec<Div> {
        let percents = self.metric_percents();
        let details = self.metric_details();
        let adapters: Vec<NetworkAdapterUsage> = self
            .snapshot
            .as_ref()
            .map(|s| s.network_adapters.clone())
            .unwrap_or_default();
        let selected = adapters
            .iter()
            .find(|a| a.adapter_index == self.performance.network_adapter)
            .or(adapters.first())
            .map(|a| a.adapter_index);
        let traffic = |adapter: &NetworkAdapterUsage| adapter_bytes(adapter.receive_bytes_per_sec + adapter.send_bytes_per_sec);
        let mut panel = card().flex_none().p(px(12.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(heading("Network adapters"))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(format!("{} detected", adapters.len())),
                ),
        );
        if adapters.is_empty() {
            panel = panel.child(
                div()
                    .mt(px(12.))
                    .p(px(12.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .bg(alpha(0x000000, 0.1))
                    .text_color(rgb(MUTED))
                    .child("Network sampling unavailable"),
            );
        } else {
            let cards = adapters
                .iter()
                .map(|adapter| {
                    let index = adapter.adapter_index;
                    let maximum = self
                        .adapter_history
                        .iter()
                        .map(|sample| {
                            sample
                                .networks
                                .iter()
                                .find(|n| n.adapter_index == index)
                                .map(|n| n.receive_bytes_per_sec + n.send_bytes_per_sec)
                                .unwrap_or(0)
                        })
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    let values: Vec<f32> = self
                        .adapter_history
                        .iter()
                        .map(|sample| {
                            sample
                                .networks
                                .iter()
                                .find(|n| n.adapter_index == index)
                                .map(|n| (n.receive_bytes_per_sec + n.send_bytes_per_sec) as f32 / maximum as f32 * 100.)
                                .unwrap_or(0.)
                        })
                        .collect();
                    let join = |items: &Vec<String>| {
                        if items.is_empty() { "Unavailable".to_string() } else { items.join(", ") }
                    };
                    let title = div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_color(rgb(0xe5eef7))
                                .child(adapter.connection_name.clone().unwrap_or_else(|| adapter.name.clone())),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(if adapter.connection_name.is_some() {
                                    adapter.name.clone()
                                } else {
                                    adapter.adapter_type.clone().unwrap_or_else(|| "Network adapter".into())
                                }),
                        );
                    self.adapter_card(
                        ("network-adapter", index),
                        Some(index) == selected,
                        ORANGE,
                        title,
                        traffic(adapter),
                        values,
                        vec![
                            ("Traffic", traffic(adapter)),
                            ("Utilization", percent(adapter.utilization_percent)),
                            ("Receive", adapter_bytes(adapter.receive_bytes_per_sec)),
                            ("Send", adapter_bytes(adapter.send_bytes_per_sec)),
                            ("Link speed", link_speed(adapter.link_speed_bits_per_sec)),
                            ("Type", unavailable_or(adapter.adapter_type.clone())),
                            ("MAC", unavailable_or(adapter.mac_address.clone())),
                            ("IPv4", join(&adapter.ipv4_addresses)),
                            ("IPv6", join(&adapter.ipv6_addresses)),
                        ],
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.performance.network_adapter = index;
                        cx.notify();
                    }))
                })
                .collect();
            panel = panel.child(Self::adapter_grid(cards, Self::adapter_columns(width)));
        }
        vec![
            self.monitor(4, "Network", details[4].clone(), percent(percents[4])),
            panel,
        ]
    }

    fn disk_panels(&mut self, width: f32, cx: &mut Context<Self>) -> Vec<Div> {
        let percents = self.metric_percents();
        let details = self.metric_details();
        let mut drives: Vec<DiskDriveUsage> = self
            .snapshot
            .as_ref()
            .map(|s| s.disk_drives.clone())
            .unwrap_or_default();
        let count = drives.len();
        if self.performance.sort_by_label {
            drives.sort_by(|a, b| {
                let left = a.labels.first().cloned().unwrap_or_default();
                let right = b.labels.first().cloned().unwrap_or_default();
                match (left.is_empty(), right.is_empty()) {
                    (true, false) => std::cmp::Ordering::Greater,
                    (false, true) => std::cmp::Ordering::Less,
                    _ => left.to_lowercase().cmp(&right.to_lowercase()).then(a.disk_index.cmp(&b.disk_index)),
                }
            });
        } else {
            drives.sort_by_key(|drive| drive.disk_index);
        }
        let selected = drives
            .iter()
            .find(|d| d.disk_index == self.performance.disk_index)
            .or(drives.first())
            .map(|d| d.disk_index);
        let sort = self.select(
            "disk-sort",
            if self.performance.sort_by_label { "Sort by label" } else { "Sort by index" },
            &["Sort by label", "Sort by index"],
            28.,
            cx,
            |this, index, cx| {
                this.performance.sort_by_label = index == 0;
                this.menu = None;
                cx.notify();
            },
        );
        let mut panel = card().flex_none().p(px(12.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(heading("Physical disks"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(format!("{count} detected")),
                        )
                        .child(sort),
                ),
        );
        if drives.is_empty() {
            panel = panel.child(
                div()
                    .mt(px(12.))
                    .p(px(12.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .bg(alpha(0x000000, 0.1))
                    .text_color(rgb(MUTED))
                    .child("Disk sampling unavailable"),
            );
        } else {
            let cards = drives
                .iter()
                .map(|drive| {
                    let index = drive.disk_index;
                    let values: Vec<f32> = self
                        .adapter_history
                        .iter()
                        .map(|sample| {
                            sample
                                .disks
                                .iter()
                                .find(|d| d.disk_index == index)
                                .map(|d| d.active_time_percent)
                                .unwrap_or(0.)
                        })
                        .collect();
                    let labels = if drive.labels.is_empty() {
                        "Unavailable".to_string()
                    } else {
                        drive.labels.join(", ")
                    };
                    let title = div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .flex()
                                .gap(px(4.))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_color(rgb(0xe5eef7))
                                .child(format!("Disk {index}"))
                                .when(!drive.labels.is_empty(), |row| {
                                    row.child(div().text_color(rgb(GREEN)).child(drive.labels.join(", ")))
                                }),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(drive.name.clone()),
                        );
                    self.adapter_card(
                        ("physical-disk", index),
                        Some(index) == selected,
                        GREEN,
                        title,
                        percent(drive.active_time_percent),
                        values,
                        vec![
                            ("Active time", percent(drive.active_time_percent)),
                            (
                                "Average response time",
                                format!("{:.0} ms", drive.average_response_time_ms.max(0.)),
                            ),
                            ("Read speed", format!("{}/s", disk_bytes(Some(drive.read_bytes_per_sec)))),
                            ("Write speed", format!("{}/s", disk_bytes(Some(drive.write_bytes_per_sec)))),
                            ("Volumes", labels),
                            ("Capacity", disk_bytes(drive.capacity_bytes)),
                            ("Formatted", disk_bytes(drive.formatted_bytes)),
                            ("System disk", yes_no(drive.system_disk)),
                            ("Page file", yes_no(drive.page_file)),
                            ("Type", unavailable_or(drive.disk_type.clone())),
                        ],
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.performance.disk_index = index;
                        cx.notify();
                    }))
                })
                .collect();
            panel = panel.child(Self::adapter_grid(cards, Self::adapter_columns(width)));
        }
        vec![
            self.monitor(3, "Disk", details[3].clone(), percent(percents[3])),
            panel,
        ]
    }
}

fn side_nav(
    width: f32,
    percents: &[f32; 5],
    details: &[String; 5],
    selected: usize,
    cx: &mut Context<Prism>,
) -> Div {
    card()
        .flex_none()
        .w(px(if width < 1040. { 168. } else { 214. }))
        .h_full()
        .min_h_0()
        .p(px(8.))
        .children(NAV_ORDER.iter().map(|(metric, label, icon)| {
            let metric = *metric;
            let active = selected == metric;
            div()
                .id(("performance-nav", metric))
                .flex()
                .items_center()
                .gap(px(8.))
                .mb(px(6.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(5.))
                .border_1()
                .cursor_pointer()
                .border_color(if active { alpha(BLUE, 0.34) } else { alpha(0, 0.) })
                .bg(if active { alpha(BLUE, 0.14) } else { alpha(0, 0.) })
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .w(px(22.))
                        .flex_none()
                        .child(icon_view(icon, 20., rgb(ACCENTS[metric]))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .min_w_0()
                        .child(div().font_weight(FontWeight::BOLD).child(*label))
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(px(10.))
                                .text_color(rgb(0x9eacba))
                                .child(format!("{} · {}", percent(percents[metric]), details[metric])),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.performance.selected = metric;
                    cx.notify();
                }))
        }))
}
