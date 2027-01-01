use super::common::*;
use super::*;
use crate::ui::settings::Settings;
use crate::ui::theme::*;
use gpui_component::input::InputState;

const CATEGORIES: [(&str, &str, &str); 6] = [
    ("General", "gear", "Basic application settings and behavior."),
    ("Terminal", "terminal", "Command Center shell, appearance, and intelligence."),
    ("Indexing", "arrow-repeat", "Control how command knowledge is refreshed."),
    ("Storage", "database", "Choose where Prism stores command knowledge."),
    ("Tools", "puzzle", "Choose which system tools appear in the sidebar."),
    ("About", "info-circle", "Information about this application."),
];

const SCHEDULES: [(&str, &str, &str); 4] = [
    ("manual", "Manual", "Only index when requested."),
    ("startup", "Startup", "Index once when the app starts."),
    ("hourly", "Hourly", "Refresh command knowledge every hour."),
    ("daily", "Daily", "Refresh command knowledge once per day."),
];

const SHELLS: [(&str, &str); 5] = [
    ("system", "System default"),
    ("powerShell", "PowerShell"),
    ("cmd", "CMD"),
    ("zsh", "zsh"),
    ("bash", "bash"),
];

const CURSORS: [(&str, &str); 3] = [("block", "Block"), ("bar", "Bar"), ("underline", "Underline")];
const THEMES: [(&str, &str); 3] = [("matrix", "Matrix"), ("midnight", "Midnight"), ("slate", "Slate")];

fn tool_detail(id: &str) -> &'static str {
    match (cfg!(target_os = "macos"), id) {
        (true, "taskManager") => "Open Activity Monitor from the Tools menu.",
        (true, "systemSettings") => "Open macOS System Settings.",
        (true, "diskManager") => "Open Disk Utility from the Tools menu.",
        (true, "terminal") => "Open macOS Terminal from the Tools menu.",
        (true, "envVariables") => "Open Terminal and list the current shell environment.",
        (true, _) => "Open the macOS Screenshot utility.",
        (false, "taskManager") => "Open Windows Task Manager from the Tools menu.",
        (false, "systemSettings") => "Open Windows Settings to the About page.",
        (false, "diskManager") => "Open Windows Disk Management from the Tools menu.",
        (false, "terminal") => "Open Windows Terminal from the Tools menu.",
        (false, "envVariables") => "Open Windows Environment Variables from the Tools menu.",
        (false, _) => "Open Windows Snipping Tool from the Tools menu.",
    }
}

pub struct State {
    pub draft: Settings,
    pub category: usize,
    pub fields: HashMap<&'static str, Entity<InputState>>,
    pub error: String,
}

impl State {
    pub fn new(settings: &Settings) -> Self {
        Self {
            draft: settings.clone(),
            category: 0,
            fields: HashMap::new(),
            error: String::new(),
        }
    }
}

impl Prism {
    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_dialog.draft = self.settings.clone();
        self.settings_dialog.error.clear();
        self.fill_settings_fields(window, cx);
        self.settings_open = true;
        cx.notify();
    }

    fn fill_settings_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.settings_dialog.draft.clone();
        let values = [
            ("font", draft.terminal_font.clone()),
            ("fontSize", draft.terminal_font_size.to_string()),
            ("opacity", draft.terminal_opacity.to_string()),
            ("history", draft.terminal_history_size.to_string()),
            ("autocomplete", draft.autocomplete_delay_ms.to_string()),
            ("sqlite", draft.sqlite_location.clone()),
        ];
        for (key, value) in values {
            let input = self
                .settings_dialog
                .fields
                .entry(key)
                .or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
    }

    fn read_settings(&self, cx: &App) -> anyhow::Result<Settings> {
        let mut draft = self.settings_dialog.draft.clone();
        let text = |key: &str| {
            self.settings_dialog
                .fields
                .get(key)
                .map(|input| input.read(cx).value().trim().to_string())
                .unwrap_or_default()
        };
        draft.terminal_font = text("font");
        draft.terminal_font_size = text("fontSize").parse()?;
        draft.terminal_opacity = text("opacity").parse()?;
        draft.terminal_history_size = text("history").parse()?;
        draft.autocomplete_delay_ms = text("autocomplete").parse()?;
        draft.sqlite_location = text("sqlite");
        draft.validate()?;
        Ok(draft)
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        let mut next = match self.read_settings(cx) {
            Ok(settings) => settings,
            Err(error) => {
                self.settings_dialog.error = error.to_string();
                return;
            }
        };
        if next.start_with_windows != self.settings.start_with_windows {
            if let Err(error) = commands::set_start_with_windows(next.start_with_windows) {
                self.settings_dialog.error = error.message;
                return;
            }
        }
        next.active_view = self.settings.active_view.clone();
        next.sidebar_width = self.settings.sidebar_width;
        next.update_interval_ms = self.settings.update_interval_ms;
        next.window_width = self.settings.window_width;
        next.window_height = self.settings.window_height;
        next.window_x = self.settings.window_x;
        next.window_y = self.settings.window_y;
        next.window_maximized = self.settings.window_maximized;
        let database_changed = next.sqlite_location != self.settings.sqlite_location;
        self.settings = next;
        if self.save() {
            self.settings_open = false;
            self.message = if database_changed {
                "Settings saved. Restart Prism to use the new SQLite location.".into()
            } else {
                "Settings saved.".into()
            };
        }
    }

    fn settings_row(&self, title: &'static str, detail: &'static str, control: impl IntoElement, last: bool) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .min_h(px(64.))
            .px(px(12.))
            .py(px(12.))
            .when(!last, |row| row.border_b_1().border_color(border()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(rgb(0xe2eaf2)).child(title))
                    .child(div().text_color(rgb(MUTED)).child(detail)),
            )
            .child(div().ml_auto().flex_none().child(control))
    }

    fn settings_toggle(&self, id: &'static str, on: bool, cx: &mut Context<Self>, apply: fn(&mut Settings)) -> Stateful<Div> {
        div()
            .id(id)
            .cursor_pointer()
            .child(toggle(on))
            .on_click(cx.listener(move |this, _, _, cx| {
                apply(&mut this.settings_dialog.draft);
                cx.notify();
            }))
    }

    fn field(&self, key: &'static str, width: f32) -> Div {
        let input = self.settings_dialog.fields.get(key).cloned();
        div().w(px(width)).child(match input {
            Some(input) => form_input(&input).into_any_element(),
            None => div().into_any_element(),
        })
    }

    fn labeled_field(&self, label: &'static str, key: &'static str) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(6.))
            .child(div().text_size(px(13.)).text_color(rgb(0xe2eaf2)).child(label))
            .child(match self.settings_dialog.fields.get(key) {
                Some(input) => form_input(input).into_any_element(),
                None => div().into_any_element(),
            })
    }

    fn settings_body(&mut self, cx: &mut Context<Self>) -> Div {
        let draft = self.settings_dialog.draft.clone();
        let category = self.settings_dialog.category;
        let panel = |children: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .mt(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(border())
                .bg(alpha(0x101f2d, 0.32))
                .children(children)
        };
        let content: Div = match category {
            1 => {
                let shell_labels: Vec<&'static str> = SHELLS.iter().map(|(_, label)| *label).collect();
                let current_shell = SHELLS.iter().find(|(value, _)| *value == draft.terminal_shell).map(|(_, l)| *l).unwrap_or("System default");
                let shell = self.select("set-shell", current_shell, &shell_labels, 32., cx, |this, index, cx| {
                    this.settings_dialog.draft.terminal_shell = SHELLS[index].0.into();
                    this.menu = None;
                    cx.notify();
                });
                let cursor_labels: Vec<&'static str> = CURSORS.iter().map(|(_, l)| *l).collect();
                let current_cursor = CURSORS.iter().find(|(v, _)| *v == draft.terminal_cursor_style).map(|(_, l)| *l).unwrap_or("Block");
                let cursor = self.select("set-cursor", current_cursor, &cursor_labels, 32., cx, |this, index, cx| {
                    this.settings_dialog.draft.terminal_cursor_style = CURSORS[index].0.into();
                    this.menu = None;
                    cx.notify();
                });
                let theme_labels: Vec<&'static str> = THEMES.iter().map(|(_, l)| *l).collect();
                let current_theme = THEMES.iter().find(|(v, _)| *v == draft.terminal_theme).map(|(_, l)| *l).unwrap_or("Matrix");
                let theme = self.select("set-theme", current_theme, &theme_labels, 32., cx, |this, index, cx| {
                    this.settings_dialog.draft.terminal_theme = THEMES[index].0.into();
                    this.menu = None;
                    cx.notify();
                });
                panel(vec![
                    self.settings_row("Default shell", "Choose the shell Command Center starts with.", div().w(px(160.)).child(shell), false).into_any_element(),
                    self.settings_row("Font", "Terminal font family.", self.field("font", 256.), false).into_any_element(),
                    div()
                        .flex()
                        .gap(px(12.))
                        .px(px(12.))
                        .py(px(12.))
                        .border_b_1()
                        .border_color(border())
                        .child(self.labeled_field("Font size", "fontSize"))
                        .child(self.labeled_field("Opacity", "opacity"))
                        .into_any_element(),
                    div()
                        .flex()
                        .gap(px(12.))
                        .px(px(12.))
                        .py(px(12.))
                        .border_b_1()
                        .border_color(border())
                        .child(self.labeled_field("History size", "history"))
                        .child(self.labeled_field("Autocomplete delay", "autocomplete"))
                        .into_any_element(),
                    self.settings_row(
                        "Command intelligence",
                        "Show indexed command suggestions and track command completion.",
                        self.settings_toggle("set-intelligence", draft.command_intelligence, cx, |s| s.command_intelligence = !s.command_intelligence),
                        false,
                    )
                    .into_any_element(),
                    div()
                        .flex()
                        .gap(px(12.))
                        .px(px(12.))
                        .py(px(12.))
                        .child(div().flex().flex_col().flex_1().gap(px(6.)).child(div().text_size(px(13.)).text_color(rgb(0xe2eaf2)).child("Cursor style")).child(cursor))
                        .child(div().flex().flex_col().flex_1().gap(px(6.)).child(div().text_size(px(13.)).text_color(rgb(0xe2eaf2)).child("Terminal theme")).child(theme))
                        .into_any_element(),
                ])
            }
            2 => panel(
                SCHEDULES
                    .iter()
                    .enumerate()
                    .map(|(index, (value, label, detail))| {
                        let active = draft.indexing_schedule == *value;
                        let value = *value;
                        div()
                            .id(("schedule", index))
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .min_h(px(56.))
                            .px(px(12.))
                            .py(px(12.))
                            .cursor_pointer()
                            .when(index + 1 < SCHEDULES.len(), |row| row.border_b_1().border_color(border()))
                            .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(rgb(0xe2eaf2)).child(*label))
                                    .child(div().text_color(rgb(MUTED)).child(*detail)),
                            )
                            .child(
                                div()
                                    .ml_auto()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(16.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(border())
                                    .when(active, |dot| dot.bg(rgb(0x1596ff)).child(div().size(px(6.)).rounded_full().bg(rgb(0xffffff)))),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_dialog.draft.indexing_schedule = value.into();
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect(),
            ),
            3 => panel(vec![self
                .settings_row(
                    "SQLite location",
                    "Use default app data storage or enter a custom SQLite file path.",
                    self.field("sqlite", 320.),
                    true,
                )
                .into_any_element()]),
            4 => panel(
                TOOLS
                    .iter()
                    .enumerate()
                    .map(|(index, tool)| {
                        let id = tool.id;
                        let on = draft.tools.iter().any(|t| t == id);
                        let control = div()
                            .id(("tool-toggle", index))
                            .cursor_pointer()
                            .child(toggle(on))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let tools = &mut this.settings_dialog.draft.tools;
                                if tools.iter().any(|t| t == id) {
                                    tools.retain(|t| t != id);
                                } else {
                                    tools.push(id.into());
                                }
                                cx.notify();
                            }));
                        self.settings_row(tool.label, tool_detail(id), control, index + 1 == TOOLS.len()).into_any_element()
                    })
                    .collect(),
            ),
            5 => {
                let about = |label: &'static str, value: &'static str, link: bool, last: bool| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .min_h(px(48.))
                        .px(px(12.))
                        .py(px(12.))
                        .when(!last, |row| row.border_b_1().border_color(border()))
                        .child(div().w(px(140.)).text_size(px(13.)).text_color(rgb(0xe2eaf2)).child(label))
                        .child(if link {
                            div()
                                .id("about-website")
                                .cursor_pointer()
                                .text_color(rgb(0x1d9bff))
                                .hover(|style| style.underline())
                                .child(value)
                                .on_click(move |_, _, cx| cx.open_url(value))
                                .into_any_element()
                        } else {
                            div().text_color(rgb(MUTED)).child(value).into_any_element()
                        })
                        .into_any_element()
                };
                panel(vec![
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(12.))
                        .py(px(16.))
                        .border_b_1()
                        .border_color(border())
                        .child(img("img/app-icon.png").size(px(44.)).rounded(px(6.)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).text_color(rgb(0xe2eaf2)).child("Prism"))
                                .child(div().text_color(rgb(MUTED)).child("System tools and workstation monitor")),
                        )
                        .into_any_element(),
                    about("Product", "Prism", false, false),
                    about("Version", env!("CARGO_PKG_VERSION"), false, false),
                    about("Website", "https://matrixrepublic.net/", true, true),
                ])
            }
            _ => {
                let languages = ["System Default", "English"];
                let formats = ["System Default", "12-hour", "24-hour"];
                let language = self.select("set-language", &draft.language, &languages, 32., cx, |this, index, cx| {
                    this.settings_dialog.draft.language = ["System Default", "English"][index].into();
                    this.menu = None;
                    cx.notify();
                });
                let format = self.select("set-date", &draft.date_time_format, &formats, 32., cx, |this, index, cx| {
                    this.settings_dialog.draft.date_time_format = ["System Default", "12-hour", "24-hour"][index].into();
                    this.menu = None;
                    cx.notify();
                });
                let start_label = if cfg!(target_os = "macos") { "Start with macOS" } else { "Start with Windows" };
                let start_detail = if cfg!(target_os = "macos") {
                    "Launch Prism automatically when macOS starts."
                } else {
                    "Launch Prism automatically when Windows starts."
                };
                panel(vec![
                    self.settings_row(start_label, start_detail, self.settings_toggle("set-start", draft.start_with_windows, cx, |s| s.start_with_windows = !s.start_with_windows), false).into_any_element(),
                    self.settings_row("Minimize to system tray", "Minimize the application to system tray instead of the taskbar.", self.settings_toggle("set-tray", draft.minimize_to_tray, cx, |s| s.minimize_to_tray = !s.minimize_to_tray), false).into_any_element(),
                    self.settings_row("Confirm before killing processes", "Show confirmation dialog before terminating a process.", self.settings_toggle("set-confirm", draft.confirm_before_killing_processes, cx, |s| s.confirm_before_killing_processes = !s.confirm_before_killing_processes), false).into_any_element(),
                    self.settings_row("Language", "Select the application language.", div().w(px(144.)).child(language), false).into_any_element(),
                    self.settings_row("Date & time format", "Choose how dates and times are displayed.", div().w(px(144.)).child(format), true).into_any_element(),
                ])
            }
        };
        let (title, _, description) = CATEGORIES[category];
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(4.))
                    .py(px(4.))
                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xe5eef7)).child(title))
                    .child(div().mt(px(4.)).text_color(rgb(MUTED)).child(description)),
            )
            .child(content)
    }

    pub(super) fn render_settings_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let bounds = window.bounds();
        let width = (f32::from(bounds.size.width) - 32.).min(980.);
        let height = (f32::from(bounds.size.height) - 96.).min(720.);
        let nav = card().flex_none().w(px(190.)).p(px(8.)).gap(px(4.)).h_full().children(
            CATEGORIES.iter().enumerate().map(|(index, (label, icon_name, _))| {
                let active = self.settings_dialog.category == index;
                div()
                    .id(("settings-category", index))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(40.))
                    .px(px(10.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(if active { rgb(0x1d9bff) } else { rgb(0xd0d9e2) })
                    .when(active, |item| item.bg(alpha(BLUE, 0.18)))
                    .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                    .child(div().flex().justify_center().w(px(20.)).child(icon_view(icon_name, 14., if active { rgb(0x1d9bff) } else { rgb(0xd0d9e2) })))
                    .child(*label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_dialog.category = index;
                        this.menu = None;
                        cx.notify();
                    }))
            }),
        );
        let body = self.settings_body(cx);
        let error = self.settings_dialog.error.clone();
        self.dialog_backdrop().child(
            popup()
                .flex()
                .flex_col()
                .w(px(width))
                .h(px(height))
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(self.dialog_header("Settings", cx))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .gap(px(16.))
                        .p(px(12.))
                        .child(nav)
                        .child(
                            card()
                                .id("settings-scroll")
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(12.))
                                .child(body),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(16.))
                        .py(px(12.))
                        .border_t_1()
                        .border_color(border())
                        .bg(alpha(0x0a1621, 0.98))
                        .child(outline_blue_button("settings-reset", Some("arrow-clockwise"), "Reset to Defaults").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.settings_dialog.draft = Settings::default();
                                this.fill_settings_fields(window, cx);
                                cx.notify();
                            }),
                        ))
                        .when(!error.is_empty(), |footer| footer.child(chip(error, RED)))
                        .child(
                            button("settings-cancel", None, "Cancel")
                                .ml_auto()
                                .h(px(32.))
                                .px(px(16.))
                                .rounded(px(6.))
                                .bg(alpha(0, 0.))
                                .on_click(cx.listener(|this, _, window, cx| this.close_overlays(window, cx))),
                        )
                        .child(
                            primary_button("settings-save", None, "Save")
                                .h(px(32.))
                                .px(px(16.))
                                .rounded(px(6.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_settings(cx);
                                    cx.notify();
                                })),
                        ),
                ),
        )
    }
}
