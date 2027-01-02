//! The System theme's Command Center: session tabs, terminal panels, command
//! input and suggestions.

use super::{
    hint::{hint, hint_items},
    layout::{Panel, Track},
    widgets::{bi, draw, fit, glyph, Action, Ink, Keep, Label},
};
use crate::{
    command_knowledge::models::CommandAutocompleteSuggestion,
    ui::{
        kit::{Cx, KeyPress},
        theme::CYAN,
        view_models::ConsoleViewModel,
    },
};
use gaf::{
    BindError, Binding, Button, ButtonAppearance, Color, ComboBox, Control, ControlTreeBuilder,
    CornerRadii, EditKey, EventPhase, FluentPalette, FontRole, FontWeight, GafError, Icon,
    InputEvent, PanelChild, PanelLayout, Point, Rect, RenderContext, ScrollAction, ScrollBar,
    ScrollDelta, SemanticItem, SemanticRole, Signal, Size, Spinner, StableId, StackPanel, TabItem,
    TabView, TextBox, TextMeasure, TextStyle, ThemeService, Tone, Transaction, View, ViewBuilder,
    ViewScope,
};
use std::{
    cell::{Cell, RefCell},
    collections::{hash_map::DefaultHasher, BTreeMap},
    hash::{Hash, Hasher},
    rc::Rc,
};

const PADDING: f32 = 12.;
const POPUP_ROW: f32 = 52.;
const MONO: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "Cascadia Mono"
};

pub struct ConsolePage;

impl View<ConsoleViewModel> for ConsolePage {
    fn build(&self, view: &mut ViewBuilder<'_, ConsoleViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        let page = ui.container(
            &scope,
            Panel::column(
                "Console",
                vec![
                    Track::Px(0.),
                    Track::Px(40.),
                    Track::Px(32.),
                    Track::Fill(1.),
                    Track::Px(32.),
                ],
            )
            .gap(8.)
            .padding_each([24., 0., 24., 16.]),
        )?;
        session_bar(ui, &page, &theme, &vm)?;
        commands(ui, &page, &theme, &vm)?;
        outputs(ui, &page, &theme, &vm)?;
        input_row(ui, &page, &theme, &vm)?;
        Ok(())
    }
}

/// A stable key for a session's tab, small enough for `TabView`'s close keys.
fn tab_key(id: &str) -> StableId {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    StableId::new((hasher.finish() & u64::from(u32::MAX)).max(1))
}

fn tab_items(vm: &ConsoleViewModel) -> (Vec<TabItem>, Option<StableId>) {
    let tabs = vm.tabs();
    let many = tabs.len() > 1;
    let mut active = None;
    let items = tabs
        .into_iter()
        .filter_map(|tab| {
            let key = tab_key(&tab.id);
            if tab.active {
                active = Some(key);
            }
            let panel = StableId::new(key.get() | 1 << 40);
            let item = TabItem::new(key, tab.title, panel)
                .ok()?
                .with_icon(bi("terminal"));
            Some(if many { item } else { item.unclosable() })
        })
        .collect();
    (items, active)
}

fn session_id(vm: &ConsoleViewModel, key: StableId) -> Option<String> {
    vm.tabs()
        .into_iter()
        .map(|tab| tab.id)
        .find(|id| tab_key(id) == key)
}

/// The shells offered; a configured shell of another platform is listed too, so
/// that it shows as chosen.
fn shell_labels(vm: &ConsoleViewModel) -> Vec<&'static str> {
    let mut labels = ConsoleViewModel::shell_labels().to_vec();
    let current = vm.selected_shell_label();
    if !labels.contains(&current) {
        labels.push(current);
    }
    labels
}

fn shell_key(vm: &ConsoleViewModel, labels: &[&str]) -> StableId {
    let current = vm.selected_shell_label();
    let index = labels.iter().position(|label| *label == current);
    StableId::new(index.unwrap_or(0) as u64 + 1)
}

/// Publishes the ViewModel's sessions and shell to the tab strip and drop-down.
struct SessionSync {
    vm: Rc<ConsoleViewModel>,
    tabs: Signal<Vec<TabItem>>,
    selected: Signal<StableId>,
    shells: Vec<&'static str>,
    shell: Signal<Option<StableId>>,
    _keep: Keep,
}

impl Control for SessionSync {
    fn measure(&self, _: Size) -> Result<Size, GafError> {
        Ok(Size::default())
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let (items, active) = tab_items(&self.vm);
        let shell = Some(shell_key(&self.vm, &self.shells));
        let stale = self.tabs.get() != items
            || active.is_some_and(|key| self.selected.get() != key)
            || self.shell.get() != shell;
        if stale {
            let _transaction = Transaction::new();
            self.tabs.set(items);
            if let Some(key) = active {
                self.selected.set(key);
            }
            self.shell.set(shell);
            context.request_animation_frame();
        }
        Ok(())
    }
}

fn session_bar(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<ConsoleViewModel>,
) -> Result<(), BindError> {
    let (items, active) = tab_items(vm);
    let tabs = Signal::new(items);
    let selected = Signal::new(active.unwrap_or(StableId::new(1)));
    let shells = shell_labels(vm);
    let shell = Signal::new(Some(shell_key(vm, &shells)));
    let chosen = vm.clone();
    let select_tab = selected.subscribe(move |key| {
        if let Some(id) = session_id(&chosen, key) {
            chosen.select_session(&id);
        }
    });
    let chooser = vm.clone();
    let select_shell = shell.subscribe(move |key: Option<StableId>| {
        if let Some(key) = key {
            chooser.set_shell(key.get().saturating_sub(1) as usize);
        }
    });
    ui.add(
        parent,
        SessionSync {
            vm: vm.clone(),
            tabs: tabs.clone(),
            selected: selected.clone(),
            shells: shells.clone(),
            shell: shell.clone(),
            _keep: Keep(vec![Box::new(select_tab), Box::new(select_shell)]),
        },
    )?;

    let bar = ui.container(
        parent,
        Panel::row("Session", vec![Track::Fill(1.), Track::Px(402.)]).gap(8.),
    )?;
    let add = vm.clone();
    let close = vm.clone();
    let reorder = vm.clone();
    let sessions = TabView::with_items("Terminal sessions", tabs.read_only(), selected)?
        .with_add_button(move || {
            add.start_terminal();
            Ok(())
        })
        .with_close_handler(move |key| {
            if let Some(id) = session_id(&close, key) {
                close.close_session(id);
            }
            Ok(())
        })
        .with_reorder_handler(move |from, to| {
            reorder.move_tab(from, to);
            Ok(())
        })
        .with_theme(theme.clone());
    ui.add(
        &bar,
        hint_items(theme, sessions, |item| {
            Some(match item.name() {
                "Add new tab" => "New session".into(),
                name if item.is_button() => name.to_owned(),
                name => format!("Switch to {name}"),
            })
        }),
    )?;
    // The tabs sit at the bottom of their strip; the session controls line up.
    let controls = ui.container(
        &bar,
        Panel::row(
            "Session controls",
            vec![Track::Px(160.), Track::Px(130.), Track::Px(96.)],
        )
        .gap(8.)
        .padding_each([0., 8., 0., 0.]),
    )?;
    let status = vm.clone();
    ui.add(
        &controls,
        Label::new(theme, move || status.status())
            .size(12.)
            .secondary()
            .align_right(),
    )?;
    let options = shells
        .iter()
        .enumerate()
        .map(|(index, label)| (StableId::new(index as u64 + 1), (*label).to_owned()))
        .collect();
    let shell_box = ComboBox::new("Shell", options, shell)?
        .with_width(130.)
        .with_theme(theme.clone());
    ui.add(
        &controls,
        hint(theme, shell_box, "Choose the shell for new sessions"),
    )?;

    let action = ui.container(
        &controls,
        Panel::row("Session action", vec![Track::Fill(1.)]),
    )?;
    let stopped = vm.clone();
    let start = ui.container(
        &action,
        Panel::row("Start session", vec![Track::Fill(1.)]).visible_when(move || !stopped.running()),
    )?;
    let starter = vm.clone();
    let start_button = Button::new("Start", Action::new(move || starter.start_terminal()))?
        .with_icon(bi("play-fill"))
        .with_appearance(ButtonAppearance::Accent)
        .with_theme(theme.clone(), None);
    ui.add(
        &start,
        hint(theme, start_button, "Start a terminal session"),
    )?;
    let running = vm.clone();
    let stop = ui.container(
        &action,
        Panel::row("Stop session", vec![Track::Fill(1.)]).visible_when(move || running.running()),
    )?;
    let stopper = vm.clone();
    let stop_button = Button::new("Stop", Action::new(move || stopper.stop_active()))?
        .with_icon(bi("stop-fill"))
        .with_tone(Tone::Danger)
        .with_theme(theme.clone(), None);
    ui.add(&stop, hint(theme, stop_button, "Stop the active session"))?;
    Ok(())
}

/// A toolbar button's label, icon, tooltip and action.
type Command = (
    &'static str,
    &'static str,
    &'static str,
    fn(&ConsoleViewModel),
);

fn commands(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<ConsoleViewModel>,
) -> Result<(), BindError> {
    let bar = ui.container(parent, StackPanel::horizontal().with_spacing(8.))?;
    let split = Button::new("Split", Action::new(|| {}))?
        .with_icon(bi("layout-split"))
        .with_toggle(vm.split.clone())
        .with_theme(theme.clone(), None);
    ui.add(
        &bar,
        hint(theme, split, "Show two terminal panels side by side"),
    )?;
    let actions: [Command; 5] = [
        (
            "Copy command",
            "clipboard",
            "Copy the typed command",
            ConsoleViewModel::copy_command,
        ),
        (
            "Copy output",
            "copy",
            "Copy the terminal output",
            ConsoleViewModel::copy_output,
        ),
        (
            "Export",
            "download",
            "Save this session to a file",
            ConsoleViewModel::export_session,
        ),
        (
            "Import",
            "upload",
            "Load a saved session",
            ConsoleViewModel::import_session,
        ),
        (
            "Clear",
            "eraser",
            "Clear the terminal output",
            ConsoleViewModel::clear_output,
        ),
    ];
    for (label, icon, tip, run) in actions {
        let vm = vm.clone();
        let button = Button::new(
            label,
            Action::new(move || {
                // A repeated notice must change the signal to show again.
                vm.app.notice.set(None);
                run(&vm);
            }),
        )?
        .with_icon(bi(icon))
        .with_theme(theme.clone(), None);
        ui.add(&bar, hint(theme, button, tip))?;
    }
    Ok(())
}

/// The output panels side by side, with the suggestion popup over their bottom.
struct Outputs {
    vm: Rc<ConsoleViewModel>,
}

#[derive(Clone, Copy)]
struct OutputsLayout {
    panels: usize,
}

impl Control for Outputs {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(OutputsLayout {
            panels: if self.vm.split.get() { 2 } else { 1 },
        }))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, "Terminal outputs"))
    }
}

impl PanelLayout for OutputsLayout {
    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let (x, y) = (bounds.origin().x(), bounds.origin().y());
        let (width, height) = (bounds.size().width(), bounds.size().height());
        let each = (width - 8. * (self.panels - 1) as f32).max(0.) / self.panels as f32;
        let mut result = BTreeMap::new();
        for (index, child) in children.iter().enumerate() {
            let area = if index < self.panels {
                rect(x + (each + 8.) * index as f32, y, each, height)?
            } else {
                let popup = child.desired_size().height().min(height);
                rect(x, y + height - popup, width, popup)?
            };
            result.insert(child.id(), area);
        }
        Ok(result)
    }
}

fn outputs(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<ConsoleViewModel>,
) -> Result<(), BindError> {
    let area = ui.container(parent, Outputs { vm: vm.clone() })?;
    for index in 0..2 {
        ui.add(&area, TerminalPanel::new(theme.clone(), vm.clone(), index))?;
    }
    ui.add(&area, Suggestions::new(theme.clone(), vm.clone()))?;
    Ok(())
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Result<Rect, GafError> {
    Rect::new(Point::new(x, y)?, Size::new(width.max(0.), height.max(0.))?)
}

fn hex(value: u32, alpha: u8) -> Color {
    let [_, red, green, blue] = value.to_be_bytes();
    Color::rgba(red, green, blue, alpha)
}

/// One view of the active session's screen, painted with the terminal settings.
/// While focused, keys go to the shell.
struct TerminalPanel {
    theme: ThemeService,
    vm: Rc<ConsoleViewModel>,
    index: usize,
    bounds: Rect,
    offset: Cell<f32>,
    pointer: Option<Point>,
    grab: Option<f32>,
    focused: bool,
    last_line: RefCell<String>,
}

impl TerminalPanel {
    fn new(theme: ThemeService, vm: Rc<ConsoleViewModel>, index: usize) -> Self {
        Self {
            theme,
            vm,
            index,
            bounds: Rect::default(),
            offset: Cell::new(0.),
            pointer: None,
            grab: None,
            focused: false,
            last_line: RefCell::default(),
        }
    }

    fn line_height(&self) -> f32 {
        self.vm.app.settings().terminal_font_size * 1.625
    }

    fn extent(&self) -> f32 {
        self.vm.output().lines.len() as f32 * self.line_height() + 2. * PADDING
    }

    fn limit(&self) -> f32 {
        (self.extent() - self.bounds.size().height()).max(0.)
    }

    fn bar(&self) -> Result<Option<ScrollBar>, GafError> {
        ScrollBar::new(self.bounds, self.extent(), self.offset.get(), false, false)
    }

    /// Scrolls by the user's choice, which decides whether new output is followed.
    fn scroll_to(&self, offset: f32) -> bool {
        let limit = self.limit();
        let before = self.offset.get().min(limit);
        self.vm
            .record_scroll(self.index, before, before >= limit - 2.);
        let next = offset.clamp(0., limit);
        self.offset.set(next);
        self.vm.record_scroll(self.index, next, next >= limit - 2.);
        next != before
    }

    fn send(&self, key: &str, control: bool, shift: bool, text: Option<String>) -> bool {
        self.vm.terminal_focused.set(true);
        self.vm.key(
            &KeyPress {
                key: key.to_owned(),
                control,
                shift,
                text,
            },
            &mut Cx::default(),
        )
    }

    fn keyboard(&self, event: &InputEvent) -> bool {
        let named = |key: &str| self.send(key, false, false, None);
        match event {
            InputEvent::TextCommit(text) => {
                self.send(&text.to_lowercase(), false, false, Some(text.clone()))
            }
            InputEvent::Space { .. } => self.send(" ", false, false, Some(" ".into())),
            InputEvent::Backspace => named("backspace"),
            InputEvent::Activate => named("enter"),
            InputEvent::Dismiss => named("escape"),
            InputEvent::TraverseFocus { backward } => self.send("tab", false, *backward, None),
            InputEvent::Scroll(ScrollAction::PageUp) => named("pageup"),
            InputEvent::Scroll(ScrollAction::PageDown) => named("pagedown"),
            InputEvent::EditKey { key, extend, word } => {
                let name = match key {
                    EditKey::Left => "left",
                    EditKey::Right => "right",
                    EditKey::Up => "up",
                    EditKey::Down => "down",
                    EditKey::Home => "home",
                    EditKey::End => "end",
                    EditKey::Delete => "delete",
                    // Other editing commands arrive again as shortcuts.
                    _ => return false,
                };
                self.send(name, *word, *extend, None)
            }
            InputEvent::Undo => self.send("z", true, false, None),
            InputEvent::Accelerator(name) => {
                let mut parts: Vec<&str> = name.split('+').collect();
                let key = parts.pop().unwrap_or_default().to_lowercase();
                self.send(
                    &key,
                    parts.contains(&"Ctrl"),
                    parts.contains(&"Shift"),
                    None,
                )
            }
            _ => false,
        }
    }

    fn paint_output(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let settings = self.vm.app.settings();
        let size = settings.terminal_font_size;
        let line_height = self.line_height();
        let family = self.vm.font_family();
        let output = self.vm.output();
        let (left, top) = (
            self.bounds.origin().x() + PADDING,
            self.bounds.origin().y() + PADDING,
        );
        let height = self.bounds.size().height();
        if output.lines.is_empty() {
            self.vm.record_scroll(self.index, 0., true);
            self.offset.set(0.);
            self.last_line.borrow_mut().clear();
            let text = "Start a shell to begin.";
            let width = TextMeasure::width(text, 13., TextStyle::BODY);
            return draw(
                context,
                self.bounds.origin().x() + (self.bounds.size().width() - width) / 2.,
                self.bounds.origin().y() + height / 2.,
                text,
                13.,
                TextStyle::BODY,
                hex(0x8fa2b3, 255),
            );
        }
        let limit = self.limit();
        let offset = if self.vm.follows(self.index) {
            limit
        } else {
            self.offset.get().min(limit)
        };
        self.offset.set(offset);
        let bottom = self.bounds.origin().y() + height;
        let first = ((offset - PADDING) / line_height).floor().max(0.) as usize;
        for (row, line) in output.lines.iter().enumerate().skip(first) {
            let y = top + row as f32 * line_height - offset;
            if y >= bottom {
                break;
            }
            let mut x = left;
            for span in line {
                let weight = if span.bold {
                    FontWeight::Bold
                } else {
                    FontWeight::Regular
                };
                let style = TextStyle::new(FontRole::Family(family), weight);
                draw(
                    context,
                    x,
                    y + line_height / 2.,
                    &span.text,
                    size,
                    style,
                    hex(span.color, 255),
                )?;
                x += TextMeasure::width(&span.text, size, style);
            }
        }
        if let Some((row, column)) = output.cursor {
            let cell = self.vm.cell_width();
            let (drop, width, thickness) = match settings.terminal_cursor_style.as_str() {
                "underline" => (line_height - 2., cell, 2.),
                "bar" => (0., 2., line_height),
                _ => (0., cell, line_height),
            };
            context.fill_rect(
                rect(
                    left + f32::from(column) * cell,
                    top + row as f32 * line_height + drop - offset,
                    width,
                    thickness,
                )?,
                hex(CYAN, 128),
            );
        }
        if let Some(line) = output.lines.iter().rev().find(|line| !line.is_empty()) {
            *self.last_line.borrow_mut() = line.iter().map(|span| span.text.as_str()).collect();
        }
        Ok(())
    }
}

impl Control for TerminalPanel {
    fn is_visible(&self) -> bool {
        self.index == 0 || self.vm.split.get()
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let (width, height) = (self.bounds.size().width(), self.bounds.size().height());
        if width <= 2. * PADDING || height <= 2. * PADDING {
            return Ok(());
        }
        // Both panels are the same size, so the first one sizes the shells.
        if self.index == 0 {
            self.vm.fit_panel(
                width - 2. * PADDING - ScrollBar::SIZE,
                height - 2. * PADDING,
            );
        }
        let settings = self.vm.app.settings();
        let background = match settings.terminal_theme.as_str() {
            "midnight" => 0x0b1021,
            "slate" => 0x202c38,
            _ => 0x050b12,
        };
        let alpha = (f32::from(settings.terminal_opacity) * 2.55).round() as u8;
        let palette = FluentPalette::of(&self.theme);
        context.draw_surface(
            self.bounds,
            CornerRadii::all(8.),
            hex(background, alpha),
            if self.focused {
                palette.accent
            } else {
                palette.card_stroke
            },
            1.,
        );
        context.set_text_cursor_area(self.bounds);
        let mut clip = context.push_clip(self.bounds);
        self.paint_output(&mut clip)?;
        if let Some(bar) = self.bar()? {
            let over = self.grab.is_some()
                || self
                    .pointer
                    .is_some_and(|point| bar.track().contains(point));
            bar.paint(&mut clip, &FluentPalette::dark(palette.accent), over)?;
        }
        Ok(())
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
        self.vm.terminal_focused.set(focused);
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        let changed = self.pointer.is_some() != position.is_some();
        self.pointer = position;
        changed
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase != EventPhase::Target {
            return Ok(false);
        }
        Ok(match event {
            InputEvent::PointerPressed(point) | InputEvent::ActivateAt(point)
                if self.bounds.contains(*point) =>
            {
                self.vm.terminal_focused.set(true);
                if let Some(bar) = self.bar()?.filter(|bar| bar.track().contains(*point)) {
                    let grab = bar.grab(*point);
                    self.scroll_to(bar.seek(*point, grab));
                    if matches!(event, InputEvent::PointerPressed(_)) {
                        self.grab = Some(grab);
                    }
                }
                true
            }
            InputEvent::PointerMoved(point) => match (self.grab, self.bar()?) {
                (Some(grab), Some(bar)) => self.scroll_to(bar.seek(*point, grab)),
                _ => false,
            },
            InputEvent::PointerReleased(_) | InputEvent::PointerCancelled => {
                self.grab.take().is_some()
            }
            InputEvent::ScrollAt { delta, .. } => {
                let amount = match *delta {
                    ScrollDelta::Lines(lines) => lines as f32 * self.line_height() * 3.,
                    ScrollDelta::Pixels(pixels) => pixels as f32,
                    ScrollDelta::Pages(pages) => pages as f32 * self.bounds.size().height(),
                };
                self.scroll_to(self.offset.get() + amount)
            }
            _ if self.focused => self.keyboard(event),
            _ => false,
        })
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((
            SemanticRole::Group,
            if self.index == 0 {
                "Terminal output"
            } else {
                "Split terminal output"
            },
        ))
    }

    fn semantic_value_snapshot(&self) -> Option<String> {
        Some(self.last_line.borrow().clone())
    }
}

/// Suggestions over the command input: a list and the selected one's details.
struct Suggestions {
    theme: ThemeService,
    vm: Rc<ConsoleViewModel>,
    bounds: Rect,
    list_scroll: Cell<f32>,
    detail_scroll: Cell<f32>,
    detail_extent: Cell<f32>,
    /// The selection last painted, to keep a newly selected row in view.
    shown: Cell<Option<usize>>,
    hovered: Option<Point>,
    pressed: Option<usize>,
}

impl Suggestions {
    fn new(theme: ThemeService, vm: Rc<ConsoleViewModel>) -> Self {
        Self {
            theme,
            vm,
            bounds: Rect::default(),
            list_scroll: Cell::new(0.),
            detail_scroll: Cell::new(0.),
            detail_extent: Cell::new(0.),
            shown: Cell::new(None),
            hovered: None,
            pressed: None,
        }
    }

    fn list_width(&self) -> f32 {
        (self.bounds.size().width() * 0.48).floor()
    }

    fn list_limit(&self) -> f32 {
        let rows = self.vm.suggestions.get().len() as f32;
        (rows * POPUP_ROW + 8. - self.bounds.size().height()).max(0.)
    }

    fn row_bounds(&self, index: usize) -> Result<Rect, GafError> {
        rect(
            self.bounds.origin().x() + 4.,
            self.bounds.origin().y() + 4. + index as f32 * POPUP_ROW - self.list_scroll.get(),
            self.list_width() - 8.,
            POPUP_ROW,
        )
    }

    fn row_at(&self, point: Point) -> Option<usize> {
        if !self.bounds.contains(point) {
            return None;
        }
        (0..self.vm.suggestions.get().len())
            .find(|index| self.row_bounds(*index).is_ok_and(|row| row.contains(point)))
    }

    fn accept(&self, index: usize) {
        self.vm.accept_suggestion(index, &mut Cx::default());
    }

    fn paint_row(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        suggestion: &CommandAutocompleteSuggestion,
        row: Rect,
        selected: bool,
    ) -> Result<(), GafError> {
        let (x, y) = (row.origin().x(), row.origin().y());
        if selected {
            context.fill_rounded_rect(row, CornerRadii::all(4.), palette.subtle_pressed);
            context.fill_rounded_rect(
                rect(x, y + 16., 3., POPUP_ROW - 32.)?,
                CornerRadii::all(1.5),
                palette.accent,
            );
        } else if self.hovered.is_some_and(|point| row.contains(point)) {
            context.fill_rounded_rect(row, CornerRadii::all(4.), palette.subtle_hover);
        }
        let name = suggestion
            .icon
            .trim_start_matches("bi ")
            .trim_start_matches("bi-");
        let icon = if Icon::base("bi").find(name).is_some() {
            name
        } else {
            "terminal"
        };
        glyph(
            context,
            x + 20.,
            y + POPUP_ROW / 2.,
            icon,
            14.,
            palette.accent_text,
        )?;
        let left = x + 40.;
        let width = (x + row.size().width() - 8. - left).max(0.);
        let badges: Vec<(&str, Color)> = [
            (suggestion.frequently_used, "frequent", palette.success),
            (suggestion.recently_used, "recent", palette.accent_text),
        ]
        .into_iter()
        .filter(|(used, ..)| *used)
        .map(|(_, text, color)| (text, color))
        .collect();
        let badge_width = |text: &str| TextMeasure::width(text, 11., TextStyle::BODY) + 10.;
        let reserved: f32 = badges.iter().map(|(text, _)| badge_width(text) + 6.).sum();
        let label = fit(&suggestion.label, 13., TextStyle::BODY, width - reserved);
        draw(
            context,
            left,
            y + 17.,
            &label,
            13.,
            TextStyle::BODY,
            palette.text,
        )?;
        let mut badge = left + TextMeasure::width(&label, 13., TextStyle::BODY) + 6.;
        for (text, color) in badges {
            context.draw_surface(
                rect(badge, y + 9., badge_width(text), 16.)?,
                CornerRadii::all(4.),
                Color::default(),
                color,
                1.,
            );
            draw(
                context,
                badge + 5.,
                y + 17.,
                text,
                11.,
                TextStyle::BODY,
                color,
            )?;
            badge += badge_width(text) + 6.;
        }
        let detail = suggestion
            .description
            .as_deref()
            .unwrap_or(&suggestion.command_line);
        draw(
            context,
            left,
            y + 36.,
            &fit(detail, 11., TextStyle::BODY, width),
            11.,
            TextStyle::BODY,
            palette.text_secondary,
        )
    }

    fn paint_detail(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        active: &CommandAutocompleteSuggestion,
        area: Rect,
    ) -> Result<(), GafError> {
        let x = area.origin().x() + 12.;
        let width = (area.size().width() - 24.).max(0.);
        let top = area.origin().y() + 12. - self.detail_scroll.get();
        let mut y = top;
        let mono = TextStyle::new(FontRole::Family(MONO), FontWeight::Regular);
        let line = |context: &mut RenderContext,
                    y: f32,
                    text: &str,
                    size: f32,
                    style: TextStyle,
                    color: Color| {
            draw(
                context,
                x,
                y + size * 0.7,
                &fit(text, size, style, width),
                size,
                style,
                color,
            )
        };
        line(context, y, &active.command_line, 13., mono, palette.text)?;
        y += 24.;
        let description = active
            .description
            .as_deref()
            .unwrap_or("No description indexed");
        for text in wrap(description, 12., width) {
            line(
                context,
                y,
                &text,
                12.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
            y += 18.;
        }
        y += 8.;
        let stats = [
            ("Usage", active.usage_count.to_string()),
            (
                "Option",
                active
                    .options
                    .first()
                    .map_or_else(|| "-".into(), |option| option.name.clone()),
            ),
            (
                "Argument",
                active
                    .arguments
                    .first()
                    .map_or_else(|| "-".into(), |argument| argument.name.clone()),
            ),
        ];
        let stat = (width - 16.).max(0.) / 3.;
        for (index, (name, value)) in stats.iter().enumerate() {
            let left = x + index as f32 * (stat + 8.);
            context.draw_surface(
                rect(left, y, stat, 42.)?,
                CornerRadii::all(4.),
                palette.card,
                palette.card_stroke,
                1.,
            );
            draw(
                context,
                left + 8.,
                y + 13.,
                name,
                11.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
            draw(
                context,
                left + 8.,
                y + 30.,
                &fit(value, 12., TextStyle::BODY, stat - 16.),
                12.,
                TextStyle::BODY,
                palette.text,
            )?;
        }
        y += 54.;
        let none = "No description";
        let options = active.options.iter().map(|option| {
            let mut name = option.name.clone();
            if let Some(short) = &option.short_name {
                name = format!("{short}, {name}");
            }
            if option.takes_value {
                name.push_str(" <value>");
            }
            let description = option.description.as_deref().unwrap_or(none);
            (name, description, palette.accent_text)
        });
        let arguments = active.arguments.iter().map(|argument| {
            let required = if argument.required { " *" } else { "" };
            let description = argument.description.as_deref().unwrap_or(none);
            (
                format!("{}{required}", argument.name),
                description,
                palette.warning,
            )
        });
        let example = active.examples.first().map_or_else(
            || active.command_line.clone(),
            |example| example.command_line.clone(),
        );
        let sections: [(&str, Vec<DetailRow<'_>>); 3] = [
            ("Options", options.collect()),
            ("Arguments", arguments.collect()),
            ("Example", vec![(example, "", palette.text)]),
        ];
        for (title, rows) in sections {
            if rows.is_empty() {
                continue;
            }
            line(
                context,
                y,
                title,
                12.,
                TextStyle::STRONG,
                palette.text_secondary,
            )?;
            y += 22.;
            for (name, description, color) in rows {
                let limit = if description.is_empty() {
                    width
                } else {
                    width * 0.5
                };
                let name = fit(&name, 12., mono, limit);
                draw(context, x, y + 8., &name, 12., mono, color)?;
                let column = (TextMeasure::width(&name, 12., mono) + 8.).max(88.);
                if !description.is_empty() {
                    draw(
                        context,
                        x + column,
                        y + 8.,
                        &fit(description, 12., TextStyle::BODY, width - column),
                        12.,
                        TextStyle::BODY,
                        palette.text_secondary,
                    )?;
                }
                y += 22.;
            }
            y += 8.;
        }
        self.detail_extent.set(y - top + 16.);
        Ok(())
    }
}

/// A name, its description and the name's color.
type DetailRow<'a> = (String, &'a str, Color);

/// Breaks `text` into lines that fit `width`.
fn wrap(text: &str, size: f32, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line)
                if TextMeasure::width(&format!("{line} {word}"), size, TextStyle::BODY)
                    <= width =>
            {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

impl Control for Suggestions {
    fn is_visible(&self) -> bool {
        !self.vm.suggestions.get().is_empty()
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        let rows = self.vm.suggestions.get().len() as f32;
        let height = (rows * POPUP_ROW + 8.).clamp(240., 400.);
        Size::new(available.width(), height.min(available.height()))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let suggestions = self.vm.suggestions.get();
        let Some(last) = suggestions.len().checked_sub(1) else {
            return Ok(());
        };
        let selected = self.vm.selected.get().min(last);
        let height = self.bounds.size().height();
        if self.shown.replace(Some(selected)) != Some(selected) {
            let top = selected as f32 * POPUP_ROW;
            let scroll = self.list_scroll.get();
            self.list_scroll
                .set(scroll.min(top).max(top + POPUP_ROW + 8. - height));
            self.detail_scroll.set(0.);
        }
        self.list_scroll
            .set(self.list_scroll.get().clamp(0., self.list_limit()));
        let palette = FluentPalette::of(&self.theme);
        context.draw_surface(
            self.bounds,
            CornerRadii::all(8.),
            palette.flyout,
            palette.flyout_stroke,
            1.,
        );
        let mut clip = context.push_clip(self.bounds);
        let list = self.list_width();
        {
            let mut rows = clip.push_clip(rect(
                self.bounds.origin().x(),
                self.bounds.origin().y(),
                list,
                height,
            )?);
            for (index, suggestion) in suggestions.iter().enumerate() {
                let row = self.row_bounds(index)?;
                self.paint_row(&mut rows, &palette, suggestion, row, index == selected)?;
            }
        }
        clip.fill_rect(
            rect(
                self.bounds.origin().x() + list,
                self.bounds.origin().y(),
                1.,
                height,
            )?,
            palette.divider,
        );
        let area = rect(
            self.bounds.origin().x() + list + 1.,
            self.bounds.origin().y(),
            self.bounds.size().width() - list - 1.,
            height,
        )?;
        let mut detail = clip.push_clip(area);
        self.paint_detail(&mut detail, &palette, &suggestions[selected], area)
    }

    // Focusable so that a press is not passed on, but never takes the focus
    // from the command input.
    fn focusable(&self) -> bool {
        true
    }

    fn allows_focus_on_interaction(&self) -> bool {
        false
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        std::mem::replace(&mut self.hovered, position) != position
    }

    fn on_event(&mut self, event: &InputEvent, _: EventPhase) -> Result<bool, GafError> {
        Ok(match event {
            InputEvent::PointerPressed(point) if self.bounds.contains(*point) => {
                self.pressed = self.row_at(*point);
                true
            }
            InputEvent::PointerReleased(point) => {
                if let Some(index) = self.pressed.take() {
                    if self.row_at(*point) == Some(index) {
                        self.accept(index);
                    }
                }
                true
            }
            InputEvent::ActivateAt(point) => match self.row_at(*point) {
                Some(index) => {
                    self.accept(index);
                    true
                }
                None => false,
            },
            InputEvent::ScrollAt { position, delta } => {
                let amount = match *delta {
                    ScrollDelta::Lines(lines) => lines as f32 * 48.,
                    ScrollDelta::Pixels(pixels) => pixels as f32,
                    ScrollDelta::Pages(pages) => pages as f32 * self.bounds.size().height(),
                };
                if position.x() < self.bounds.origin().x() + self.list_width() {
                    let next = self.list_scroll.get() + amount;
                    self.list_scroll.set(next.clamp(0., self.list_limit()));
                } else {
                    let limit = (self.detail_extent.get() - self.bounds.size().height()).max(0.);
                    let next = self.detail_scroll.get() + amount;
                    self.detail_scroll.set(next.clamp(0., limit));
                }
                true
            }
            _ => false,
        })
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::List, "Command suggestions"))
    }

    fn semantic_items(&self) -> Vec<SemanticItem> {
        let selected = self.vm.selected.get();
        self.vm
            .suggestions
            .get()
            .iter()
            .enumerate()
            .filter_map(|(index, suggestion)| {
                Some(SemanticItem::new(
                    StableId::new(index as u64 + 1),
                    suggestion.command_line.clone(),
                    self.row_bounds(index).ok()?,
                    selected == index,
                ))
            })
            .collect()
    }

    fn activate_semantic_item(&mut self, key: StableId) -> Result<bool, GafError> {
        self.accept(key.get().saturating_sub(1) as usize);
        Ok(true)
    }
}

/// Wraps the command input, taking the keys that drive the suggestions before
/// the text box sees them.
struct CommandKeys {
    vm: Rc<ConsoleViewModel>,
}

struct Cover;

impl PanelLayout for Cover {
    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        Ok(children.iter().map(|child| (child.id(), bounds)).collect())
    }
}

impl CommandKeys {
    fn send(&self, key: &str, shift: bool) -> bool {
        let cx = &mut Cx {
            focused: Some(Rc::as_ptr(&self.vm.command)),
            ..Cx::default()
        };
        let key = KeyPress {
            key: key.to_owned(),
            control: false,
            shift,
            text: None,
        };
        let handled = self.vm.key(&key, cx);
        // The text box keeps its focus here, so there is none to restore.
        self.vm.refocus.set(false);
        handled
    }
}

impl Control for CommandKeys {
    fn is_visible(&self) -> bool {
        self.vm.running()
    }

    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(Cover))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase != EventPhase::Capture {
            return Ok(false);
        }
        Ok(match event {
            InputEvent::EditKey {
                key: EditKey::Up, ..
            } => self.send("up", false),
            InputEvent::EditKey {
                key: EditKey::Down, ..
            } => self.send("down", false),
            InputEvent::TraverseFocus { backward } => self.send("tab", *backward),
            InputEvent::Dismiss => self.send("escape", false),
            _ => false,
        })
    }
}

fn input_row(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<ConsoleViewModel>,
) -> Result<(), BindError> {
    let row = ui.container(
        parent,
        Panel::row(
            "Command input",
            vec![Track::Px(12.), Track::Fill(1.), Track::Px(20.)],
        )
        .gap(8.),
    )?;
    ui.add(
        &row,
        Label::fixed(theme, "$")
            .size(16.)
            .strong()
            .ink(Ink::Success),
    )?;
    let field = ui.container(&row, Panel::row("Command field", vec![Track::Fill(1.)]))?;
    let keys = ui.container(&field, CommandKeys { vm: vm.clone() })?;
    let submitted = vm.clone();
    ui.add(
        &keys,
        TextBox::new(
            "Command",
            Binding::new(vm.command.text(), String::clone, |value| {
                Ok(value.to_owned())
            }),
        )
        .with_placeholder(vm.command.placeholder())
        .with_font_family(MONO)
        .with_stretch()
        .with_submit_command(Action::new(move || {
            if let Some(submit) = submitted.command.submit() {
                submit(&mut Cx::default());
            }
        }))
        .with_theme(theme.clone(), None),
    )?;
    let stopped = vm.clone();
    let disabled = ui.container(
        &field,
        Panel::row("Command unavailable", vec![Track::Fill(1.)])
            .padding_each([11., 6., 11., 6.])
            .card(theme)
            .visible_when(move || !stopped.running()),
    )?;
    let value = vm.clone();
    ui.add(
        &disabled,
        Label::new(theme, move || {
            let text = value.command.value();
            if text.is_empty() {
                value.command.placeholder()
            } else {
                text
            }
        })
        .ink(Ink::Tertiary),
    )?;
    // A wrapper, so the field keeps its width while the spinner is hidden.
    let busy = ui.container(&row, Panel::row("Search progress", vec![Track::Fill(1.)]))?;
    ui.add(
        &busy,
        Spinner::new_indeterminate("Searching", vm.loading.read_only())?
            .with_size(16.)
            .with_theme(theme.clone()),
    )?;
    Ok(())
}
