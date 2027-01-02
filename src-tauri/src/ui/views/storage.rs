use crate::{
    models::*,
    ui::{
        fmt,
        kit::*,
        platform,
        theme::*,
        view_models::StorageViewModel,
        views::common::{chip, dialog_backdrop, stat_card},
    },
};
use gaf::Color;
use std::{collections::HashSet, path::Path, rc::Rc};

fn usage_percent(volume: Option<&DiskVolumeUsage>) -> f32 {
    match volume {
        Some(volume) if volume.total_bytes > 0 => {
            ((volume.total_bytes - volume.free_bytes.min(volume.total_bytes)) as f32
                / volume.total_bytes as f32
                * 100.)
                .clamp(0., 100.)
        }
        _ => 0.,
    }
}

fn square_button(id: String, icon_name: &str, size: f32, warn: bool) -> El {
    let color = if warn { ORANGE } else { BLUE };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(4.))
        .border_1()
        .border_color(if warn {
            alpha(0xff9a2e, 0.42)
        } else {
            border()
        })
        .bg(if warn {
            alpha(0xff9a2e, 0.1)
        } else {
            alpha(0x0a1621, 0.72)
        })
        .cursor_pointer()
        .hover(|style| style.bg(alpha(0xffffff, 0.06)))
        .child(icon_view(
            icon_name,
            if size > 30. { 16. } else { 14. },
            rgb(color),
        ))
}

fn reveal_button(id: String, icon_name: &str, size: f32, path: String) -> El {
    square_button(id, icon_name, size, false)
        .on_click(move |_, _| platform::reveal_path(Path::new(&path)))
}

fn clean_button(
    vm: &Rc<StorageViewModel>,
    id: String,
    size: f32,
    insight: &DiskUsageInsight,
) -> El {
    let vm = vm.clone();
    let insight = insight.clone();
    square_button(id, "stars", size, true).on_click(move |_, _| vm.request_clean_insight(&insight))
}

fn tag(label: &str, color: u32, fill: Color) -> El {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(4.))
        .text_size(px(11.))
        .text_color(rgb(color))
        .bg(fill)
        .child(label)
}

fn category_tag(insight: &DiskUsageInsight) -> El {
    if insight.category == "Apps over 1 GB" {
        tag(&insight.category, ORANGE, alpha(0xff9a2e, 0.14))
    } else {
        tag(&insight.category, MUTED, alpha(0xffffff, 0.06))
    }
}

fn safety_tag(insight: &DiskUsageInsight) -> El {
    if insight.safe_to_clean {
        tag("Safe", GREEN, alpha(GREEN, 0.14))
    } else {
        tag("Inspect", ORANGE, alpha(0xff9a2e, 0.14))
    }
}

fn checkbox_box(selected: bool) -> El {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(20.))
        .rounded(px(4.))
        .border_1()
        .border_color(border())
        .when(selected, |mark| {
            mark.bg(rgb(0x1596ff))
                .child(icon_view("check", 12., rgb(0xffffff)))
        })
}

fn card_title(value: &str) -> El {
    div()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .text_size(px(13.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(0xe6f0fa))
        .child(value)
}

fn card_path(value: &str) -> El {
    div()
        .mt(px(4.))
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .text_color(rgb(MUTED))
        .child(value)
}

fn row_card() -> El {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(alpha(0xffffff, 0.06))
        .bg(alpha(0x101f2d, 0.42))
}

fn empty_card(message: &str) -> El {
    div()
        .p(px(20.))
        .flex()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(alpha(0xffffff, 0.06))
        .bg(alpha(0x101f2d, 0.42))
        .text_color(rgb(MUTED))
        .child(message)
}

fn empty_row(message: &str) -> El {
    div()
        .py(px(32.))
        .flex()
        .justify_center()
        .text_color(rgb(MUTED))
        .child(message)
}

fn column(cell: El, width: Option<f32>, right: bool) -> El {
    let cell = if right {
        cell.flex().justify_end()
    } else {
        cell
    };
    match width {
        Some(width) => cell.w(px(width)).flex_none(),
        None => cell.flex_1().min_w_0(),
    }
}

fn head_cell(label: &str, width: Option<f32>, right: bool) -> El {
    let cell = div()
        .px(px(12.))
        .py(px(8.))
        .text_color(rgb(MUTED))
        .font_weight(FontWeight::MEDIUM)
        .child(label);
    column(cell, width, right)
}

fn text_cell(value: &str, width: Option<f32>, color: u32, right: bool) -> El {
    let cell = div()
        .px(px(12.))
        .py(px(8.))
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .text_color(rgb(color))
        .child(value);
    column(cell, width, right)
}

fn tag_cell(width: f32, content: El) -> El {
    div().w(px(width)).flex_none().px(px(12.)).child(content)
}

fn table_row() -> El {
    div()
        .flex()
        .items_center()
        .border_t_1()
        .border_color(alpha(0xffffff, 0.06))
}

fn big_spinner() -> El {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(44.))
        .rounded_full()
        .border_1()
        .border_color(alpha(BLUE, 0.28))
        .bg(alpha(BLUE, 0.1))
        .child(icon_view("arrow-repeat", 22., rgb(BLUE)).spinning())
}

pub fn view(vm: &Rc<StorageViewModel>, cx: &mut Cx) -> El {
    let scan = vm.scan.get();
    let volumes: &[DiskVolumeUsage] = scan.as_ref().map(|s| s.volumes.as_slice()).unwrap_or(&[]);
    let current = vm.volume.get();
    let volume = volumes
        .iter()
        .find(|v| v.label == current)
        .or(volumes.first());
    let targets: Vec<&DiskCleanupTarget> = scan
        .iter()
        .flat_map(|s| s.targets.iter())
        .filter(|t| t.exists || t.bytes > 0)
        .collect();
    let insights: &[DiskUsageInsight] = scan
        .as_ref()
        .map(|s| s.usage_insights.as_slice())
        .unwrap_or(&[]);
    let volume_label = volume.map(|v| v.label.as_str());

    let detail_card = card()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .child(
            details_top(vm, &targets, insights, volume_label)
                .flex_none()
                .border_b_1()
                .border_color(border()),
        )
        .child(
            div()
                .id("storage-details-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(8.))
                .child(details_body(vm, cx, &targets, insights)),
        );

    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .gap(px(10.))
        .px(px(10.))
        .py(px(12.))
        .child(header(vm, volume))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .child(detail_card)
                .child(volumes_aside(vm, volumes, volume_label)),
        )
}

fn header(vm: &Rc<StorageViewModel>, volume: Option<&DiskVolumeUsage>) -> El {
    let scan = vm.scan.get();
    let selected = vm.selected.get();
    let all_targets = || scan.iter().flat_map(|s| s.targets.iter());
    let cleanable: u64 = all_targets().map(|t| t.bytes).sum();
    let selected_bytes: u64 = all_targets()
        .filter(|t| selected.contains(&t.id))
        .map(|t| t.bytes)
        .sum();
    let used = usage_percent(volume);
    let loading = vm.loading.get();
    let cleaning = vm.cleaning.get();
    let has_selection = !selected.is_empty();
    let released = vm.released.get();
    let skipped = vm.skipped.get();
    let error = vm.error.get();
    let unavailable = || "Unavailable".to_string();

    let stats = [
        stat_card(
            "Selected Volume",
            volume.map(|v| v.label.clone()).unwrap_or_else(unavailable),
            0xe6f0fa,
            volume
                .map(|v| {
                    if v.name.is_empty() {
                        "Local Disk"
                    } else {
                        v.name.as_str()
                    }
                })
                .unwrap_or("No volume selected"),
            24.,
        ),
        stat_card(
            "Used",
            format!("{used:.0}%"),
            ORANGE,
            format!(
                "{} of {}",
                fmt::bytes_compact(
                    volume
                        .map(|v| v.total_bytes.saturating_sub(v.free_bytes))
                        .unwrap_or(0)
                ),
                volume
                    .map(|v| fmt::bytes_compact(v.total_bytes))
                    .unwrap_or_else(unavailable)
            ),
            24.,
        ),
        stat_card(
            "Free",
            volume
                .map(|v| fmt::bytes_compact(v.free_bytes))
                .unwrap_or_else(unavailable),
            GREEN,
            format!("{:.0}% available", 100. - used),
            24.,
        ),
        stat_card(
            "Cleanable",
            fmt::bytes_compact(cleanable),
            BLUE,
            format!("{} selected", fmt::bytes_compact(selected_bytes)),
            24.,
        ),
    ];

    let refresh = vm.clone();
    let clean = vm.clone();
    card()
        .flex_none()
        .gap(px(12.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.))
                .child(page_title(
                    "Storage",
                    "System drive usage and cleanup targets",
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .ml_auto()
                        .when_some(released, |row, bytes| {
                            row.child(chip(
                                format!("{} released", fmt::bytes_compact(bytes)),
                                GREEN,
                            ))
                        })
                        .when(skipped > 0, |row| {
                            row.child(chip(
                                format!("{} skipped", fmt::bytes_compact(skipped)),
                                ORANGE,
                            ))
                        })
                        .when(!error.is_empty(), |row| row.child(chip(&error, RED)))
                        .child(
                            button_base("storage-refresh")
                                .gap(px(8.))
                                .when(loading || cleaning, |button| {
                                    button.opacity(0.55).cursor_default()
                                })
                                .child(icon_view("arrow-clockwise", 12., rgb(0xcbd7e2)))
                                .child("Refresh")
                                .on_click(move |_, _| refresh.rescan()),
                        )
                        .child(
                            primary_button("storage-clean", Some("stars"), "Clean")
                                .when(!has_selection || cleaning, |button| {
                                    button.opacity(0.55).cursor_default()
                                })
                                .on_click(move |_, _| clean.request_clean_targets()),
                        ),
                ),
        )
        .child(div().flex().gap(px(10.)).children(stats))
        .child(
            div()
                .h(px(8.))
                .rounded_full()
                .overflow_hidden()
                .bg(alpha(0x7a99b5, 0.16))
                .child(
                    div()
                        .h_full()
                        .w(relative(used / 100.))
                        .rounded_full()
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(rgb(0x22ce74), 0.),
                            linear_color_stop(rgb(0xff9a2e), 1.),
                        )),
                ),
        )
}

fn tab_button(id: &str, label: &str, active: bool) -> El {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(32.))
        .px(px(12.))
        .cursor_pointer()
        .border_b_2()
        .border_color(if active { rgb(0x1596ff) } else { alpha(0, 0.) })
        .text_color(if active { rgb(0x1d9bff) } else { rgb(0xcbd7e2) })
        .hover(|style| style.bg(alpha(0xffffff, 0.06)))
        .child(label)
}

fn mode_button(id: &str, label: &str, active: bool) -> El {
    div()
        .id(id)
        .flex()
        .items_center()
        .px(px(12.))
        .cursor_pointer()
        .text_color(if active { rgb(0xffffff) } else { rgb(0xcbd7e2) })
        .when(active, |button| button.bg(rgb(0x1596ff)))
        .child(label)
}

fn details_top(
    vm: &Rc<StorageViewModel>,
    targets: &[&DiskCleanupTarget],
    insights: &[DiskUsageInsight],
    volume_label: Option<&str>,
) -> El {
    let insights_tab = vm.insights_tab.get();
    let table = vm.table.get();
    let volume = volume_label.unwrap_or("selected volume");
    let subtitle = if insights_tab {
        format!(
            "{} app, tool, and cache folders on {volume}",
            insights.len()
        )
    } else {
        format!("{} cleanup folders on {volume}", targets.len())
    };
    let total = if vm.loading.get() {
        "Scanning...".to_string()
    } else if insights_tab {
        fmt::bytes_compact(insights.iter().map(|i| i.bytes).sum())
    } else {
        fmt::bytes_compact(
            vm.scan
                .get()
                .iter()
                .flat_map(|s| s.targets.iter())
                .map(|t| t.bytes)
                .sum(),
        )
    };
    let select_tab = |insights_tab: bool| {
        let vm = vm.clone();
        move |_: &Event, _: &mut Cx| {
            vm.insights_tab.set(insights_tab);
        }
    };
    let select_mode = |table: bool| {
        let vm = vm.clone();
        move |_: &Event, _: &mut Cx| {
            vm.table.set(table);
        }
    };
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(12.))
        .pt(px(12.))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .child(
                    div()
                        .child(heading("Storage Details"))
                        .child(div().text_color(rgb(MUTED)).child(subtitle)),
                )
                .child(div().text_color(rgb(MUTED)).child(total)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(
                            tab_button("storage-tab-candidates", "Candidates", !insights_tab)
                                .on_click(select_tab(false)),
                        )
                        .child(
                            tab_button("storage-tab-insights", "Insights", insights_tab)
                                .on_click(select_tab(true)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .h(px(30.))
                        .overflow_hidden()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(border())
                        .bg(alpha(0x0a1621, 0.72))
                        .child(
                            mode_button("storage-cards", "Cards", !table)
                                .on_click(select_mode(false)),
                        )
                        .child(div().w(px(1.)).bg(border()))
                        .child(
                            mode_button("storage-table", "Table", table)
                                .on_click(select_mode(true)),
                        ),
                ),
        )
}

fn details_body(
    vm: &Rc<StorageViewModel>,
    cx: &Cx,
    targets: &[&DiskCleanupTarget],
    insights: &[DiskUsageInsight],
) -> El {
    let loading = vm.loading.get();
    if loading && vm.scan.get().is_none() {
        return div()
            .size_full()
            .min_h(px(320.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(big_spinner())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(heading("Loading Storage"))
                    .child(
                        div()
                            .mt(px(4.))
                            .text_color(rgb(MUTED))
                            .child("Scanning volumes and cleanup candidates."),
                    ),
            );
    }
    match (vm.insights_tab.get(), vm.table.get()) {
        (true, false) => {
            let columns = if cx.width() >= 1280. { 2 } else { 1 };
            insight_cards(vm, insights, columns, loading)
        }
        (true, true) => insight_table(vm, insights, loading),
        (false, false) => target_cards(vm, targets, loading),
        (false, true) => target_table(vm, targets, loading),
    }
}

fn insight_cards(
    vm: &Rc<StorageViewModel>,
    insights: &[DiskUsageInsight],
    columns: usize,
    loading: bool,
) -> El {
    let card = |index: usize, insight: &DiskUsageInsight| {
        row_card()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .min_w_0()
                            .child(card_title(&insight.name))
                            .child(category_tag(insight))
                            .child(safety_tag(insight))
                            .child(tag(
                                &fmt::bytes_compact(insight.bytes),
                                BLUE,
                                alpha(BLUE, 0.14),
                            )),
                    )
                    .child(card_path(&insight.path))
                    .child(
                        div()
                            .mt(px(4.))
                            .text_size(px(11.))
                            .text_color(rgb(0x9aacba))
                            .child(format!("{} {}", insight.description, insight.safety)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(reveal_button(
                        format!("insight-open-{index}"),
                        "box-arrow-up-right",
                        32.,
                        insight.path.clone(),
                    ))
                    .child(clean_button(
                        vm,
                        format!("insight-clean-{index}"),
                        32.,
                        insight,
                    )),
            )
    };
    let mut rows: Vec<El> = insights
        .chunks(columns)
        .enumerate()
        .map(|(row, chunk)| {
            div()
                .flex()
                .gap(px(8.))
                .children(chunk.iter().enumerate().map(|(column, insight)| {
                    card(row * columns + column, insight).flex_1().min_w_0()
                }))
                .children((chunk.len()..columns).map(|_| div().flex_1().min_w_0()))
        })
        .collect();
    if insights.is_empty() && !loading {
        rows.push(empty_card(
            "No app or cache usage insights found for this volume.",
        ));
    }
    div().flex().flex_col().gap(px(8.)).children(rows)
}

fn insight_table(vm: &Rc<StorageViewModel>, insights: &[DiskUsageInsight], loading: bool) -> El {
    let mut rows = vec![div()
        .flex()
        .child(head_cell("Name", Some(208.), false))
        .child(head_cell("Category", Some(136.), false))
        .child(head_cell("Safety", Some(120.), false))
        .child(head_cell("Size", Some(112.), true))
        .child(head_cell("Path", None, false))
        .child(head_cell("Detail", Some(112.), false))
        .child(head_cell("", Some(96.), true))];
    for (index, insight) in insights.iter().enumerate() {
        rows.push(
            table_row()
                .child(text_cell(&insight.name, Some(208.), 0xe6f0fa, false))
                .child(tag_cell(136., category_tag(insight)))
                .child(tag_cell(120., safety_tag(insight)))
                .child(text_cell(
                    &fmt::bytes_compact(insight.bytes),
                    Some(112.),
                    0xe6f0fa,
                    true,
                ))
                .child(text_cell(&insight.path, None, MUTED, false))
                .child(text_cell(&insight.description, Some(112.), 0x9aacba, false))
                .child(
                    div()
                        .w(px(96.))
                        .flex_none()
                        .px(px(12.))
                        .flex()
                        .justify_end()
                        .gap(px(6.))
                        .child(reveal_button(
                            format!("insight-t-open-{index}"),
                            "box-arrow-up-right",
                            28.,
                            insight.path.clone(),
                        ))
                        .child(clean_button(
                            vm,
                            format!("insight-t-clean-{index}"),
                            28.,
                            insight,
                        )),
                ),
        );
    }
    if insights.is_empty() && !loading {
        rows.push(empty_row(
            "No app or cache usage insights found for this volume.",
        ));
    }
    div().flex().flex_col().children(rows)
}

fn toggle_target(vm: &Rc<StorageViewModel>, id: &str) -> impl Fn(&Event, &mut Cx) {
    let vm = vm.clone();
    let id = id.to_owned();
    move |_, _| vm.toggle_target(&id)
}

fn target_cards(vm: &Rc<StorageViewModel>, targets: &[&DiskCleanupTarget], loading: bool) -> El {
    let chosen: HashSet<String> = vm.selected.get();
    let mut rows: Vec<El> = targets
        .iter()
        .enumerate()
        .map(|(index, target)| {
            let selected = chosen.contains(&target.id);
            row_card()
                .cursor_pointer()
                .when(selected, |card| card.bg(alpha(BLUE, 0.08)))
                .child(checkbox_box(selected))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(card_title(&target.name))
                                .child(tag(
                                    &fmt::bytes_compact(target.bytes),
                                    MUTED,
                                    alpha(0xffffff, 0.06),
                                )),
                        )
                        .child(card_path(&target.path))
                        .child(
                            div()
                                .mt(px(4.))
                                .text_size(px(11.))
                                .text_color(rgb(0x9aacba))
                                .child(&target.description),
                        ),
                )
                .child(reveal_button(
                    format!("target-open-{index}"),
                    "folder2-open",
                    32.,
                    target.path.clone(),
                ))
                .id(format!("target-card-{index}"))
                .on_click(toggle_target(vm, &target.id))
        })
        .collect();
    if targets.is_empty() && !loading {
        rows.push(empty_card("No cleanup folders found."));
    }
    div().flex().flex_col().gap(px(8.)).children(rows)
}

fn target_table(vm: &Rc<StorageViewModel>, targets: &[&DiskCleanupTarget], loading: bool) -> El {
    let chosen: HashSet<String> = vm.selected.get();
    let mut rows = vec![div()
        .flex()
        .child(head_cell("", Some(48.), false))
        .child(head_cell("Candidate", Some(208.), false))
        .child(head_cell("Size", Some(112.), true))
        .child(head_cell("Path", None, false))
        .child(head_cell("Detail", Some(136.), false))
        .child(head_cell("", Some(56.), true))];
    for (index, target) in targets.iter().enumerate() {
        let selected = chosen.contains(&target.id);
        rows.push(
            table_row()
                .id(format!("target-row-{index}"))
                .cursor_pointer()
                .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                .when(selected, |row| row.bg(alpha(BLUE, 0.08)))
                .child(tag_cell(48., checkbox_box(selected)))
                .child(text_cell(&target.name, Some(208.), 0xe6f0fa, false))
                .child(text_cell(
                    &fmt::bytes_compact(target.bytes),
                    Some(112.),
                    0xe6f0fa,
                    true,
                ))
                .child(text_cell(&target.path, None, MUTED, false))
                .child(text_cell(&target.description, Some(136.), 0x9aacba, false))
                .child(
                    div()
                        .w(px(56.))
                        .flex_none()
                        .px(px(12.))
                        .flex()
                        .justify_end()
                        .child(reveal_button(
                            format!("target-t-open-{index}"),
                            "folder2-open",
                            28.,
                            target.path.clone(),
                        )),
                )
                .on_click(toggle_target(vm, &target.id)),
        );
    }
    if targets.is_empty() && !loading {
        rows.push(empty_row("No cleanup folders found."));
    }
    div().flex().flex_col().children(rows)
}

fn volumes_aside(
    vm: &Rc<StorageViewModel>,
    volumes: &[DiskVolumeUsage],
    volume_label: Option<&str>,
) -> El {
    let volume_cards = volumes.iter().enumerate().map(|(index, v)| {
        let vm = vm.clone();
        let label = v.label.clone();
        let active = volume_label == Some(v.label.as_str());
        let free = 100. - usage_percent(Some(v));
        div()
            .id(format!("volume-{index}"))
            .flex()
            .flex_col()
            .p(px(12.))
            .rounded(px(6.))
            .border_1()
            .cursor_pointer()
            .border_color(if active {
                rgb(0x1596ff)
            } else {
                alpha(0xffffff, 0.06)
            })
            .bg(if active {
                alpha(BLUE, 0.12)
            } else {
                alpha(0x101f2d, 0.42)
            })
            .hover(|style| style.bg(alpha(0xffffff, 0.06)))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xe6f0fa))
                                    .child(&v.label),
                            )
                            .child(
                                div()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_color(rgb(MUTED))
                                    .child(if v.name.is_empty() {
                                        "Local Disk"
                                    } else {
                                        v.name.as_str()
                                    }),
                            ),
                    )
                    .when(v.system_drive, |row| {
                        row.child(tag("System", BLUE, alpha(BLUE, 0.14)))
                    }),
            )
            .child(
                div()
                    .mt(px(12.))
                    .h(px(6.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(alpha(0x7a99b5, 0.16))
                    .child(
                        div()
                            .h_full()
                            .w(relative(free / 100.))
                            .rounded_full()
                            .bg(rgb(0x22ce74)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .mt(px(8.))
                    .text_size(px(11.))
                    .child(key_value("Free", fmt::bytes_compact(v.free_bytes)))
                    .child(key_value("Total", fmt::bytes_compact(v.total_bytes))),
            )
            .on_click(move |_, _| {
                vm.volume.set(label.clone());
            })
    });
    let snapshot = vm.monitor.snapshot();
    let drive_cards =
        snapshot
            .iter()
            .flat_map(|s| s.disk_drives.iter())
            .map(|drive| {
                div()
                    .flex()
                    .flex_col()
                    .p(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .bg(alpha(0x101f2d, 0.42))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xe6f0fa))
                                            .child(format!("Disk {}", drive.disk_index)),
                                    )
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_color(rgb(MUTED))
                                            .child(&drive.name),
                                    ),
                            )
                            .child(div().text_color(rgb(GREEN)).child(format!(
                                "{:.0}%",
                                drive.active_time_percent.clamp(0., 100.)
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .mt(px(8.))
                            .text_size(px(11.))
                            .child(key_value(
                                "Read",
                                format!("{}/s", fmt::bytes_compact(drive.read_bytes_per_sec)),
                            ))
                            .child(key_value(
                                "Write",
                                format!("{}/s", fmt::bytes_compact(drive.write_bytes_per_sec)),
                            )),
                    )
            });
    card()
        .flex_none()
        .w(px(330.))
        .min_h_0()
        .overflow_hidden()
        .child(
            div()
                .flex_none()
                .p(px(12.))
                .border_b_1()
                .border_color(border())
                .child(heading("Volumes"))
                .child(
                    div()
                        .text_color(rgb(MUTED))
                        .child(format!("{} fixed drives", volumes.len())),
                ),
        )
        .child(
            div()
                .id("volumes-scroll")
                .flex()
                .flex_col()
                .gap(px(8.))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(8.))
                .children(volume_cards)
                .children(drive_cards),
        )
}

/// Covers the window while folders are being cleaned.
pub fn overlay(vm: &Rc<StorageViewModel>) -> Option<El> {
    if !vm.cleaning.get() {
        return None;
    }
    let volume = vm.volume.get();
    let volume = if volume.is_empty() {
        "the selected volume"
    } else {
        volume.as_str()
    };
    Some(
        dialog_backdrop().child(
            popup()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .w(px(360.))
                .p(px(20.))
                .child(big_spinner())
                .child(heading("Cleaning Storage"))
                .child(div().text_color(rgb(MUTED)).child(format!(
                    "Removing selected cleanup candidates from {volume}."
                ))),
        ),
    )
}
