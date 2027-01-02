//! The System theme's Settings page: setting cards editing the draft, applied
//! on Save.

use super::{
    hint::{hint, hint_items, hint_live},
    layout::{Panel, Track},
    widgets::{bi, draw, fit, glyph, Action, Keep, Label},
};
use crate::ui::{
    kit::{embedded, TextInput},
    mvvm::spawn,
    platform,
    settings::Settings,
    view_models::{SettingsViewModel, TOOLS},
};
use gaf::{
    BindError, Binding, Button, ButtonAppearance, ComboBox, Control, ControlTreeBuilder,
    CornerRadii, FluentPalette, GafError, Hyperlink, InfoBar, InfoBarSeverity, NumberBox,
    NumberBoxSpinPlacement, NumberFormat, NumberInput, PanelChild, PanelLayout, Point,
    RadioButtons, Rect, RenderContext, ScrollView, SemanticRole, Signal, Size, StableId, TextBox,
    TextStyle, ThemeService, ToggleControl, View, ViewBuilder, ViewScope,
};
use std::{any::Any, cell::Cell, collections::BTreeMap, ops::RangeInclusive, rc::Rc};

const WEBSITE: &str = "https://matrixrepublic.net/";
const CARD_HEIGHT: f32 = 68.;
const CONTENT_WIDTH: f32 = 1000.;

/// Stored values and their labels; the first one stands for unknown values.
type Choices = &'static [(&'static str, &'static str)];

const APP_THEMES: Choices = &[("prism", "Prism"), ("system", "System")];
const LANGUAGES: Choices = &[("System Default", "System Default"), ("English", "English")];
const DATE_FORMATS: Choices = &[
    ("System Default", "System Default"),
    ("12-hour", "12-hour"),
    ("24-hour", "24-hour"),
];
const SHELLS: Choices = &[
    ("system", "System default"),
    ("powerShell", "PowerShell"),
    ("cmd", "CMD"),
    ("zsh", "zsh"),
    ("bash", "bash"),
];
const CURSORS: Choices = &[
    ("block", "Block"),
    ("bar", "Bar"),
    ("underline", "Underline"),
];
const TERMINAL_THEMES: Choices = &[
    ("matrix", "Matrix"),
    ("midnight", "Midnight"),
    ("slate", "Slate"),
];
const SCHEDULES: Choices = &[
    ("manual", "Manual - only when requested"),
    ("startup", "Startup - once when the app starts"),
    ("hourly", "Hourly - every hour"),
    ("daily", "Daily - once per day"),
];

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

/// The controls' state and what keeps it in step with the draft.
struct Draft {
    vm: Rc<SettingsViewModel>,
    keep: Vec<Box<dyn Any>>,
}

impl Draft {
    /// A signal following one value of the draft and writing edits back.
    fn bind<T: Clone + PartialEq + 'static>(
        &mut self,
        read: impl Fn(&Settings) -> T + 'static,
        write: impl Fn(&mut Settings, T) + 'static,
    ) -> Signal<T> {
        let read = Rc::new(read);
        let signal = Signal::new(read(&self.vm.draft.get()));
        let shown = signal.clone();
        let current = read.clone();
        self.keep
            .push(Box::new(self.vm.draft.subscribe(move |draft| {
                shown.set(current(&draft));
            })));
        let vm = Rc::downgrade(&self.vm);
        self.keep.push(Box::new(signal.subscribe(move |value: T| {
            if let Some(vm) = vm.upgrade() {
                if read(&vm.draft.get()) != value {
                    vm.edit(|draft| write(draft, value));
                }
            }
        })));
        signal
    }

    /// The selected key of a drop-down over `choices`.
    fn choice(
        &mut self,
        choices: Choices,
        read: fn(&Settings) -> &String,
        field: fn(&mut Settings) -> &mut String,
    ) -> Signal<Option<StableId>> {
        self.bind(
            move |draft| {
                let index = choices.iter().position(|(value, _)| value == read(draft));
                Some(StableId::new(index.unwrap_or(0) as u64 + 1))
            },
            move |draft, key| {
                let chosen = key.and_then(|key| choices.get(key.get() as usize - 1));
                if let Some((value, _)) = chosen {
                    *field(draft) = (*value).into();
                }
            },
        )
    }

    /// A number box over one of the ViewModel's text fields, which Save reads.
    fn number(
        &mut self,
        field: &Rc<TextInput>,
        range: RangeInclusive<f64>,
        large: f64,
        format: NumberFormat,
    ) -> Result<Rc<NumberInput>, GafError> {
        let input = Rc::new(NumberInput::new(None, range, 1., large, format)?);
        // An unparsable or out-of-range draft leaves the box empty or as it was.
        let _ = input.set(field.value().trim().parse().ok());
        let number = Rc::downgrade(&input);
        self.keep
            .push(Box::new(field.text().subscribe(move |text: String| {
                if let Some(number) = number.upgrade() {
                    let _ = number.set(text.trim().parse().ok());
                }
            })));
        let field = field.clone();
        self.keep.push(Box::new(input.value().subscribe(
            move |value: Option<f64>| {
                field.set_value(value.map_or_else(String::new, |value| value.to_string()));
            },
        )));
        Ok(input)
    }
}

fn options(choices: Choices) -> Vec<(StableId, String)> {
    choices
        .iter()
        .enumerate()
        .map(|(index, (_, label))| (StableId::new(index as u64 + 1), (*label).to_owned()))
        .collect()
}

/// Where the cards and their controls go.
struct Cards<'a> {
    ui: &'a mut ControlTreeBuilder,
    list: ViewScope,
    theme: ThemeService,
}

impl Cards<'_> {
    fn section(&mut self, title: &'static str) -> Result<(), BindError> {
        self.ui.add(
            &self.list,
            SectionHeader {
                theme: self.theme.clone(),
                title,
                bounds: Rect::default(),
            },
        )?;
        Ok(())
    }

    /// A card with an icon, title and description; its control goes in the
    /// returned scope.
    fn card(
        &mut self,
        icon: &'static str,
        title: &'static str,
        description: &'static str,
    ) -> Result<ViewScope, BindError> {
        self.ui.container(
            &self.list,
            SettingCard::new(self.theme.clone(), icon, title, description),
        )
    }

    fn combo(
        &mut self,
        icon: &'static str,
        title: &'static str,
        description: &'static str,
        choices: Choices,
        selected: Signal<Option<StableId>>,
    ) -> Result<(), BindError> {
        let card = self.card(icon, title, description)?;
        let combo = ComboBox::new(title, options(choices), selected)?
            .with_width(180.)
            .with_theme(self.theme.clone());
        let tip = format!("Change {}", title.to_lowercase());
        self.ui.add(&card, hint(&self.theme, combo, tip))?;
        Ok(())
    }

    fn switch(
        &mut self,
        icon: &'static str,
        title: &'static str,
        description: &'static str,
        value: Signal<bool>,
    ) -> Result<(), BindError> {
        let card = self.card(icon, title, description)?;
        let on = value.clone();
        let toggle = ToggleControl::toggle_switch(title, value)?
            .with_hidden_label()
            .with_theme(self.theme.clone());
        self.ui.add(
            &card,
            hint_live(&self.theme, toggle, move || {
                if on.get() { "Turn off" } else { "Turn on" }.into()
            }),
        )?;
        Ok(())
    }

    fn text(
        &mut self,
        icon: &'static str,
        title: &'static str,
        description: &'static str,
        field: &Rc<TextInput>,
        width: f32,
    ) -> Result<(), BindError> {
        let card = self.card(icon, title, description)?;
        self.ui.add(
            &card,
            TextBox::new(
                title,
                Binding::new(field.text(), String::clone, |value| Ok(value.to_owned())),
            )
            .with_width(width)
            .with_theme(self.theme.clone(), None),
        )?;
        Ok(())
    }

    fn number(
        &mut self,
        icon: &'static str,
        title: &'static str,
        description: &'static str,
        input: Rc<NumberInput>,
    ) -> Result<(), BindError> {
        let card = self.card(icon, title, description)?;
        let number = NumberBox::new(title, input)?
            .with_spin_placement(NumberBoxSpinPlacement::Inline)
            .with_invalid_input_overwritten()
            .with_width(180.)
            .with_theme(self.theme.clone());
        self.ui.add(
            &card,
            hint_items(&self.theme, number, |item| Some(item.name().into())),
        )?;
        Ok(())
    }

    fn value(&mut self, title: &'static str, value: &'static str) -> Result<(), BindError> {
        let card = self.card("info-circle", title, "")?;
        self.ui
            .add(&card, Label::fixed(&self.theme, value).secondary())?;
        Ok(())
    }
}

pub struct SettingsPage;

impl View<SettingsViewModel> for SettingsPage {
    fn build(&self, view: &mut ViewBuilder<'_, SettingsViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        // The draft is closed when the look changed since it was filled.
        if !vm.open.get() {
            vm.open();
        }
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        let failed = vm.clone();
        let page = ui.container(
            &scope,
            Panel::adaptive_column("Settings", move |_| {
                let mut tracks = vec![Track::Px(0.), Track::Fill(1.), Track::Px(64.)];
                if !failed.error.get().is_empty() {
                    tracks.insert(2, Track::Px(52.));
                }
                tracks
            }),
        )?;

        let mut draft = Draft {
            vm: vm.clone(),
            keep: Vec::new(),
        };
        // Save closes the draft once the settings are stored.
        let saved = Rc::downgrade(&vm);
        draft
            .keep
            .push(Box::new(vm.open.subscribe(move |open: bool| {
                let Some(vm) = saved.upgrade() else {
                    return;
                };
                if !open && vm.app.system_theme() {
                    spawn(async move {
                        // A repeated notice must change the signal to show again.
                        vm.app.notice.set(None);
                        vm.app.notify(vm.app.message.get());
                        vm.open();
                    });
                }
            })));

        // The subscriptions are gathered while building, then kept by the first
        // track's control.
        let keeper = ui.container(&page, Panel::column("Draft", vec![]))?;

        let colors = theme.clone();
        let scroll = ui.container(
            &page,
            ScrollView::filling("Settings content").with_overlay_scroll_bar(move || {
                let palette = FluentPalette::of(&colors);
                (palette.flyout, palette.control_strong_fill)
            }),
        )?;
        let list = ui.container(&scroll, CardList)?;
        let mut cards = Cards {
            ui,
            list,
            theme: theme.clone(),
        };
        general(&mut cards, &mut draft)?;
        terminal(&mut cards, &mut draft)?;
        indexing(&mut cards, &mut draft)?;
        tools(&mut cards, &mut draft)?;
        about(&mut cards)?;

        let ui = cards.ui;
        ui.add(&keeper, Keep(draft.keep))?;
        error_bar(ui, &page, &theme, &vm)?;
        footer(ui, &page, &theme, &vm)?;
        Ok(())
    }
}

fn general(cards: &mut Cards<'_>, draft: &mut Draft) -> Result<(), BindError> {
    cards.section("General")?;
    let theme = draft.choice(APP_THEMES, |s| &s.theme, |s| &mut s.theme);
    cards.combo(
        "palette",
        "Theme",
        "System follows the light or dark mode and accent color of your OS.",
        APP_THEMES,
        theme,
    )?;
    let (title, description) = if cfg!(target_os = "macos") {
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
    let start = draft.bind(|s| s.start_with_windows, |s, on| s.start_with_windows = on);
    cards.switch("power", title, description, start)?;
    let tray = draft.bind(|s| s.minimize_to_tray, |s, on| s.minimize_to_tray = on);
    cards.switch(
        "window-dash",
        "Minimize to system tray",
        "Minimize the application to system tray instead of the taskbar.",
        tray,
    )?;
    let confirm = draft.bind(
        |s| s.confirm_before_killing_processes,
        |s, on| s.confirm_before_killing_processes = on,
    );
    cards.switch(
        "exclamation-triangle",
        "Confirm before killing processes",
        "Show confirmation dialog before terminating a process.",
        confirm,
    )?;
    let language = draft.choice(LANGUAGES, |s| &s.language, |s| &mut s.language);
    cards.combo(
        "globe",
        "Language",
        "Select the application language.",
        LANGUAGES,
        language,
    )?;
    let format = draft.choice(
        DATE_FORMATS,
        |s| &s.date_time_format,
        |s| &mut s.date_time_format,
    );
    cards.combo(
        "calendar3",
        "Date & time format",
        "Choose how dates and times are displayed.",
        DATE_FORMATS,
        format,
    )
}

fn terminal(cards: &mut Cards<'_>, draft: &mut Draft) -> Result<(), BindError> {
    cards.section("Terminal")?;
    let vm = draft.vm.clone();
    let shell = draft.choice(SHELLS, |s| &s.terminal_shell, |s| &mut s.terminal_shell);
    cards.combo(
        "terminal",
        "Default shell",
        "Choose the shell Command Center starts with.",
        SHELLS,
        shell,
    )?;
    cards.text("fonts", "Font", "Terminal font family.", &vm.font, 260.)?;
    let size = draft.number(&vm.font_size, 8. ..=32., 4., NumberFormat::Decimal)?;
    cards.number("type", "Font size", "8 to 32", size)?;
    let opacity = draft.number(&vm.opacity, 50. ..=100., 10., NumberFormat::Integer)?;
    cards.number("circle-half", "Opacity", "50 to 100 percent", opacity)?;
    let history = draft.number(&vm.history, 100. ..=5000., 500., NumberFormat::Integer)?;
    cards.number(
        "clock-history",
        "History size",
        "100 to 5000 lines",
        history,
    )?;
    let delay = draft.number(&vm.autocomplete, 0. ..=1000., 100., NumberFormat::Integer)?;
    cards.number(
        "stopwatch",
        "Autocomplete delay",
        "0 to 1000 milliseconds",
        delay,
    )?;
    let intelligence = draft.bind(
        |s| s.command_intelligence,
        |s, on| s.command_intelligence = on,
    );
    cards.switch(
        "lightbulb",
        "Command intelligence",
        "Show indexed command suggestions and track command completion.",
        intelligence,
    )?;
    let cursor = draft.choice(
        CURSORS,
        |s| &s.terminal_cursor_style,
        |s| &mut s.terminal_cursor_style,
    );
    cards.combo("input-cursor-text", "Cursor style", "", CURSORS, cursor)?;
    let theme = draft.choice(
        TERMINAL_THEMES,
        |s| &s.terminal_theme,
        |s| &mut s.terminal_theme,
    );
    cards.combo("palette2", "Terminal theme", "", TERMINAL_THEMES, theme)
}

fn indexing(cards: &mut Cards<'_>, draft: &mut Draft) -> Result<(), BindError> {
    cards.section("Indexing")?;
    let schedule = draft.choice(
        SCHEDULES,
        |s| &s.indexing_schedule,
        |s| &mut s.indexing_schedule,
    );
    let card = cards.card(
        "arrow-repeat",
        "Indexing schedule",
        "How command knowledge is refreshed.",
    )?;
    let schedules = RadioButtons::new("Indexing schedule", options(SCHEDULES), schedule)?
        .with_row_spacing(0.)
        .with_theme(cards.theme.clone());
    cards.ui.add(
        &card,
        hint_items(&cards.theme, schedules, |_| {
            Some("Use this schedule".into())
        }),
    )?;
    cards.section("Storage")?;
    let sqlite = draft.vm.sqlite.clone();
    cards.text(
        "database",
        "SQLite location",
        "\"default\" or an absolute file path.",
        &sqlite,
        320.,
    )
}

fn tools(cards: &mut Cards<'_>, draft: &mut Draft) -> Result<(), BindError> {
    cards.section("Tools")?;
    for tool in &TOOLS {
        let id = tool.id;
        let shown = draft.bind(
            move |s| s.tools.iter().any(|other| other == id),
            move |s, on| {
                s.tools.retain(|other| other != id);
                if on {
                    s.tools.push(id.into());
                }
            },
        );
        cards.switch(tool.icon, tool.label, tool_detail(id), shown)?;
    }
    Ok(())
}

fn about(cards: &mut Cards<'_>) -> Result<(), BindError> {
    cards.section("About")?;
    let mut app = SettingCard::new(
        cards.theme.clone(),
        "activity",
        "Prism",
        "System tools and workstation monitor",
    );
    app.image = embedded("img/app-icon.png", 32.);
    cards.ui.add(&cards.list, app)?;
    cards.value("Product", "Prism")?;
    cards.value("Version", env!("CARGO_PKG_VERSION"))?;
    let card = cards.card("globe", "Website", "")?;
    let link = Hyperlink::new(WEBSITE, Action::new(|| platform::open_url(WEBSITE)))?
        .with_theme(cards.theme.clone());
    cards.ui.add(
        &card,
        hint(&cards.theme, link, "Open the website in your browser"),
    )?;
    Ok(())
}

fn error_bar(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SettingsViewModel>,
) -> Result<(), BindError> {
    let failed = vm.clone();
    let holder = ui.container(
        parent,
        Panel::column("Settings error", vec![Track::Fill(1.)])
            .padding_each([24., 4., 24., 0.])
            .visible_when(move || !failed.error.get().is_empty()),
    )?;
    let message = vm.clone();
    let severity = Signal::new(InfoBarSeverity::Error);
    ui.add(
        &holder,
        InfoBar::new(
            "Settings not saved",
            "Check the values.",
            severity.read_only(),
            Signal::new(true),
        )?
        .with_message_binding(move || message.error.get())
        .with_closable(|| false)
        .with_theme(theme.clone()),
    )?;
    Ok(())
}

fn footer(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SettingsViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row(
            "Settings commands",
            vec![
                Track::Px(170.),
                Track::Fill(1.),
                Track::Px(96.),
                Track::Px(96.),
            ],
        )
        .gap(8.)
        .padding_each([24., 16., 24., 16.]),
    )?;
    let reset = vm.clone();
    let reset_button = Button::new("Reset to defaults", Action::new(move || reset.reset()))?
        .with_icon(bi("arrow-clockwise"))
        .with_theme(theme.clone(), None);
    ui.add(
        &row,
        hint(theme, reset_button, "Restore the default settings"),
    )?;
    ui.add(&row, Panel::row("Spacer", vec![]))?;
    let cancel = vm.clone();
    let cancel_button =
        Button::new("Cancel", Action::new(move || cancel.open()))?.with_theme(theme.clone(), None);
    ui.add(&row, hint(theme, cancel_button, "Discard your changes"))?;
    let save = vm.clone();
    let save_button = Button::new("Save", Action::new(move || save.save()))?
        .with_appearance(ButtonAppearance::Accent)
        .with_theme(theme.clone(), None);
    ui.add(
        &row,
        hint(theme, save_button, "Apply and save the settings"),
    )?;
    Ok(())
}

/// The cards in a centered column, as wide as WinUI's settings pages.
struct CardList;

impl Control for CardList {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(CardColumn))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, "Setting cards"))
    }
}

struct CardColumn;

impl CardColumn {
    const SPACING: f32 = 4.;
    const SIDE: f32 = 24.;
    const BOTTOM: f32 = 12.;

    fn width(available: f32) -> f32 {
        (available - 2. * Self::SIDE).clamp(0., CONTENT_WIDTH)
    }
}

impl PanelLayout for CardColumn {
    fn content_available(&self, available: Size) -> Size {
        Size::new(Self::width(available.width()), available.height()).unwrap_or(available)
    }

    fn measure(&self, children: &[PanelChild], available: Size) -> Result<Size, GafError> {
        let height: f32 = children
            .iter()
            .map(|child| child.desired_size().height() + Self::SPACING)
            .sum();
        Size::new(available.width(), height + Self::BOTTOM)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let width = Self::width(bounds.size().width());
        // Left-aligned with the page title.
        let x = bounds.origin().x() + Self::SIDE;
        let mut y = bounds.origin().y();
        let bottom = y + bounds.size().height();
        let mut result = BTreeMap::new();
        for child in children {
            let height = child.desired_size().height().min((bottom - y).max(0.));
            let area = Rect::new(Point::new(x, y.min(bottom))?, Size::new(width, height)?)?;
            result.insert(child.id(), area);
            y += height + Self::SPACING;
        }
        Ok(result)
    }
}

struct SectionHeader {
    theme: ThemeService,
    title: &'static str,
    bounds: Rect,
}

impl Control for SectionHeader {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Size::new(available.width(), 40.)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        draw(
            context,
            self.bounds.origin().x() + 1.,
            self.bounds.origin().y() + 26.,
            self.title,
            14.,
            TextStyle::STRONG,
            FluentPalette::of(&self.theme).text,
        )
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, self.title))
    }
}

/// A WinUI `SettingsCard`: icon, title and description with the control at
/// the right.
struct SettingCard {
    theme: ThemeService,
    icon: &'static str,
    image: Option<gaf::RasterImage>,
    title: &'static str,
    description: &'static str,
    /// The control's width at the last layout.
    control: Rc<Cell<f32>>,
    bounds: Rect,
}

impl SettingCard {
    fn new(
        theme: ThemeService,
        icon: &'static str,
        title: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            theme,
            icon,
            image: None,
            title,
            description,
            control: Rc::default(),
            bounds: Rect::default(),
        }
    }
}

struct CardLayout {
    control: Rc<Cell<f32>>,
}

impl CardLayout {
    const PADDING: f32 = 16.;
}

impl PanelLayout for CardLayout {
    fn measure(&self, children: &[PanelChild], available: Size) -> Result<Size, GafError> {
        let height = children
            .iter()
            .map(|child| child.desired_size().height() + 24.)
            .fold(CARD_HEIGHT, f32::max);
        Size::new(available.width(), height)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let mut result = BTreeMap::new();
        for child in children {
            let size = child.desired_size();
            let width = size.width().min(bounds.size().width() - 2. * Self::PADDING);
            let height = size.height().min(bounds.size().height());
            self.control.set(width);
            let origin = Point::new(
                bounds.origin().x() + bounds.size().width() - Self::PADDING - width,
                bounds.origin().y() + (bounds.size().height() - height) / 2.,
            )?;
            result.insert(
                child.id(),
                Rect::new(origin, Size::new(width.max(0.), height)?)?,
            );
        }
        Ok(result)
    }
}

impl Control for SettingCard {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(CardLayout {
            control: self.control.clone(),
        }))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Size::new(available.width(), CARD_HEIGHT)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let palette = FluentPalette::of(&self.theme);
        context.draw_surface(
            self.bounds,
            CornerRadii::all(4.),
            palette.card,
            palette.card_stroke,
            1.,
        );
        let (x, y) = (self.bounds.origin().x(), self.bounds.origin().y());
        let middle = y + self.bounds.size().height() / 2.;
        match &self.image {
            Some(image) => {
                let area = Rect::new(Point::new(x + 12., middle - 16.)?, Size::new(32., 32.)?)?;
                context.draw_image(area, image.clone());
            }
            None => glyph(context, x + 28., middle, self.icon, 20., palette.text)?,
        }
        let left = x + 56.;
        let width = self.bounds.size().width() - 56. - self.control.get() - 32.;
        if width <= 0. {
            return Ok(());
        }
        let title_middle = if self.description.is_empty() {
            middle
        } else {
            middle - 9.
        };
        draw(
            context,
            left,
            title_middle,
            &fit(self.title, 14., TextStyle::BODY, width),
            14.,
            TextStyle::BODY,
            palette.text,
        )?;
        if !self.description.is_empty() {
            draw(
                context,
                left,
                middle + 10.,
                &fit(self.description, 12., TextStyle::BODY, width),
                12.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
        }
        Ok(())
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, self.title))
    }
}
