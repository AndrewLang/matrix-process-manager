//! The System theme's System Info page: hardware cards, then device and
//! operating system facts in a scrolling column.

use super::{
    layout::{Panel, Track},
    scan::Stat,
    widgets::{fit, Label},
};
use crate::ui::view_models::SystemViewModel;
use gaf::{
    BindError, Control, ControlTreeBuilder, DescriptionList, FluentPalette, GafError, PanelChild,
    PanelLayout, Point, Rect, RenderContext, ScrollView, Signal, Size, Spinner, StableId,
    TextMeasure, TextStyle, ThemeService, View, ViewBuilder, ViewScope,
};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

const CARDS: [(&str, &str); 4] = [
    ("cpu", "Processor"),
    ("memory", "Installed RAM"),
    ("gpu-card", "Graphics card"),
    ("device-hdd", "Storage"),
];
const DEVICE_ROWS: [&str; 9] = [
    "Device name",
    "Processor",
    "Installed RAM",
    "Graphics card",
    "Storage",
    "Device ID",
    "Product ID",
    "System type",
    "Input support",
];
const OS_ROWS: [&str; 5] = [
    "Edition",
    "Version",
    "Installed on",
    "OS build",
    "System firmware",
];
const GAP: f32 = 10.;
const CARD_HEIGHT: f32 = 108.;
const PADDING: f32 = 16.;
const TERM_ROW: f32 = 36.;
/// The narrowest content that fits the four hardware cards side by side.
const WIDE: f32 = 880.;
/// The room the overlay scroll bar draws over.
const SCROLL_BAR: f32 = 12.;

const DEVICE_HEIGHT: f32 = 2. * PADDING + 26. + 18. + 32. + DEVICE_ROWS.len() as f32 * TERM_ROW;
const OS_HEIGHT: f32 = 2. * PADDING + 24. + OS_ROWS.len() as f32 * TERM_ROW;

pub struct SystemPage;

impl View<SystemViewModel> for SystemPage {
    fn build(&self, view: &mut ViewBuilder<'_, SystemViewModel>) -> Result<(), BindError> {
        let vm = view.view_model()?;
        let theme = view.theme();
        let scope = view.scope().clone();
        let ui = view.tree_builder();
        let page = ui.container(
            &scope,
            Panel::column("System Info", vec![Track::Fill(1.)]).padding_each([24., 0., 24., 16.]),
        )?;

        let monitor = vm.monitor.clone();
        let waiting = ui.container(
            &page,
            Panel::column("Loading", vec![Track::Px(24.)])
                .visible_when(move || monitor.snapshot().is_none()),
        )?;
        let row = ui.container(
            &waiting,
            Panel::row("Loading", vec![Track::Px(20.), Track::Fill(1.)]).gap(8.),
        )?;
        ui.add(
            &row,
            Spinner::new_indeterminate("Loading", Signal::new(true).read_only())?
                .with_size(20.)
                .with_theme(theme.clone()),
        )?;
        ui.add(&row, Label::fixed(&theme, "Loading...").secondary())?;

        let monitor = vm.monitor.clone();
        let loaded = ui.container(
            &page,
            Panel::column("Details", vec![Track::Fill(1.)])
                .visible_when(move || monitor.snapshot().is_some()),
        )?;
        let colors = theme.clone();
        let scroll = ui.container(
            &loaded,
            ScrollView::filling("System details").with_overlay_scroll_bar(move || {
                let palette = FluentPalette::of(&colors);
                (palette.control_solid, palette.control_strong_stroke)
            }),
        )?;
        let width = Rc::new(Cell::new(0.));
        let document = ui.container(&scroll, Document(width.clone()))?;

        for (index, (icon, label)) in CARDS.into_iter().enumerate() {
            let value = vm.clone();
            let detail = vm.clone();
            ui.add(
                &document,
                Stat::new(
                    &theme,
                    label,
                    move || {
                        value
                            .details()
                            .map(|details| details.cards[index].value.clone())
                            .unwrap_or_default()
                    },
                    move || {
                        detail
                            .details()
                            .map(|details| details.cards[index].detail.clone())
                            .unwrap_or_default()
                    },
                )
                .icon(icon)
                .value_size(14.),
            )?;
        }
        device_card(ui, &document, &theme, &vm, &width)?;
        os_card(ui, &document, &theme, &vm, &width)?;
        Ok(())
    }
}

/// A value ellipsized to share a row with its `term` in a card `width` wide.
fn fitted(term: &str, width: &Rc<Cell<f32>>, value: String) -> String {
    let room = width.get() - 2. * PADDING - TextMeasure::width(term, 14., TextStyle::BODY) - 24.;
    fit(
        &value.replace('\n', ", "),
        14.,
        TextStyle::BODY,
        room.max(0.),
    )
    .into_owned()
}

fn device_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SystemViewModel>,
    width: &Rc<Cell<f32>>,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::column(
            "Device info",
            vec![
                Track::Px(26.),
                Track::Px(18.),
                Track::Px(32.),
                Track::Fill(1.),
            ],
        )
        .padding(PADDING)
        .card(theme),
    )?;
    let name = vm.clone();
    ui.add(
        &card,
        Label::new(theme, move || {
            name.details()
                .map(|details| details.device_name)
                .unwrap_or_default()
        })
        .size(18.)
        .strong(),
    )?;
    let model = vm.clone();
    ui.add(
        &card,
        Label::new(theme, move || {
            model
                .details()
                .map(|details| details.model)
                .unwrap_or_default()
        })
        .size(12.)
        .secondary(),
    )?;
    ui.add(&card, Label::fixed(theme, "Device info").strong())?;
    let mut list = DescriptionList::new(theme, "Device info");
    for (index, term) in DEVICE_ROWS.into_iter().enumerate() {
        let vm = vm.clone();
        let width = width.clone();
        list = list.live_row(term, move || {
            let value = vm
                .details()
                .map(|mut details| details.device_rows.swap_remove(index).1)
                .unwrap_or_default();
            fitted(term, &width, value)
        });
    }
    ui.add(&card, list)?;
    Ok(())
}

fn os_card(
    ui: &mut ControlTreeBuilder,
    parent: &ViewScope,
    theme: &ThemeService,
    vm: &Rc<SystemViewModel>,
    width: &Rc<Cell<f32>>,
) -> Result<(), BindError> {
    let card = ui.container(
        parent,
        Panel::column(
            "Operating system info",
            vec![Track::Px(24.), Track::Fill(1.)],
        )
        .padding(PADDING)
        .card(theme),
    )?;
    ui.add(&card, Label::fixed(theme, "Operating system info").strong())?;
    let mut list = DescriptionList::new(theme, "Operating system info");
    for (index, term) in OS_ROWS.into_iter().enumerate() {
        let vm = vm.clone();
        let width = width.clone();
        list = list.live_row(term, move || {
            let value = vm
                .details()
                .map(|mut details| details.os_rows.swap_remove(index).1)
                .unwrap_or_default();
            fitted(term, &width, value)
        });
    }
    ui.add(&card, list)?;
    Ok(())
}

/// The scrolled content: the hardware cards in two or four columns, then the
/// device and operating system cards. It records its width for their values.
struct Document(Rc<Cell<f32>>);

impl Control for Document {
    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(DocumentLayout(self.0.clone())))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }
}

struct DocumentLayout(Rc<Cell<f32>>);

impl DocumentLayout {
    fn columns(width: f32) -> usize {
        if width >= WIDE {
            4
        } else {
            2
        }
    }

    fn cards_height(columns: usize) -> f32 {
        CARDS.len().div_ceil(columns) as f32 * (CARD_HEIGHT + GAP)
    }
}

impl PanelLayout for DocumentLayout {
    fn content_available(&self, available: Size) -> Size {
        available
    }

    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        let columns = Self::columns(available.width() - SCROLL_BAR);
        Size::new(
            available.width(),
            Self::cards_height(columns) + DEVICE_HEIGHT + GAP + OS_HEIGHT,
        )
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let x = bounds.origin().x();
        let y = bounds.origin().y();
        let width = (bounds.size().width() - SCROLL_BAR).max(0.);
        self.0.set(width);
        let columns = Self::columns(width);
        let card = ((width - GAP * (columns - 1) as f32) / columns as f32).max(0.);
        let below = y + Self::cards_height(columns);
        let mut result = BTreeMap::new();
        for (index, child) in children.iter().enumerate() {
            let (left, top, width, height) = match index {
                index if index < CARDS.len() => (
                    x + (index % columns) as f32 * (card + GAP),
                    y + (index / columns) as f32 * (CARD_HEIGHT + GAP),
                    card,
                    CARD_HEIGHT,
                ),
                index if index == CARDS.len() => (x, below, width, DEVICE_HEIGHT),
                _ => (x, below + DEVICE_HEIGHT + GAP, width, OS_HEIGHT),
            };
            result.insert(
                child.id(),
                Rect::new(Point::new(left, top)?, Size::new(width, height)?)?,
            );
        }
        Ok(result)
    }
}
