//! The settings dialog.

use crate::ui::{
    kit::*,
    platform,
    settings::Settings,
    theme::*,
    view_models::{SettingsViewModel, TOOLS},
    views::common::{chip, dialog_backdrop, dialog_header, form_input, select},
};
use std::rc::Rc;

const CATEGORIES: [(&str, &str, &str); 6] = [
    (
        "General",
        "gear",
        "Basic application settings and behavior.",
    ),
    (
        "Terminal",
        "terminal",
        "Command Center shell, appearance, and intelligence.",
    ),
    (
        "Indexing",
        "arrow-repeat",
        "Control how command knowledge is refreshed.",
    ),
    (
        "Storage",
        "database",
        "Choose where Prism stores command knowledge.",
    ),
    (
        "Tools",
        "puzzle",
        "Choose which system tools appear in the sidebar.",
    ),
    (
        "About",
        "info-circle",
        "Information about this application.",
    ),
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

const CURSORS: [(&str, &str); 3] = [
    ("block", "Block"),
    ("bar", "Bar"),
    ("underline", "Underline"),
];
const THEMES: [(&str, &str); 3] = [
    ("matrix", "Matrix"),
    ("midnight", "Midnight"),
    ("slate", "Slate"),
];
const APP_THEMES: [(&str, &str); 2] = [("prism", "Prism"), ("system", "System")];
const LANGUAGES: [&str; 2] = ["System Default", "English"];
const DATE_FORMATS: [&str; 3] = ["System Default", "12-hour", "24-hour"];
const WEBSITE: &str = "https://matrixrepublic.net/";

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

/// The settings dialog, shown while the ViewModel is open.
pub fn view(vm: &Rc<SettingsViewModel>, cx: &mut Cx) -> El {
    let width = (cx.width() - 32.).min(980.);
    let height = (cx.height() - 96.).min(720.);
    let category = vm.category.get();
    let nav = card()
        .flex_none()
        .w(px(190.))
        .p(px(8.))
        .gap(px(4.))
        .h_full()
        .children(
            CATEGORIES
                .iter()
                .enumerate()
                .map(|(index, (label, icon_name, _))| {
                    let active = category == index;
                    let color = if active { 0x1d9bff } else { 0xd0d9e2 };
                    let vm = vm.clone();
                    div()
                        .id(format!("settings-category-{index}"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(12.))
                        .h(px(40.))
                        .px(px(10.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .text_size(px(13.))
                        .text_color(rgb(color))
                        .when(active, |item| item.bg(alpha(BLUE, 0.18)))
                        .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                        .child(div().flex().justify_center().w(px(20.)).child(icon_view(
                            icon_name,
                            14.,
                            rgb(color),
                        )))
                        .child(*label)
                        .on_click(move |_, _| vm.select_category(index))
                }),
        );
    let close = vm.clone();
    let cancel = vm.clone();
    let reset = vm.clone();
    let save = vm.clone();
    let error = vm.error.get();
    dialog_backdrop().child(
        popup()
            .flex()
            .flex_col()
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .child(dialog_header("Settings", move |_, _| close.close()).flex_none())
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
                            .child(body(vm, category).flex_none()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .px(px(16.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(border())
                    .bg(alpha(0x0a1621, 0.98))
                    .child(
                        outline_blue_button(
                            "settings-reset",
                            Some("arrow-clockwise"),
                            "Reset to Defaults",
                        )
                        .on_click(move |_, _| reset.reset()),
                    )
                    .when(!error.is_empty(), |footer| footer.child(chip(&error, RED)))
                    .child(
                        button("settings-cancel", None, "Cancel")
                            .ml_auto()
                            .h(px(32.))
                            .px(px(16.))
                            .rounded(px(6.))
                            .bg(alpha(0, 0.))
                            .on_click(move |_, _| cancel.close()),
                    )
                    .child(
                        primary_button("settings-save", None, "Save")
                            .h(px(32.))
                            .px(px(16.))
                            .rounded(px(6.))
                            .on_click(move |_, _| save.save()),
                    ),
            ),
    )
}

fn panel(children: Vec<El>) -> El {
    div()
        .flex()
        .flex_col()
        .mt(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .bg(alpha(0x101f2d, 0.32))
        .children(children)
}

fn label(value: &str) -> El {
    div()
        .text_size(px(13.))
        .text_color(rgb(0xe2eaf2))
        .child(value)
}

fn title_and_detail(title: &str, detail: &str) -> El {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(label(title).font_weight(FontWeight::BOLD))
        .child(div().text_color(rgb(MUTED)).child(detail))
}

fn settings_row(title: &str, detail: &str, control: El, last: bool) -> El {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .min_h(px(64.))
        .px(px(12.))
        .py(px(12.))
        .when(!last, |row| row.border_b_1().border_color(border()))
        .child(title_and_detail(title, detail).min_w_0())
        .child(div().ml_auto().flex_none().child(control))
}

/// Two controls side by side.
fn pair(left: El, right: El) -> El {
    div()
        .flex()
        .gap(px(12.))
        .px(px(12.))
        .py(px(12.))
        .child(left)
        .child(right)
}

fn column(title: &str, control: El) -> El {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(6.))
        .child(label(title))
        .child(control)
}

fn switch(
    vm: &Rc<SettingsViewModel>,
    id: &str,
    on: bool,
    apply: impl Fn(&mut Settings) + 'static,
) -> El {
    let vm = vm.clone();
    div()
        .id(id)
        .cursor_pointer()
        .child(toggle(on))
        .on_click(move |_, _| vm.edit(&apply))
}

/// A drop-down that writes the chosen value into the draft.
fn choice(
    vm: &Rc<SettingsViewModel>,
    id: &str,
    current: &str,
    options: &[&str],
    apply: impl Fn(&mut Settings, usize) + 'static,
) -> El {
    let model = vm.clone();
    select(&vm.app, id, current, options, 32., move |index, _| {
        model.edit(|draft| apply(draft, index))
    })
}

/// A drop-down over (stored value, label) pairs.
fn pair_choice<const N: usize>(
    vm: &Rc<SettingsViewModel>,
    id: &str,
    pairs: &'static [(&'static str, &'static str); N],
    current: &str,
    fallback: &str,
    field: fn(&mut Settings) -> &mut String,
) -> El {
    let labels = pairs.map(|(_, label)| label);
    let current = pairs
        .iter()
        .find(|(value, _)| *value == current)
        .map_or(fallback, |(_, label)| label);
    choice(vm, id, current, &labels, move |draft, index| {
        *field(draft) = pairs[index].0.into();
    })
}

fn terminal_panel(vm: &Rc<SettingsViewModel>, draft: &Settings) -> El {
    let shell = pair_choice(
        vm,
        "set-shell",
        &SHELLS,
        &draft.terminal_shell,
        "System default",
        |s| &mut s.terminal_shell,
    );
    let cursor = pair_choice(
        vm,
        "set-cursor",
        &CURSORS,
        &draft.terminal_cursor_style,
        "Block",
        |s| &mut s.terminal_cursor_style,
    );
    let theme = pair_choice(
        vm,
        "set-theme",
        &THEMES,
        &draft.terminal_theme,
        "Matrix",
        |s| &mut s.terminal_theme,
    );
    let divided = |row: El| row.border_b_1().border_color(border());
    panel(vec![
        settings_row(
            "Default shell",
            "Choose the shell Command Center starts with.",
            div().w(px(160.)).child(shell),
            false,
        ),
        settings_row(
            "Font",
            "Terminal font family.",
            div().w(px(256.)).child(form_input(&vm.font)),
            false,
        ),
        divided(pair(
            column("Font size", form_input(&vm.font_size)),
            column("Opacity", form_input(&vm.opacity)),
        )),
        divided(pair(
            column("History size", form_input(&vm.history)),
            column("Autocomplete delay", form_input(&vm.autocomplete)),
        )),
        settings_row(
            "Command intelligence",
            "Show indexed command suggestions and track command completion.",
            switch(vm, "set-intelligence", draft.command_intelligence, |s| {
                s.command_intelligence = !s.command_intelligence
            }),
            false,
        ),
        pair(
            column("Cursor style", cursor),
            column("Terminal theme", theme),
        ),
    ])
}

fn indexing_panel(vm: &Rc<SettingsViewModel>, draft: &Settings) -> El {
    panel(
        SCHEDULES
            .iter()
            .enumerate()
            .map(|(index, (value, title, detail))| {
                let active = draft.indexing_schedule == *value;
                let vm = vm.clone();
                div()
                    .id(format!("schedule-{index}"))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .min_h(px(56.))
                    .px(px(12.))
                    .py(px(12.))
                    .cursor_pointer()
                    .when(index + 1 < SCHEDULES.len(), |row| {
                        row.border_b_1().border_color(border())
                    })
                    .hover(|style| style.bg(alpha(0xffffff, 0.05)))
                    .child(title_and_detail(title, detail))
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded_full()
                            .border_1()
                            .border_color(border())
                            .when(active, |dot| {
                                dot.bg(rgb(0x1596ff))
                                    .child(div().size(px(6.)).rounded_full().bg(rgb(0xffffff)))
                            }),
                    )
                    .on_click(move |_, _| {
                        vm.edit(|draft| draft.indexing_schedule = (*value).into())
                    })
            })
            .collect(),
    )
}

fn tools_panel(vm: &Rc<SettingsViewModel>, draft: &Settings) -> El {
    panel(
        TOOLS
            .iter()
            .enumerate()
            .map(|(index, tool)| {
                let id = tool.id;
                let on = draft.tools.iter().any(|t| t == id);
                let control = switch(vm, &format!("tool-toggle-{index}"), on, move |draft| {
                    if draft.tools.iter().any(|t| t == id) {
                        draft.tools.retain(|t| t != id);
                    } else {
                        draft.tools.push(id.into());
                    }
                });
                settings_row(
                    tool.label,
                    tool_detail(id),
                    control,
                    index + 1 == TOOLS.len(),
                )
            })
            .collect(),
    )
}

fn about_row(title: &str, value: El, last: bool) -> El {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .min_h(px(48.))
        .px(px(12.))
        .py(px(12.))
        .when(!last, |row| row.border_b_1().border_color(border()))
        .child(label(title).w(px(140.)))
        .child(value)
}

fn about_panel() -> El {
    let muted = |value: &str| div().text_color(rgb(MUTED)).child(value);
    // The hover underline is a bottom border, as hover cannot style text.
    let link = div()
        .id("about-website")
        .cursor_pointer()
        .border_b_1()
        .border_color(alpha(0, 0.))
        .text_color(rgb(0x1d9bff))
        .hover(|style| style.border_color(rgb(0x1d9bff)))
        .child(WEBSITE)
        .on_click(|_, _| platform::open_url(WEBSITE));
    panel(vec![
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(16.))
            .border_b_1()
            .border_color(border())
            .when_some(embedded("img/app-icon.png", 44.), |row, image| {
                row.child(img(image).size(px(44.)).rounded(px(6.)))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        label("Prism")
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD),
                    )
                    .child(muted("System tools and workstation monitor")),
            ),
        about_row("Product", muted("Prism"), false),
        about_row("Version", muted(env!("CARGO_PKG_VERSION")), false),
        about_row("Website", link, true),
    ])
}

fn general_panel(vm: &Rc<SettingsViewModel>, draft: &Settings) -> El {
    let language = choice(
        vm,
        "set-language",
        &draft.language,
        &LANGUAGES,
        |s, index| s.language = LANGUAGES[index].into(),
    );
    let format = choice(
        vm,
        "set-date",
        &draft.date_time_format,
        &DATE_FORMATS,
        |s, index| s.date_time_format = DATE_FORMATS[index].into(),
    );
    let (start_label, start_detail) = if cfg!(target_os = "macos") {
        (
            "Start with macOS",
            "Launch Prism automatically when macOS starts.",
        )
    } else {
        (
            "Start with Windows",
            "Launch Prism automatically when Windows starts.",
        )
    };
    let theme = pair_choice(vm, "set-app-theme", &APP_THEMES, &draft.theme, "Prism", |s| {
        &mut s.theme
    });
    panel(vec![
        settings_row(
            "Theme",
            "System follows the light or dark mode and accent color of your OS.",
            div().w(px(144.)).child(theme),
            false,
        ),
        settings_row(
            start_label,
            start_detail,
            switch(vm, "set-start", draft.start_with_windows, |s| {
                s.start_with_windows = !s.start_with_windows
            }),
            false,
        ),
        settings_row(
            "Minimize to system tray",
            "Minimize the application to system tray instead of the taskbar.",
            switch(vm, "set-tray", draft.minimize_to_tray, |s| {
                s.minimize_to_tray = !s.minimize_to_tray
            }),
            false,
        ),
        settings_row(
            "Confirm before killing processes",
            "Show confirmation dialog before terminating a process.",
            switch(
                vm,
                "set-confirm",
                draft.confirm_before_killing_processes,
                |s| s.confirm_before_killing_processes = !s.confirm_before_killing_processes,
            ),
            false,
        ),
        settings_row(
            "Language",
            "Select the application language.",
            div().w(px(144.)).child(language),
            false,
        ),
        settings_row(
            "Date & time format",
            "Choose how dates and times are displayed.",
            div().w(px(144.)).child(format),
            true,
        ),
    ])
}

fn body(vm: &Rc<SettingsViewModel>, category: usize) -> El {
    let draft = vm.draft.get();
    let content = match category {
        1 => terminal_panel(vm, &draft),
        2 => indexing_panel(vm, &draft),
        3 => panel(vec![settings_row(
            "SQLite location",
            "Use default app data storage or enter a custom SQLite file path.",
            div().w(px(320.)).child(form_input(&vm.sqlite)),
            true,
        )]),
        4 => tools_panel(vm, &draft),
        5 => about_panel(),
        _ => general_panel(vm, &draft),
    };
    let (title, _, description) = CATEGORIES[category];
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(4.))
                .py(px(4.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xe5eef7))
                        .child(title),
                )
                .child(div().mt(px(4.)).text_color(rgb(MUTED)).child(description)),
        )
        .child(content)
}
