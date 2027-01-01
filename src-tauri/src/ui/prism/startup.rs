use super::common::*;
use super::*;
use crate::ui::theme::*;
use gpui_component::input::InputState;

struct Column {
    label: &'static str,
    width: f32,
    min: f32,
    right: bool,
}

const COLUMNS: [Column; 7] = [
    Column { label: "Name", width: 260., min: 160., right: false },
    Column { label: "Publisher", width: 160., min: 112., right: false },
    Column { label: "Status", width: 96., min: 82., right: false },
    Column { label: "Impact", width: 96., min: 82., right: false },
    Column { label: "Startup Type", width: 132., min: 104., right: false },
    Column { label: "Source", width: 132., min: 104., right: false },
    Column { label: "Actions", width: 92., min: 76., right: true },
];

pub struct State {
    pub apps: Vec<StartupApp>,
    pub visible: Vec<usize>,
    pub loading: bool,
    pub query: Entity<InputState>,
    pub text: String,
    pub source: usize,
    pub impact: usize,
    pub show_disabled: bool,
    pub selected: Option<String>,
    pub command: Entity<InputState>,
    pub saving: bool,
    pub error: String,
    pub widths: Vec<f32>,
    pub resizing: Option<(usize, f32, f32)>,
    scroll: UniformListScrollHandle,
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<Prism>) -> Self {
        Self {
            apps: vec![],
            visible: vec![],
            loading: false,
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Search startup apps...")),
            text: String::new(),
            source: 0,
            impact: 0,
            show_disabled: true,
            selected: None,
            command: cx.new(|cx| InputState::new(window, cx).multi_line(true).rows(5)),
            saving: false,
            error: String::new(),
            widths: COLUMNS.iter().map(|c| c.width).collect(),
            resizing: None,
            scroll: UniformListScrollHandle::new(),
        }
    }
}

pub fn store_query(this: &mut Prism, text: String) {
    this.startup.text = text;
    this.rebuild_startup();
}

const SOURCES: [&str; 3] = ["All Sources", "Registry", "Startup Folder"];
const IMPACTS: [&str; 4] = ["All Impact", "High", "Medium", "Low"];

fn impact_color(impact: &str) -> u32 {
    match impact {
        "High" => RED,
        "Medium" => 0xff9a2e,
        _ => GREEN,
    }
}

impl Prism {
    pub(super) fn rebuild_startup(&mut self) {
        let filter = self.startup.text.trim().to_lowercase();
        let mut visible: Vec<usize> = self
            .startup
            .apps
            .iter()
            .enumerate()
            .filter(|(_, app)| {
                (filter.is_empty()
                    || app.name.to_lowercase().contains(&filter)
                    || app.publisher.to_lowercase().contains(&filter)
                    || app.command.to_lowercase().contains(&filter))
                    && (self.startup.source == 0 || app.startup_type == SOURCES[self.startup.source])
                    && (self.startup.impact == 0 || app.impact == IMPACTS[self.startup.impact])
                    && (self.startup.show_disabled || app.status == "Enabled")
            })
            .map(|(index, _)| index)
            .collect();
        let apps = &self.startup.apps;
        visible.sort_by(|a, b| {
            let (left, right) = (&apps[*a], &apps[*b]);
            ((left.status != "Enabled") as u8, left.name.to_lowercase())
                .cmp(&((right.status != "Enabled") as u8, right.name.to_lowercase()))
        });
        self.startup.visible = visible;
    }

    pub(super) fn drag_startup(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if let Some((index, start, width)) = self.startup.resizing {
            self.startup.widths[index] =
                (width + f32::from(event.position.x) - start).max(COLUMNS[index].min);
            cx.notify();
        }
    }

    pub(super) fn load_startup(&mut self, cx: &mut Context<Self>) {
        self.startup.loading = true;
        self.job_result(cx, |state| commands::get_startup_apps(&state), |this, result, _| {
            this.startup.loading = false;
            match result {
                Ok(apps) => {
                    this.startup.apps = apps;
                    this.rebuild_startup();
                    this.sync_startup_selection(None);
                }
                Err(error) => {
                    this.startup.apps.clear();
                    this.startup.error = error.message;
                    this.rebuild_startup();
                }
            }
        });
    }

    fn selected_app(&self) -> Option<&StartupApp> {
        self.startup
            .selected
            .as_ref()
            .and_then(|name| self.startup.apps.iter().find(|app| &app.name == name))
            .or_else(|| self.startup.visible.first().map(|index| &self.startup.apps[*index]))
    }

    fn sync_startup_selection(&mut self, window: Option<&mut Window>) {
        let name = self.selected_app().map(|app| app.name.clone());
        self.startup.selected = name;
        self.pending_command = self.selected_app().map(|app| app.command.clone());
        let _ = window;
    }

    fn select_startup(&mut self, name: String, cx: &mut Context<Self>) {
        self.startup.selected = Some(name);
        self.startup.error.clear();
        self.pending_command = self.selected_app().map(|app| app.command.clone());
        cx.notify();
    }

    fn save_startup_command(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.selected_app().cloned() else { return };
        let Some(value_name) = app.value_name.clone() else { return };
        let command = self.startup.command.read(cx).value().to_string();
        if command.trim().is_empty() {
            self.startup.error = "Command cannot be empty.".into();
            return;
        }
        self.startup.saving = true;
        let request = StartupCommandUpdateRequest { source: app.source.clone(), value_name, command };
        self.job_result(cx, move |state| commands::update_startup_command(&state, request), |this, result, cx| {
            this.startup.saving = false;
            match result {
                Ok(()) => {
                    this.startup.error.clear();
                    this.load_startup(cx);
                }
                Err(error) => this.startup.error = error.message,
            }
        });
    }

    fn startup_cell(&self, index: usize) -> Div {
        let width = self.startup.widths[index];
        let mut cell = div()
            .flex()
            .items_center()
            .h_full()
            .px(px(8.))
            .min_w(px(COLUMNS[index].min))
            .overflow_hidden()
            .whitespace_nowrap();
        if COLUMNS[index].right {
            cell = cell.justify_end();
        }
        cell.style().flex_grow = Some(width);
        cell.style().flex_shrink = Some(1.);
        cell.style().flex_basis = Some(px(width).into());
        cell
    }

    fn startup_row(&self, position: usize, cx: &mut Context<Self>) -> AnyElement {
        let app = &self.startup.apps[self.startup.visible[position]];
        let selected = self.selected_app().is_some_and(|selected| selected.name == app.name);
        let name = app.name.clone();
        let location = app.path.clone();
        let image = app.icon_data_url.as_ref().and_then(|url| self.icon_image(url));
        let status_color = if app.status == "Enabled" { GREEN } else { MUTED };
        let badge = |text: String, color: u32, fill: Hsla| {
            div()
                .px(px(6.))
                .py(px(2.))
                .rounded(px(4.))
                .text_color(rgb(color))
                .bg(fill)
                .child(text)
        };
        let muted = |index: usize, text: String| {
            self.startup_cell(index)
                .text_color(rgb(MUTED))
                .child(div().overflow_hidden().text_ellipsis().child(text))
        };
        div()
            .id(("startup-row", position))
            .flex()
            .items_center()
            .h(px(42.))
            .w_full()
            .cursor_pointer()
            .border_t_1()
            .border_color(alpha(0xffffff, 0.06))
            .text_color(rgb(0xcbd7e2))
            .when(selected, |row| row.bg(alpha(BLUE, 0.12)))
            .hover(|style| style.bg(alpha(0xffffff, 0.05)))
            .child(
                self.startup_cell(0)
                    .gap(px(8.))
                    .child(match image {
                        Some(image) => img(image).size(px(18.)).flex_none().into_any_element(),
                        None => icon_view("app-indicator", 12., rgb(BLUE)).into_any_element(),
                    })
                    .child(div().overflow_hidden().text_ellipsis().child(app.name.clone())),
            )
            .child(muted(1, app.publisher.clone()))
            .child(self.startup_cell(2).child(badge(
                app.status.clone(),
                status_color,
                if app.status == "Enabled" { alpha(GREEN, 0.14) } else { alpha(0xffffff, 0.06) },
            )))
            .child(self.startup_cell(3).child(badge(
                app.impact.clone(),
                impact_color(&app.impact),
                alpha(impact_color(&app.impact), 0.14),
            )))
            .child(muted(4, app.startup_type.clone()))
            .child(muted(5, app.source.clone()))
            .child(
                self.startup_cell(6).child(
                    div()
                        .id(("startup-open", position))
                        .flex()
                        .items_center()
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(border())
                        .text_color(rgb(BLUE))
                        .child("Open")
                        .on_click(move |_, _, cx| {
                            cx.reveal_path(std::path::Path::new(&location));
                            cx.stop_propagation();
                        }),
                ),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.select_startup(name.clone(), cx)))
            .into_any_element()
    }

    pub(super) fn render_startup(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(command) = self.pending_command.take() {
            self.startup
                .command
                .update(cx, |input, cx| input.set_value(command, window, cx));
        }
        let apps = &self.startup.apps;
        let enabled = apps.iter().filter(|a| a.status == "Enabled").count();
        let high = apps.iter().filter(|a| a.impact == "High").count();
        let stats = vec![
            stat_card("Total Startup Apps", apps.len().to_string(), 0xe6f0fa, "All user and system startup entries".into(), 22.),
            stat_card("Enabled", enabled.to_string(), GREEN, "Will run at next sign-in".into(), 22.),
            stat_card("Disabled", (apps.len() - enabled).to_string(), 0xe6f0fa, "Disabled startup entries".into(), 22.),
            stat_card("Impact", high.to_string(), ORANGE, "High impact apps".into(), 22.),
        ];
        let source = self.select("startup-source", SOURCES[self.startup.source], &SOURCES, 30., cx, |this, index, cx| {
            this.startup.source = index;
            this.menu = None;
            this.rebuild_startup();
            cx.notify();
        });
        let impact = self.select("startup-impact", IMPACTS[self.startup.impact], &IMPACTS, 30., cx, |this, index, cx| {
            this.startup.impact = index;
            this.menu = None;
            this.rebuild_startup();
            cx.notify();
        });
        let show_disabled = self.startup.show_disabled;
        let header = div()
            .flex()
            .flex_none()
            .h(px(38.))
            .w_full()
            .px(px(8.))
            .bg(alpha(0x0a1621, 0.98))
            .text_color(rgb(MUTED))
            .children(COLUMNS.iter().enumerate().map(|(index, column)| {
                self.startup_cell(index).relative().child(column.label).child(
                    div()
                        .id(("startup-resize", index))
                        .absolute()
                        .top_0()
                        .right_0()
                        .h_full()
                        .w(px(4.))
                        .cursor_col_resize()
                        .hover(|style| style.bg(rgb(BLUE)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                this.startup.resizing =
                                    Some((index, event.position.x.into(), this.startup.widths[index]));
                                cx.stop_propagation();
                            }),
                        ),
                )
            }));
        let body: AnyElement = if self.startup.visible.is_empty() {
            div()
                .flex()
                .justify_center()
                .py(px(32.))
                .text_color(rgb(MUTED))
                .child("No startup apps found.")
                .into_any_element()
        } else {
            uniform_list(
                "startup-grid",
                self.startup.visible.len(),
                cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|position| this.startup_row(position, cx)).collect()
                }),
            )
            .track_scroll(self.startup.scroll.clone())
            .flex_1()
            .min_h_0()
            .into_any_element()
        };
        let main = card()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(12.))
                    .p(px(12.))
                    .border_b_1()
                    .border_color(border())
                    .child(page_title("Startup Apps", "Manage programs that run automatically when you sign in."))
                    .child(div().flex().gap(px(9.)).children(stats))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(filter_input(&self.startup.query, None, 30.))
                            .child(source)
                            .child(impact)
                            .child(
                                button_base("startup-show-disabled")
                                    .gap(px(8.))
                                    .child(icon_view(
                                        if show_disabled { "toggle-on" } else { "toggle-off" },
                                        16.,
                                        if show_disabled { rgb(BLUE) } else { rgb(0xcbd7e2) },
                                    ))
                                    .child("Show disabled")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.startup.show_disabled = !this.startup.show_disabled;
                                        this.rebuild_startup();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                button_base("startup-refresh")
                                    .ml_auto()
                                    .gap(px(8.))
                                    .child(icon_view("arrow-clockwise", 12., rgb(0xcbd7e2)))
                                    .child("Refresh")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_startup(cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .pb(px(8.))
                    .child(header)
                    .child(body),
            );
        let selected = self.selected_app().cloned();
        let editable = selected.as_ref().is_some_and(|app| app.value_name.is_some());
        let dirty = selected
            .as_ref()
            .is_some_and(|app| self.startup.command.read(cx).value().as_ref() != app.command);
        let saving = self.startup.saving;
        let location = selected.as_ref().map(|app| app.path.clone()).unwrap_or_default();
        let row = |label: &'static str, value: String| {
            div().flex().justify_between().child(div().text_color(rgb(MUTED)).child(label)).child(value)
        };
        let aside = card()
            .id("startup-aside")
            .flex_none()
            .w(px(286.))
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(10.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(heading("Details"))
                    .child(div().font_weight(FontWeight::BOLD).child(
                        selected.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "No app selected".into()),
                    ))
                    .child(div().text_color(rgb(MUTED)).child(
                        selected.as_ref().map(|a| a.publisher.clone()).unwrap_or_default(),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(border())
                    .child(row("Status", selected.as_ref().map(|a| a.status.clone()).unwrap_or("-".into())))
                    .child(row("Impact", selected.as_ref().map(|a| a.impact.clone()).unwrap_or("-".into())))
                    .child(row("Startup Type", selected.as_ref().map(|a| a.startup_type.clone()).unwrap_or("-".into())))
                    .child(row("Source", selected.as_ref().map(|a| a.source.clone()).unwrap_or("-".into()))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(border())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(div().text_color(rgb(MUTED)).child("Command"))
                            .when(!self.startup.error.is_empty(), |line| {
                                line.child(div().text_color(rgb(RED)).child(self.startup.error.clone()))
                            }),
                    )
                    .child(
                        div()
                            .h(px(104.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(border())
                            .bg(alpha(0x0a1621, 0.86))
                            .overflow_hidden()
                            .when(!editable, |box_| box_.opacity(0.65))
                            .child(
                                gpui_component::input::Input::new(&self.startup.command)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .disabled(!editable)
                                    .h_full(),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                button_base("startup-revert")
                                    .h(px(28.))
                                    .rounded(px(6.))
                                    .text_color(rgb(MUTED))
                                    .when(!dirty || saving, |button| button.opacity(0.55).cursor_default())
                                    .child("Revert")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pending_command = this.selected_app().map(|a| a.command.clone());
                                        this.startup.error.clear();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                primary_button("startup-save", None, if saving { "Saving..." } else { "Save" })
                                    .ml_auto()
                                    .h(px(28.))
                                    .rounded(px(6.))
                                    .when(!editable || !dirty || saving, |button| button.opacity(0.55).cursor_default())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.startup.saving {
                                            this.save_startup_command(cx);
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(border())
                    .child(
                        button_base("startup-location")
                            .h(px(32.))
                            .rounded(px(6.))
                            .text_color(rgb(BLUE))
                            .child("Open File Location")
                            .on_click(move |_, _, cx| {
                                if !location.is_empty() {
                                    cx.reveal_path(std::path::Path::new(&location));
                                }
                            }),
                    )
                    .child(
                        button_base("startup-disable")
                            .h(px(32.))
                            .rounded(px(6.))
                            .text_color(rgb(MUTED))
                            .opacity(0.9)
                            .cursor_default()
                            .child("Disable"),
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
            .child(aside)
            .into_any_element()
    }
}
