use super::common::*;
use super::*;
use crate::ui::theme::*;

#[derive(Default)]
pub struct State {
    pub scan: Option<DiskCleanupScan>,
    pub loading: bool,
    pub cleaning: bool,
    pub error: String,
    pub released: Option<u64>,
    pub skipped: u64,
    pub volume: String,
    pub selected: HashSet<String>,
    pub insights_tab: bool,
    pub table: bool,
}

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

fn square_button(id: impl Into<ElementId>, icon_name: &'static str, size: f32, warn: bool) -> Stateful<Div> {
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
        .border_color(if warn { alpha(0xff9a2e, 0.42) } else { border() })
        .bg(if warn { alpha(0xff9a2e, 0.1) } else { alpha(0x0a1621, 0.72) })
        .cursor_pointer()
        .hover(|style| style.bg(alpha(0xffffff, 0.06)))
        .child(icon_view(icon_name, if size > 30. { 16. } else { 14. }, rgb(color)))
}

fn tag(text: String, color: u32, fill: Hsla) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(4.))
        .text_size(px(11.))
        .text_color(rgb(color))
        .bg(fill)
        .child(text)
}

impl Prism {
    pub(super) fn load_storage(&mut self, cx: &mut Context<Self>) {
        self.storage.loading = true;
        self.storage.error.clear();
        self.job_result(cx, |_| commands::get_disk_cleanup_scan(), |this, result, _| {
            this.storage.loading = false;
            match result {
                Ok(scan) => {
                    let keep = scan.volumes.iter().any(|v| v.label == this.storage.volume);
                    if !keep {
                        this.storage.volume = scan
                            .volumes
                            .iter()
                            .find(|v| v.system_drive)
                            .or(scan.volumes.first())
                            .map(|v| v.label.clone())
                            .unwrap_or_default();
                    }
                    this.storage.selected.retain(|id| scan.targets.iter().any(|t| &t.id == id));
                    this.storage.scan = Some(scan);
                }
                Err(error) => this.storage.error = error.message,
            }
        });
    }

    pub(super) fn clean_targets(&mut self, cx: &mut Context<Self>) {
        let target_ids: Vec<String> = self.storage.selected.iter().cloned().collect();
        self.storage.cleaning = true;
        self.storage.error.clear();
        self.job_result(cx, move |_| commands::clean_disk(DiskCleanupRequest { target_ids }), |this, result, cx| {
            this.storage.cleaning = false;
            match result {
                Ok(done) => {
                    this.storage.released = Some(done.released_bytes);
                    this.storage.skipped = done.skipped_bytes;
                    this.storage.selected.clear();
                    this.load_storage(cx);
                }
                Err(error) => this.storage.error = error.message,
            }
        });
    }

    pub(super) fn clean_insight(&mut self, insight_id: String, cx: &mut Context<Self>) {
        self.storage.cleaning = true;
        self.storage.error.clear();
        self.job_result(
            cx,
            move |_| commands::clean_disk_usage_insight(DiskUsageInsightCleanupRequest { insight_id }),
            |this, result, cx| {
                this.storage.cleaning = false;
                match result {
                    Ok(done) => {
                        this.storage.released = Some(done.released_bytes);
                        this.storage.skipped = done.skipped_bytes;
                        this.load_storage(cx);
                    }
                    Err(error) => this.storage.error = error.message,
                }
            },
        );
    }

    fn visible_targets(&self) -> Vec<DiskCleanupTarget> {
        self.storage
            .scan
            .as_ref()
            .map(|scan| scan.targets.iter().filter(|t| t.exists || t.bytes > 0).cloned().collect())
            .unwrap_or_default()
    }

    fn request_clean_targets(&mut self) {
        if self.storage.selected.is_empty() || self.storage.cleaning {
            return;
        }
        self.confirm = Some(Confirm {
            heading: "Clean storage",
            title: format!("Clean {} selected folders?", self.storage.selected.len()),
            message: "This permanently removes the contents of the selected cleanup folders.".into(),
            detail: None,
            label: "Clean".into(),
            icon: "stars",
            color: 0xff9a2e,
            action: ConfirmAction::CleanTargets,
        });
    }

    fn request_clean_insight(&mut self, insight: &DiskUsageInsight) {
        self.confirm = Some(Confirm {
            heading: "Clean folder",
            title: format!("Clean {}?", insight.name),
            message: format!(
                "This removes the contents of the folder and may release {}.",
                fmt::bytes_compact(insight.bytes)
            ),
            detail: Some(insight.path.clone()),
            label: "Clean".into(),
            icon: "stars",
            color: 0xff9a2e,
            action: ConfirmAction::CleanInsight(insight.id.clone()),
        });
    }

    fn checkbox_box(selected: bool) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(20.))
            .rounded(px(4.))
            .border_1()
            .border_color(border())
            .when(selected, |box_| box_.bg(rgb(0x1596ff)).child(icon_view("check", 12., rgb(0xffffff))))
    }

    pub(super) fn render_storage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let width = f32::from(window.bounds().size.width);
        let scan = self.storage.scan.clone();
        let volumes = scan.as_ref().map(|s| s.volumes.clone()).unwrap_or_default();
        let volume = volumes.iter().find(|v| v.label == self.storage.volume).or(volumes.first()).cloned();
        let targets = self.visible_targets();
        let insights = scan.as_ref().map(|s| s.usage_insights.clone()).unwrap_or_default();
        let cleanable: u64 = scan.as_ref().map(|s| s.targets.iter().map(|t| t.bytes).sum()).unwrap_or(0);
        let selected_bytes: u64 = scan
            .as_ref()
            .map(|s| s.targets.iter().filter(|t| self.storage.selected.contains(&t.id)).map(|t| t.bytes).sum())
            .unwrap_or(0);
        let insight_bytes: u64 = insights.iter().map(|i| i.bytes).sum();
        let used = usage_percent(volume.as_ref());
        let loading = self.storage.loading;
        let cleaning = self.storage.cleaning;
        let has_selection = !self.storage.selected.is_empty();
        let volume_label = volume.as_ref().map(|v| v.label.clone());
        let stats = vec![
            stat_card(
                "Selected Volume",
                volume_label.clone().unwrap_or_else(|| "Unavailable".into()),
                0xe6f0fa,
                volume.as_ref().map(|v| if v.name.is_empty() { "Local Disk".into() } else { v.name.clone() }).unwrap_or_else(|| "No volume selected".into()),
                24.,
            ),
            stat_card(
                "Used",
                format!("{used:.0}%"),
                ORANGE,
                format!(
                    "{} of {}",
                    fmt::bytes_compact(volume.as_ref().map(|v| v.total_bytes.saturating_sub(v.free_bytes)).unwrap_or(0)),
                    volume.as_ref().map(|v| fmt::bytes_compact(v.total_bytes)).unwrap_or_else(|| "Unavailable".into())
                ),
                24.,
            ),
            stat_card(
                "Free",
                volume.as_ref().map(|v| fmt::bytes_compact(v.free_bytes)).unwrap_or_else(|| "Unavailable".into()),
                GREEN,
                format!("{:.0}% available", 100. - used),
                24.,
            ),
            stat_card("Cleanable", fmt::bytes_compact(cleanable), BLUE, format!("{} selected", fmt::bytes_compact(selected_bytes)), 24.),
        ];
        let header = card()
            .flex_none()
            .gap(px(12.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(page_title("Storage", "System drive usage and cleanup targets"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .ml_auto()
                            .when_some(self.storage.released, |row, bytes| {
                                row.child(chip(format!("{} released", fmt::bytes_compact(bytes)), GREEN))
                            })
                            .when(self.storage.skipped > 0, |row| {
                                row.child(chip(format!("{} skipped", fmt::bytes_compact(self.storage.skipped)), ORANGE))
                            })
                            .when(!self.storage.error.is_empty(), |row| row.child(chip(self.storage.error.clone(), RED)))
                            .child(
                                button_base("storage-refresh")
                                    .gap(px(8.))
                                    .when(loading || cleaning, |button| button.opacity(0.55).cursor_default())
                                    .child(icon_view("arrow-clockwise", 12., rgb(0xcbd7e2)))
                                    .child("Refresh")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.storage.loading && !this.storage.cleaning {
                                            this.storage.released = None;
                                            this.storage.skipped = 0;
                                            this.load_storage(cx);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                primary_button("storage-clean", Some("stars"), "Clean")
                                    .when(!has_selection || cleaning, |button| button.opacity(0.55).cursor_default())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request_clean_targets();
                                        cx.notify();
                                    })),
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
                        div().h_full().w(relative(used / 100.)).rounded_full().bg(linear_gradient(
                            90.,
                            linear_color_stop(rgb(0x22ce74), 0.),
                            linear_color_stop(rgb(0xff9a2e), 1.),
                        )),
                    ),
            );
        let tab_button = |id: &'static str, label: &'static str, active: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .h(px(32.))
                .px(px(12.))
                .cursor_pointer()
                .border_b_2()
                .border_color(if active { rgb(0x1596ff).into() } else { alpha(0, 0.) })
                .text_color(if active { rgb(0x1d9bff) } else { rgb(0xcbd7e2) })
                .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                .child(label)
        };
        let mode_button = |id: &'static str, label: &'static str, active: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .px(px(12.))
                .cursor_pointer()
                .text_color(if active { rgb(0xffffff) } else { rgb(0xcbd7e2) })
                .when(active, |button| button.bg(rgb(0x1596ff)))
                .child(label)
        };
        let insights_tab = self.storage.insights_tab;
        let table_mode = self.storage.table;
        let detail_subtitle = if insights_tab {
            format!(
                "{} app, tool, and cache folders on {}",
                insights.len(),
                volume_label.clone().unwrap_or_else(|| "selected volume".into())
            )
        } else {
            format!(
                "{} cleanup folders on {}",
                targets.len(),
                volume_label.clone().unwrap_or_else(|| "selected volume".into())
            )
        };
        let top = div()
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
                            .child(div().text_color(rgb(MUTED)).child(detail_subtitle)),
                    )
                    .child(div().text_color(rgb(MUTED)).child(if loading {
                        "Scanning...".to_string()
                    } else if insights_tab {
                        fmt::bytes_compact(insight_bytes)
                    } else {
                        fmt::bytes_compact(cleanable)
                    })),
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
                            .child(tab_button("storage-tab-candidates", "Candidates", !insights_tab).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.storage.insights_tab = false;
                                    cx.notify();
                                }),
                            ))
                            .child(tab_button("storage-tab-insights", "Insights", insights_tab).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.storage.insights_tab = true;
                                    cx.notify();
                                }),
                            )),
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
                            .child(mode_button("storage-cards", "Cards", !table_mode).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.storage.table = false;
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div().w(px(1.)).bg(border()),
                            )
                            .child(mode_button("storage-table", "Table", table_mode).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.storage.table = true;
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        let body: AnyElement = if loading && scan.is_none() {
            div()
                .size_full()
                .min_h(px(320.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.))
                        .rounded_full()
                        .border_1()
                        .border_color(alpha(BLUE, 0.28))
                        .bg(alpha(BLUE, 0.1))
                        .child(
                            icon_view("arrow-repeat", 22., rgb(BLUE)).with_animation(
                                "storage-loading",
                                Animation::new(Duration::from_secs(1)).repeat(),
                                |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(heading("Loading Storage"))
                        .child(div().mt(px(4.)).text_color(rgb(MUTED)).child("Scanning volumes and cleanup candidates.")),
                )
                .into_any_element()
        } else {
            let empty = |text: &'static str| {
                div()
                    .p(px(20.))
                    .flex()
                    .justify_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .bg(alpha(0x101f2d, 0.42))
                    .text_color(rgb(MUTED))
                    .child(text)
            };
            let row_card = || {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .p(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.06))
                    .bg(alpha(0x101f2d, 0.42))
            };
            let list: Div = if insights_tab && !table_mode {
                let columns = if width >= 1280. { 2 } else { 1 };
                let cards: Vec<Div> = insights
                    .iter()
                    .enumerate()
                    .map(|(index, insight)| {
                        let path = insight.path.clone();
                        let for_clean = insight.clone();
                        let over = insight.category == "Apps over 1 GB";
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
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0xe6f0fa))
                                                    .child(insight.name.clone()),
                                            )
                                            .child(if over {
                                                tag(insight.category.clone(), ORANGE, alpha(0xff9a2e, 0.14))
                                            } else {
                                                tag(insight.category.clone(), MUTED, alpha(0xffffff, 0.06))
                                            })
                                            .child(if insight.safe_to_clean {
                                                tag("Safe".into(), GREEN, alpha(GREEN, 0.14))
                                            } else {
                                                tag("Inspect".into(), ORANGE, alpha(0xff9a2e, 0.14))
                                            })
                                            .child(tag(fmt::bytes_compact(insight.bytes), BLUE, alpha(BLUE, 0.14))),
                                    )
                                    .child(
                                        div()
                                            .mt(px(4.))
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_color(rgb(MUTED))
                                            .child(insight.path.clone()),
                                    )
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
                                    .child(square_button(("insight-open", index), "box-arrow-up-right", 32., false).on_click(
                                        move |_, _, cx| cx.reveal_path(std::path::Path::new(&path)),
                                    ))
                                    .child(square_button(("insight-clean", index), "stars", 32., true).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.request_clean_insight(&for_clean);
                                            cx.notify();
                                        }),
                                    )),
                            )
                    })
                    .collect();
                let mut rows = vec![];
                let mut iter = cards.into_iter();
                loop {
                    let chunk: Vec<_> = iter.by_ref().take(columns).collect();
                    if chunk.is_empty() {
                        break;
                    }
                    let count = chunk.len();
                    rows.push(
                        div()
                            .flex()
                            .gap(px(8.))
                            .children(chunk.into_iter().map(|c| c.flex_1().min_w_0()))
                            .children((count..columns).map(|_| div().flex_1().min_w_0())),
                    );
                }
                if insights.is_empty() && !loading {
                    rows.push(empty("No app or cache usage insights found for this volume."));
                }
                div().flex().flex_col().gap(px(8.)).children(rows)
            } else if insights_tab {
                let head = |text: &'static str, width: Option<f32>, right: bool| {
                    let cell = div().px(px(12.)).py(px(8.)).text_color(rgb(MUTED)).font_weight(FontWeight::MEDIUM).child(text);
                    let cell = if right { cell.flex().justify_end() } else { cell };
                    match width {
                        Some(width) => cell.w(px(width)).flex_none(),
                        None => cell.flex_1().min_w_0(),
                    }
                };
                let cell = |child: String, width: Option<f32>, color: u32, right: bool| {
                    let element = div()
                        .px(px(12.))
                        .py(px(8.))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_color(rgb(color))
                        .child(child);
                    let element = if right { element.flex().justify_end() } else { element };
                    match width {
                        Some(width) => element.w(px(width)).flex_none(),
                        None => element.flex_1().min_w_0(),
                    }
                };
                let mut rows = vec![div().flex().child(head("Name", Some(208.), false)).child(head("Category", Some(136.), false)).child(head("Safety", Some(120.), false)).child(head("Size", Some(112.), true)).child(head("Path", None, false)).child(head("Detail", Some(112.), false)).child(head("", Some(96.), true))];
                for (index, insight) in insights.iter().enumerate() {
                    let path = insight.path.clone();
                    let for_clean = insight.clone();
                    rows.push(
                        div()
                            .flex()
                            .items_center()
                            .border_t_1()
                            .border_color(alpha(0xffffff, 0.06))
                            .child(cell(insight.name.clone(), Some(208.), 0xe6f0fa, false))
                            .child(div().w(px(136.)).flex_none().px(px(12.)).child(
                                if insight.category == "Apps over 1 GB" {
                                    tag(insight.category.clone(), ORANGE, alpha(0xff9a2e, 0.14))
                                } else {
                                    tag(insight.category.clone(), MUTED, alpha(0xffffff, 0.06))
                                },
                            ))
                            .child(div().w(px(120.)).flex_none().px(px(12.)).child(if insight.safe_to_clean {
                                tag("Safe".into(), GREEN, alpha(GREEN, 0.14))
                            } else {
                                tag("Inspect".into(), ORANGE, alpha(0xff9a2e, 0.14))
                            }))
                            .child(cell(fmt::bytes_compact(insight.bytes), Some(112.), 0xe6f0fa, true))
                            .child(cell(insight.path.clone(), None, MUTED, false))
                            .child(cell(insight.description.clone(), Some(112.), 0x9aacba, false))
                            .child(
                                div().w(px(96.)).flex_none().px(px(12.)).flex().justify_end().gap(px(6.))
                                    .child(square_button(("insight-t-open", index), "box-arrow-up-right", 28., false).on_click(
                                        move |_, _, cx| cx.reveal_path(std::path::Path::new(&path)),
                                    ))
                                    .child(square_button(("insight-t-clean", index), "stars", 28., true).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.request_clean_insight(&for_clean);
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    );
                }
                if insights.is_empty() && !loading {
                    rows.push(div().py(px(32.)).flex().justify_center().text_color(rgb(MUTED)).child("No app or cache usage insights found for this volume."));
                }
                div().flex().flex_col().children(rows)
            } else if !table_mode {
                let mut rows: Vec<Div> = targets
                    .iter()
                    .enumerate()
                    .map(|(index, target)| {
                        let id = target.id.clone();
                        let path = target.path.clone();
                        let selected = self.storage.selected.contains(&target.id);
                        row_card()
                            .cursor_pointer()
                            .when(selected, |card| card.bg(alpha(BLUE, 0.08)))
                            .child(Self::checkbox_box(selected))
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
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0xe6f0fa))
                                                    .child(target.name.clone()),
                                            )
                                            .child(tag(fmt::bytes_compact(target.bytes), MUTED, alpha(0xffffff, 0.06))),
                                    )
                                    .child(
                                        div()
                                            .mt(px(4.))
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_color(rgb(MUTED))
                                            .child(target.path.clone()),
                                    )
                                    .child(div().mt(px(4.)).text_size(px(11.)).text_color(rgb(0x9aacba)).child(target.description.clone())),
                            )
                            .child(square_button(("target-open", index), "folder2-open", 32., false).on_click(
                                move |_, _, cx| {
                                    cx.reveal_path(std::path::Path::new(&path));
                                    cx.stop_propagation();
                                },
                            ))
                            .id(("target-card", index))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.storage.selected.remove(&id) {
                                    this.storage.selected.insert(id.clone());
                                }
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .map(|element| div().child(element))
                    .collect();
                if targets.is_empty() && !loading {
                    rows.push(empty("No cleanup folders found."));
                }
                div().flex().flex_col().gap(px(8.)).children(rows)
            } else {
                let head = |text: &'static str, width: Option<f32>, right: bool| {
                    let cell = div().px(px(12.)).py(px(8.)).text_color(rgb(MUTED)).font_weight(FontWeight::MEDIUM).child(text);
                    let cell = if right { cell.flex().justify_end() } else { cell };
                    match width {
                        Some(width) => cell.w(px(width)).flex_none(),
                        None => cell.flex_1().min_w_0(),
                    }
                };
                let text_cell = |value: String, width: Option<f32>, color: u32, right: bool| {
                    let element = div().px(px(12.)).py(px(8.)).overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(rgb(color)).child(value);
                    let element = if right { element.flex().justify_end() } else { element };
                    match width {
                        Some(width) => element.w(px(width)).flex_none(),
                        None => element.flex_1().min_w_0(),
                    }
                };
                let mut rows: Vec<AnyElement> = vec![div().flex().child(head("", Some(48.), false)).child(head("Candidate", Some(208.), false)).child(head("Size", Some(112.), true)).child(head("Path", None, false)).child(head("Detail", Some(136.), false)).child(head("", Some(56.), true)).into_any_element()];
                for (index, target) in targets.iter().enumerate() {
                    let id = target.id.clone();
                    let path = target.path.clone();
                    let selected = self.storage.selected.contains(&target.id);
                    rows.push(
                        div()
                            .id(("target-row", index))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .border_t_1()
                            .border_color(alpha(0xffffff, 0.06))
                            .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                            .when(selected, |row| row.bg(alpha(BLUE, 0.08)))
                            .child(div().w(px(48.)).flex_none().px(px(12.)).child(Self::checkbox_box(selected)))
                            .child(text_cell(target.name.clone(), Some(208.), 0xe6f0fa, false))
                            .child(text_cell(fmt::bytes_compact(target.bytes), Some(112.), 0xe6f0fa, true))
                            .child(text_cell(target.path.clone(), None, MUTED, false))
                            .child(text_cell(target.description.clone(), Some(136.), 0x9aacba, false))
                            .child(
                                div().w(px(56.)).flex_none().px(px(12.)).flex().justify_end().child(
                                    square_button(("target-t-open", index), "folder2-open", 28., false).on_click(
                                        move |_, _, cx| {
                                            cx.reveal_path(std::path::Path::new(&path));
                                            cx.stop_propagation();
                                        },
                                    ),
                                ),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.storage.selected.remove(&id) {
                                    this.storage.selected.insert(id.clone());
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                    );
                }
                if targets.is_empty() && !loading {
                    rows.push(div().py(px(32.)).flex().justify_center().text_color(rgb(MUTED)).child("No cleanup folders found.").into_any_element());
                }
                div().flex().flex_col().children(rows)
            };
            list.into_any_element()
        };
        let detail_card = card()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(top.flex_none().border_b_1().border_color(border()))
            .child(div().id("storage-details-scroll").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).child(body));
        let volume_cards = volumes.iter().enumerate().map(|(index, v)| {
            let label = v.label.clone();
            let active = volume_label.as_deref() == Some(v.label.as_str());
            let free = 100. - usage_percent(Some(v));
            div()
                .id(("volume", index))
                .flex()
                .flex_col()
                .p(px(12.))
                .rounded(px(6.))
                .border_1()
                .cursor_pointer()
                .border_color(if active { rgb(0x1596ff).into() } else { alpha(0xffffff, 0.06) })
                .bg(if active { alpha(BLUE, 0.12) } else { alpha(0x101f2d, 0.42) })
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
                                .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(rgb(0xe6f0fa)).child(v.label.clone()))
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_color(rgb(MUTED))
                                        .child(if v.name.is_empty() { "Local Disk".to_string() } else { v.name.clone() }),
                                ),
                        )
                        .when(v.system_drive, |row| row.child(tag("System".into(), BLUE, alpha(BLUE, 0.14)))),
                )
                .child(
                    div()
                        .mt(px(12.))
                        .h(px(6.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(alpha(0x7a99b5, 0.16))
                        .child(div().h_full().w(relative(free / 100.)).rounded_full().bg(rgb(0x22ce74))),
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
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.storage.volume = label.clone();
                    cx.notify();
                }))
        });
        let drive_cards = self
            .snapshot
            .as_ref()
            .map(|s| s.disk_drives.clone())
            .unwrap_or_default()
            .into_iter()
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
                                    .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(rgb(0xe6f0fa)).child(format!("Disk {}", drive.disk_index)))
                                    .child(div().overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(rgb(MUTED)).child(drive.name.clone())),
                            )
                            .child(div().text_color(rgb(GREEN)).child(format!("{:.0}%", drive.active_time_percent.clamp(0., 100.)))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .mt(px(8.))
                            .text_size(px(11.))
                            .child(key_value("Read", format!("{}/s", fmt::bytes_compact(drive.read_bytes_per_sec))))
                            .child(key_value("Write", format!("{}/s", fmt::bytes_compact(drive.write_bytes_per_sec)))),
                    )
            });
        let aside = card()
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
                    .child(div().text_color(rgb(MUTED)).child(format!("{} fixed drives", volumes.len()))),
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
            );
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .px(px(10.))
            .py(px(12.))
            .child(header)
            .child(div().flex().flex_1().min_h_0().gap(px(10.)).child(detail_card).child(aside))
            .into_any_element()
    }

    pub(super) fn render_cleaning_overlay(&self) -> Div {
        self.dialog_backdrop().child(
            popup()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .w(px(360.))
                .p(px(20.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.))
                        .rounded_full()
                        .border_1()
                        .border_color(alpha(BLUE, 0.28))
                        .bg(alpha(BLUE, 0.1))
                        .child(
                            icon_view("arrow-repeat", 22., rgb(BLUE)).with_animation(
                                "storage-cleaning",
                                Animation::new(Duration::from_secs(1)).repeat(),
                                |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
                            ),
                        ),
                )
                .child(heading("Cleaning Storage"))
                .child(div().text_color(rgb(MUTED)).child(format!(
                    "Removing selected cleanup candidates from {}.",
                    if self.storage.volume.is_empty() { "the selected volume" } else { self.storage.volume.as_str() }
                ))),
        )
    }
}
