use super::*;
use crate::ui::theme::*;

fn sys_bytes(bytes: u64) -> String {
    if bytes >= 1 << 40 {
        format!("{:.2} TB", bytes as f64 / (1u64 << 40) as f64)
    } else if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    } else {
        format!("{bytes} B")
    }
}

fn or(value: &Option<String>, fallback: &str) -> String {
    value
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.into())
}

impl Prism {
    pub(super) fn render_system(&mut self, window: &mut Window) -> AnyElement {
        let width = f32::from(window.bounds().size.width);
        let columns = if width >= 1280. { 4 } else { 2 };
        let Some(snapshot) = &self.snapshot else {
            return div().p(px(24.)).text_color(rgb(MUTED)).child("Loading...").into_any_element();
        };
        let info = &snapshot.windows_info;
        let cpu = &snapshot.cpu_info;
        let cpu_model = cpu.model.split_whitespace().collect::<Vec<_>>().join(" ");
        let memory_used = fmt::bytes_precise(snapshot.used_memory_bytes);
        let installed = snapshot
            .memory_info
            .installed_bytes
            .filter(|bytes| *bytes > 0)
            .map(sys_bytes)
            .unwrap_or_else(|| memory_used.clone());
        let installed_detail = format!("{installed} ({memory_used} usable)");
        let speed = fmt::megahertz(cpu.current_speed_mhz);
        let gpus = &snapshot.gpu_adapters;
        let graphics_value = if gpus.len() > 1 {
            format!("{} GPUs", gpus.len())
        } else {
            gpus.first().map(|g| g.name.clone()).unwrap_or_else(|| "Unavailable".into())
        };
        let graphics_detail = match gpus.len() {
            0 => "No GPU adapters detected".to_string(),
            1 => gpus[0].name.clone(),
            _ => "Multiple GPUs installed".to_string(),
        };
        let graphics_list = if gpus.is_empty() {
            "Unavailable".to_string()
        } else {
            gpus.iter().map(|g| g.name.clone()).collect::<Vec<_>>().join("\n")
        };
        let total: u64 = snapshot.disk_drives.iter().map(|d| d.capacity_bytes.unwrap_or(0)).sum();
        let formatted: u64 = snapshot.disk_drives.iter().map(|d| d.formatted_bytes.unwrap_or(0)).sum();
        let storage_total = if total > 0 { sys_bytes(total) } else { "Unavailable".into() };
        let storage_used = if total == 0 {
            "Unavailable".to_string()
        } else if formatted > 0 {
            format!("{} of {} used", sys_bytes(formatted), sys_bytes(total))
        } else {
            sys_bytes(total)
        };
        let cards = vec![
            ("cpu", "Processor", cpu_model.clone(), speed.clone()),
            (
                "memory",
                "Installed RAM",
                installed.clone(),
                snapshot
                    .memory_info
                    .speed_mhz
                    .filter(|s| *s > 0)
                    .map(|s| format!("Speed: {s} MT/s"))
                    .unwrap_or_else(|| "Speed unavailable".into()),
            ),
            ("gpu-card", "Graphics card", graphics_value, graphics_detail),
            ("device-hdd", "Storage", storage_total, storage_used.clone()),
        ];
        let device_name = or(&info.device_name, "Unknown");
        let device_rows = vec![
            ("Device name", device_name.clone()),
            ("Processor", format!("{} ({})", cpu_model, speed)),
            ("Installed RAM", installed_detail),
            ("Graphics card", graphics_list),
            ("Storage", storage_used),
            ("Device ID", or(&info.device_id, "Unavailable")),
            ("Product ID", or(&info.product_id, "Unavailable")),
            ("System type", or(&info.system_type, "Unknown")),
            ("Input support", "Standard input devices".into()),
        ];
        let os_rows = vec![
            ("Edition", or(&info.os_edition, "Unknown")),
            ("Version", or(&info.os_version, "Unknown")),
            ("Installed on", or(&info.installed_on, "Unavailable")),
            ("OS build", or(&info.os_build, "Unavailable")),
            ("System firmware", or(&info.experience, "Unavailable")),
        ];
        let rows_view = |rows: Vec<(&'static str, String)>| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(24.))
                .py(px(12.))
                .children(rows.into_iter().map(|(label, value)| {
                    div()
                        .flex()
                        .gap(px(32.))
                        .child(div().w(px(132.)).flex_none().text_color(rgb(0xdce5ee)).child(label))
                        .child(div().flex_1().min_w_0().text_color(rgb(MUTED)).child(value))
                }))
        };
        let section_title = |icon_name: &'static str, text: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(12.))
                .border_b_1()
                .border_color(border())
                .child(icon_view(icon_name, 12., rgb(MUTED)))
                .child(heading(text))
        };
        let panel = |children: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .rounded(px(6.))
                .border_1()
                .border_color(border())
                .bg(alpha(0x101f2d, 0.48))
                .children(children)
        };
        let mut rows = vec![];
        for chunk in cards.chunks(columns) {
            rows.push(div().flex().gap(px(10.)).children((0..columns).map(|slot| {
                let cell = div().flex_1().min_w_0();
                match chunk.get(slot) {
                    Some((icon_name, label, value, detail)) => cell.child(
                        div()
                            .flex()
                            .flex_col()
                            .min_h(px(104.))
                            .p(px(12.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(border())
                            .bg(alpha(0x101f2d, 0.64))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(icon_view(icon_name, 11., rgb(MUTED)))
                                    .child(*label),
                            )
                            .child(
                                div()
                                    .mt(px(8.))
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xe5eef7))
                                    .child(value.clone()),
                            )
                            .child(
                                div()
                                    .mt(px(16.))
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(detail.clone()),
                            ),
                    ),
                    None => cell,
                }
            })));
        }
        div()
            .flex()
            .size_full()
            .min_h_0()
            .px(px(10.))
            .py(px(12.))
            .child(
                card()
                    .id("system-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(18.))
                    .child(page_title("System Info", "Device specifications and operating system details."))
                    .child(div().flex().flex_col().gap(px(10.)).mt(px(16.)).children(rows))
                    .child(
                        div().mt(px(16.)).child(panel(vec![
                            div()
                                .px(px(12.))
                                .py(px(12.))
                                .border_b_1()
                                .border_color(border())
                                .child(heading(device_name.clone()))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(MUTED))
                                        .child(or(&info.model, "Unknown")),
                                )
                                .into_any_element(),
                            section_title("info-circle", "Device info").into_any_element(),
                            rows_view(device_rows).into_any_element(),
                        ])),
                    )
                    .child(div().mt(px(10.)).child(panel(vec![
                        section_title("pc-display", "Operating system info").into_any_element(),
                        rows_view(os_rows).into_any_element(),
                    ]))),
            )
            .into_any_element()
    }
}
