//! Tooltips for every clickable part of a control, such as the buttons a table
//! draws itself or the tabs of a selector bar. GAF's `ToolTip` describes a
//! whole control only, so this wrapper draws them the same way itself.

use super::widgets::draw;
use gaf::{
    Color, Control, CornerRadii, EventPhase, FluentPalette, GafError, GridDefinition,
    GridPlacement, InputEvent, LayoutStyle, PanelLayout, Point, RangeValue, Rect,
    RelativeConstraint, RenderContext, SemanticAction, SemanticItem, SemanticRole, ShapeTokens,
    Size, StableId, TextMeasure, TextStyle, Theme, ThemeService, ToggleState,
};
use std::{
    cell::{Cell, RefCell},
    time::Duration,
};

// WinUI's tooltip timing and metrics, as GAF's `ToolTip` uses.
const DELAY: Duration = Duration::from_millis(800);
const DURATION: Duration = Duration::from_millis(5000);
const TEXT: f32 = 12.;
const LINE: f32 = 16.;
const PAD: f32 = 10.;
const MAX_WIDTH: f32 = 320.;
const POINTER_GAP: f32 = 20.;

/// Finds the tooltip under the pointer, given the control's bounds: the area it
/// describes and its text.
type Find<C> = Box<dyn Fn(&C, Point, Rect) -> Option<(Rect, String)>>;

struct Shown {
    area: Rect,
    text: String,
    /// Where the pointer was when it reached the area.
    anchor: Point,
    /// Set by a click, which hides the tooltip until the pointer moves on.
    dismissed: bool,
}

pub struct Hint<C> {
    inner: C,
    theme: ThemeService,
    find: Find<C>,
    bounds: Rect,
    pointer: Option<Point>,
    shown: RefCell<Option<Shown>>,
    since: Cell<Option<Duration>>,
}

impl<C: Control> Hint<C> {
    pub fn new(
        theme: &ThemeService,
        inner: C,
        find: impl Fn(&C, Point, Rect) -> Option<(Rect, String)> + 'static,
    ) -> Self {
        Self {
            inner,
            theme: theme.clone(),
            find: Box::new(find),
            bounds: Rect::default(),
            pointer: None,
            shown: RefCell::default(),
            since: Cell::new(None),
        }
    }

    fn paint_tooltip(
        &self,
        context: &mut RenderContext,
        text: &str,
        anchor: Point,
    ) -> Result<(), GafError> {
        let lines = TextMeasure::wrap(text, TEXT, TextStyle::BODY, MAX_WIDTH - 2. * PAD);
        let widest = lines
            .iter()
            .map(|line| TextMeasure::width(line, TEXT, TextStyle::BODY))
            .fold(0., f32::max);
        let width = (widest + 2. * PAD).ceil();
        let height = lines.len() as f32 * LINE + LINE;
        let viewport = context.viewport_size();
        let x = (anchor.x() - width / 2.).clamp(0., (viewport.width() - width).max(0.));
        let above = anchor.y() - POINTER_GAP - height;
        let y = if above >= 0. {
            above
        } else {
            anchor.y() + POINTER_GAP
        };
        let bounds = Rect::new(Point::new(x, y)?, Size::new(width, height)?)?;

        let palette = FluentPalette::of(&self.theme);
        let shadow = match self.theme.theme() {
            Theme::HighContrast => None,
            Theme::Light => Some((31, 36)),
            _ => Some((61, 71)),
        };
        if let Some((ambient, key)) = shadow {
            context.draw_shadow(
                bounds,
                CornerRadii::all(8.),
                2.,
                Color::rgba(0, 0, 0, ambient),
            );
            let lowered = Rect::new(Point::new(x, y + 8.)?, bounds.size())?;
            context.draw_shadow(
                lowered,
                CornerRadii::all(8.),
                16.,
                Color::rgba(0, 0, 0, key),
            );
        }
        context.draw_surface(
            bounds,
            CornerRadii::all(4.),
            palette.flyout,
            palette.flyout_stroke,
            1.,
        );
        for (index, line) in lines.iter().enumerate() {
            draw(
                context,
                x + PAD,
                y + LINE + index as f32 * LINE,
                line,
                TEXT,
                TextStyle::BODY,
                palette.text,
            )?;
        }
        Ok(())
    }
}

/// One tooltip for the whole control.
pub fn hint<C: Control>(theme: &ThemeService, inner: C, text: impl Into<String>) -> Hint<C> {
    let text = text.into();
    Hint::new(theme, inner, move |_, _, bounds| {
        Some((bounds, text.clone()))
    })
}

/// One live tooltip for the whole control.
pub fn hint_live<C: Control>(
    theme: &ThemeService,
    inner: C,
    text: impl Fn() -> String + 'static,
) -> Hint<C> {
    Hint::new(theme, inner, move |_, _, bounds| Some((bounds, text())))
}

/// A tooltip for each item the control reports, such as a tab or header button.
pub fn hint_items<C: Control>(
    theme: &ThemeService,
    inner: C,
    describe: impl Fn(&SemanticItem) -> Option<String> + 'static,
) -> Hint<C> {
    Hint::new(theme, inner, move |control: &C, point, _| {
        // The smallest, as a tab's close button lies within the tab.
        let area =
            |item: &SemanticItem| item.bounds().size().width() * item.bounds().size().height();
        let item = control
            .semantic_items()
            .into_iter()
            .filter(|item| item.bounds().contains(point))
            .min_by(|a, b| area(a).total_cmp(&area(b)))?;
        Some((item.bounds(), describe(&item)?))
    })
}

/// The tooltips of a `TableView`: its sort headers and selectable rows.
pub fn table_hint(item: &SemanticItem) -> Option<String> {
    if !item.is_button() {
        return Some("Show details".into());
    }
    let column = item.name().strip_prefix("Sort by ")?.split(',').next()?;
    Some(format!("Sort by {column}"))
}

impl<C: Control> Control for Hint<C> {
    fn is_visible(&self) -> bool {
        self.inner.is_visible()
    }

    fn layout_style(&self) -> LayoutStyle {
        self.inner.layout_style()
    }

    fn grid_definition(&self) -> Result<Option<GridDefinition>, GafError> {
        self.inner.grid_definition()
    }

    fn grid_placement(&self) -> Result<Option<GridPlacement>, GafError> {
        self.inner.grid_placement()
    }

    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        self.inner.panel_layout()
    }

    fn is_relative_panel(&self) -> bool {
        self.inner.is_relative_panel()
    }

    fn relative_constraints(&self) -> Result<Vec<RelativeConstraint>, GafError> {
        self.inner.relative_constraints()
    }

    fn child_clip(&self, index: usize) -> Option<Rect> {
        self.inner.child_clip(index)
    }

    fn scroll_content_size(&self) -> Result<Option<Size>, GafError> {
        self.inner.scroll_content_size()
    }

    fn arrange_scroll_content(&mut self, content: Size) -> f32 {
        self.inner.arrange_scroll_content(content)
    }

    fn fit_scroll_content(&self) -> bool {
        self.inner.fit_scroll_content()
    }

    fn scroll_into_view(&mut self, target: Rect) -> Result<bool, GafError> {
        self.inner.scroll_into_view(target)
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        self.inner.measure(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.inner.arrange(bounds);
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        self.inner.paint(context)
    }

    fn subtree_shape(&self) -> Option<ShapeTokens> {
        self.inner.subtree_shape()
    }

    fn paint_overlay(&self, context: &mut RenderContext) -> Result<(), GafError> {
        self.inner.paint_overlay(context)?;
        // The control's own popup, such as a combo box list, takes precedence.
        if self.inner.overlay_bounds().is_some() {
            return Ok(());
        }
        let found = self
            .pointer
            .and_then(|point| Some((point, (self.find)(&self.inner, point, self.bounds)?)));
        let mut shown = self.shown.borrow_mut();
        let Some((anchor, (area, text))) = found else {
            *shown = None;
            return Ok(());
        };
        if !shown
            .as_ref()
            .is_some_and(|shown| shown.area == area && shown.text == text)
        {
            *shown = Some(Shown {
                area,
                text,
                anchor,
                dismissed: false,
            });
            self.since.set(None);
        }
        let Some(shown) = shown.as_ref().filter(|shown| !shown.dismissed) else {
            return Ok(());
        };
        let now = context.frame_time();
        let since = self.since.get().unwrap_or(now);
        self.since.set(Some(since));
        let elapsed = now.saturating_sub(since);
        if elapsed >= DELAY + DURATION {
            return Ok(());
        }
        context.request_animation_frame();
        if elapsed >= DELAY {
            self.paint_tooltip(context, &shown.text, shown.anchor)?;
        }
        Ok(())
    }

    fn overlay_bounds(&self) -> Option<Rect> {
        self.inner.overlay_bounds()
    }

    fn popup_surfaces(&self) -> Vec<Rect> {
        self.inner.popup_surfaces()
    }

    fn overlay_escapes_clip(&self) -> bool {
        true
    }

    fn is_modal_overlay(&self) -> bool {
        self.inner.is_modal_overlay()
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if matches!(
            event,
            InputEvent::PointerPressed(_) | InputEvent::ActivateAt(_)
        ) {
            if let Some(shown) = self.shown.get_mut() {
                shown.dismissed = true;
            }
        }
        self.inner.on_event(event, phase)
    }

    fn focusable(&self) -> bool {
        self.inner.focusable()
    }

    fn presentation_focus_key(&self) -> Option<StableId> {
        self.inner.presentation_focus_key()
    }

    fn allows_focus_on_interaction(&self) -> bool {
        self.inner.allows_focus_on_interaction()
    }

    fn accepts_unfocused_input(&self) -> bool {
        self.inner.accepts_unfocused_input()
    }

    fn take_focus_request(&mut self) -> bool {
        self.inner.take_focus_request()
    }

    fn focus_changed(&mut self, focused: bool) {
        self.inner.focus_changed(focused);
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        let changed = self.inner.hover_changed(position);
        let moved = std::mem::replace(&mut self.pointer, position) != position;
        if position.is_none() {
            self.shown.replace(None);
        }
        changed || moved
    }

    fn pointer_within_changed(&mut self, position: Option<Point>) -> bool {
        self.inner.pointer_within_changed(position)
    }

    fn intercepts_pointer(&self, position: Point) -> bool {
        self.inner.intercepts_pointer(position)
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        self.inner.semantics()
    }

    fn semantic_value(&self) -> Option<&str> {
        self.inner.semantic_value()
    }

    fn semantic_value_snapshot(&self) -> Option<String> {
        self.inner.semantic_value_snapshot()
    }

    fn semantic_toggle(&self) -> Option<ToggleState> {
        self.inner.semantic_toggle()
    }

    fn semantic_range(&self) -> Option<RangeValue> {
        self.inner.semantic_range()
    }

    fn semantic_expanded(&self) -> Option<bool> {
        self.inner.semantic_expanded()
    }

    fn set_semantic_expanded(&mut self, expanded: bool) -> Result<bool, GafError> {
        self.inner.set_semantic_expanded(expanded)
    }

    fn semantic_items(&self) -> Vec<SemanticItem> {
        self.inner.semantic_items()
    }

    fn activate_semantic_item(&mut self, key: StableId) -> Result<bool, GafError> {
        self.inner.activate_semantic_item(key)
    }

    fn set_semantic_item_expanded(
        &mut self,
        key: StableId,
        expanded: bool,
    ) -> Result<bool, GafError> {
        self.inner.set_semantic_item_expanded(key, expanded)
    }

    fn semantic_actions(&self) -> &[SemanticAction] {
        self.inner.semantic_actions()
    }

    fn set_semantic_value(&mut self, value: &str) -> Result<bool, GafError> {
        self.inner.set_semantic_value(value)
    }
}
