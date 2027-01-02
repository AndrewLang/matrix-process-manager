//! Pieces the Docker, SSH Keys and Startup Apps pages share.

use super::{
    layout::{Panel, Track},
    widgets::{Action, Ink, Keep, Label},
};
use crate::ui::kit::TextInput;
use gaf::{
    BindError, Binding, Button, ComboBox, ControlTreeBuilder, FluentPalette, GafError, InfoBar,
    InfoBarSeverity, ScrollView, Signal, Size, Spinner, StableId, TextBox, ThemeService, ViewScope,
};
use std::{
    any::Any,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

/// A stable key for a row named by `text`.
pub fn id_of(text: &str) -> StableId {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    // The top of the range is left to the controls' own keys.
    StableId::new((hasher.finish() >> 1) | 1)
}

pub fn button(theme: &ThemeService, label: &str, action: Action) -> Result<Button, GafError> {
    Ok(Button::new(label, action)?.with_theme(theme.clone(), None))
}

pub fn text_box(
    theme: &ThemeService,
    label: &str,
    input: &Rc<TextInput>,
    placeholder: &str,
) -> TextBox<String> {
    TextBox::new(label, binding(input))
        .with_placeholder(placeholder)
        .with_stretch()
        .with_theme(theme.clone(), None)
}

pub fn binding(input: &Rc<TextInput>) -> Binding<String> {
    Binding::new(input.text(), String::clone, |value| Ok(value.to_owned()))
}

/// A combo box choosing the index `value` holds.
pub fn choice(
    theme: &ThemeService,
    label: &str,
    options: &[&str],
    value: &Signal<usize>,
) -> Result<(ComboBox, Vec<Box<dyn Any>>), GafError> {
    let key = |index: usize| StableId::new(index as u64 + 1);
    let selected = Signal::new(Some(key(value.get())));
    let options = options
        .iter()
        .enumerate()
        .map(|(index, name)| (key(index), (*name).to_owned()))
        .collect();
    let to_value = value.clone();
    let from_control = selected.subscribe(move |selected: Option<StableId>| {
        if let Some(selected) = selected {
            to_value.set(selected.get().saturating_sub(1) as usize);
        }
    });
    let to_control = selected.clone();
    let from_value = value.subscribe(move |index| {
        to_control.set(Some(key(index)));
    });
    let combo = ComboBox::new(label, options, selected)?.with_theme(theme.clone());
    Ok((combo, vec![Box::new(from_control), Box::new(from_value)]))
}

/// A spinner shown while `active` is true; it keeps its place otherwise.
pub fn spinner(
    theme: &ThemeService,
    label: &str,
    active: &Signal<bool>,
) -> Result<Spinner, GafError> {
    Ok(Spinner::new_indeterminate(label, active.read_only())?
        .with_size(20.)
        .with_theme(theme.clone()))
}

/// A card with a caption, a large live value and a note. Of several values,
/// those not empty are drawn over each other, to change the value's color.
pub fn stat_card(
    ui: &mut ControlTreeBuilder,
    row: &ViewScope,
    theme: &ThemeService,
    label: &'static str,
    values: Vec<(Ink, Box<dyn Fn() -> String>)>,
    note: impl Fn() -> String + 'static,
) -> Result<(), BindError> {
    let card = ui.container(
        row,
        Panel::column(label, vec![Track::Px(18.), Track::Px(32.), Track::Px(16.)])
            .gap(2.)
            .padding(12.)
            .card(theme),
    )?;
    ui.add(&card, Label::fixed(theme, label).size(12.).secondary())?;
    let stack = ui.container(&card, Panel::row(label, Vec::new()))?;
    for (ink, value) in values {
        ui.add(&stack, Label::new(theme, value).size(24.).strong().ink(ink))?;
    }
    ui.add(&card, Label::new(theme, note).size(11.).secondary())?;
    Ok(())
}

/// The height of a row of [`stat_card`]s.
pub const STATS_HEIGHT: f32 = 96.;

fn bar_height(text: &str) -> f32 {
    match text.len() {
        0 => 0.,
        1..=100 => 48.,
        _ => 72.,
    }
}

/// The height [`notices`] needs, which is zero while there is nothing to show.
pub fn notices_height(
    error: &Signal<String>,
    message: Option<&Signal<String>>,
) -> impl Fn() -> f32 + 'static {
    let error = error.clone();
    let message = message.cloned();
    move || {
        let error = bar_height(&error.get());
        let message = message
            .as_ref()
            .map_or(0., |message| bar_height(&message.get()));
        let gap = if error > 0. && message > 0. { 8. } else { 0. };
        error + gap + message
    }
}

/// Info bars for a screen's error and status message.
pub fn notices(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    error: &Signal<String>,
    message: Option<&Signal<String>>,
) -> Result<(), BindError> {
    let mut sources = vec![(error.clone(), "Error", InfoBarSeverity::Error)];
    if let Some(message) = message {
        sources.push((message.clone(), "Done", InfoBarSeverity::Success));
    }
    let shown: Vec<Signal<String>> = sources.iter().map(|source| source.0.clone()).collect();
    let panel = ui.container(
        parent,
        Panel::adaptive_column("Notices", move |_| {
            // Closed bars leave the layout; the last track is for `Keep`.
            shown
                .iter()
                .map(|text| bar_height(&text.get()))
                .filter(|height| *height > 0.)
                .chain([0.])
                .map(Track::Px)
                .collect()
        })
        .gap(8.),
    )?;
    let mut keep: Vec<Box<dyn Any>> = Vec::new();
    for (text, title, severity) in sources {
        let open = Signal::new(!text.get().is_empty());
        let shown = open.clone();
        keep.push(Box::new(text.subscribe(move |text: String| {
            shown.set(!text.is_empty());
        })));
        ui.add(
            &panel,
            InfoBar::new(title, "-", Signal::new(severity).read_only(), open)?
                .with_message_binding(move || text.get())
                .with_closable(|| false)
                .with_theme(theme.clone()),
        )?;
    }
    ui.add(&panel, Keep(keep))?;
    Ok(())
}

/// A spinner and text in the middle of the space, while `shown` is true.
pub fn loading(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    text: &'static str,
    active: &Signal<bool>,
    shown: impl Fn() -> bool + 'static,
) -> Result<(), BindError> {
    let width = gaf::TextMeasure::width(text, 14., gaf::TextStyle::BODY).ceil() + 4.;
    let row = ui.container(
        parent,
        Panel::row(
            text,
            vec![
                Track::Fill(1.),
                Track::Px(20.),
                Track::Px(width),
                Track::Fill(1.),
            ],
        )
        .gap(8.)
        .visible_when(shown),
    )?;
    ui.add(&row, Panel::row("Spacer", Vec::new()))?;
    ui.add(&row, spinner(theme, text, active)?)?;
    ui.add(&row, Label::fixed(theme, text).secondary())?;
    Ok(())
}

/// A vertical scroll view of fixed content; add exactly one child to it.
pub fn scroll_area(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    name: &str,
    width: f32,
    height: f32,
) -> Result<ViewScope, BindError> {
    let size = Size::new(width, height)?;
    let colors = theme.clone();
    ui.container(
        parent,
        ScrollView::new(name, size, size).with_overlay_scroll_bar(move || {
            let palette = FluentPalette::of(&colors);
            (palette.card, palette.control_strong_fill)
        }),
    )
}
