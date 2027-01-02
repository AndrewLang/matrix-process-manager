//! Side panes that collapse to a narrow strip, remembered in settings.

use super::{
    layout::{Panel, Track},
    widgets::{bi, Action, Label},
};
use crate::ui::view_models::AppViewModel;
use gaf::{
    BindError, Button, ButtonAppearance, ControlTreeBuilder, Signal, ThemeService, ToolTip,
    ViewScope,
};
use std::rc::Rc;

/// The width of a collapsed pane.
const STRIP: f32 = 40.;
const HEADER: f32 = 40.;

/// Which edge of the page the pane is on, which the chevrons point to.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

/// The track width of `pane`, whose expanded width is `full`.
pub fn width(app: &AppViewModel, pane: &str, full: f32) -> f32 {
    if app.pane_collapsed(pane) {
        STRIP
    } else {
        full
    }
}

/// A card with a title, a collapse button and the returned scope for the
/// pane's content; collapsed it is a strip with an expand button. The pane is
/// hidden while `visible` returns false.
#[allow(clippy::too_many_arguments)]
pub fn side_pane(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    app: &Rc<AppViewModel>,
    pane: &'static str,
    side: Side,
    title: impl Fn() -> String + 'static,
    visible: impl Fn() -> bool + 'static,
) -> Result<ViewScope, BindError> {
    let card = ui.container(
        parent,
        Panel::column(pane, vec![Track::Fill(1.)])
            .padding(1.)
            .card(theme)
            .visible_when(visible),
    )?;
    let state = app.clone();
    let open = ui.container(
        &card,
        Panel::column("Pane", vec![Track::Px(HEADER), Track::Fill(1.)])
            .visible_when(move || !state.pane_collapsed(pane)),
    )?;
    let header = ui.container(
        &open,
        Panel::row("Pane header", vec![Track::Fill(1.), Track::Px(32.)])
            .gap(8.)
            .padding_each([12., 4., 4., 4.]),
    )?;
    ui.add(&header, Label::new(theme, title).strong())?;
    let (collapse, expand) = match side {
        Side::Left => ("chevron-double-left", "chevron-double-right"),
        Side::Right => ("chevron-double-right", "chevron-double-left"),
    };
    toggle_button(ui, &header, theme, app, pane, "Collapse", collapse)?;
    let content = ui.container(&open, Panel::column("Pane content", vec![Track::Fill(1.)]))?;

    let state = app.clone();
    let strip = ui.container(
        &card,
        Panel::column("Collapsed pane", vec![Track::Px(32.)])
            .padding_each([3., 4., 3., 4.])
            .visible_when(move || state.pane_collapsed(pane)),
    )?;
    toggle_button(ui, &strip, theme, app, pane, "Expand", expand)?;
    Ok(content)
}

fn toggle_button(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    app: &Rc<AppViewModel>,
    pane: &'static str,
    name: &'static str,
    icon: &str,
) -> Result<(), BindError> {
    let model = app.clone();
    let button = Button::icon_only(name, bi(icon), Action::new(move || model.toggle_pane(pane)))?
        .with_icon_size(12.)
        .with_appearance(ButtonAppearance::Subtle)
        .with_theme(theme.clone(), None);
    ui.add(
        parent,
        ToolTip::around(button, Signal::new(name.to_owned()).read_only())?
            .with_theme(theme.clone()),
    )?;
    Ok(())
}
