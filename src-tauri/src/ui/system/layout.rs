//! A row or column of children with fixed and stretching tracks, optionally on
//! a card or page surface.

use gaf::{
    Control, CornerRadii, FluentPalette, GafError, PanelChild, PanelLayout, Point, Rect,
    RenderContext, SemanticRole, Size, StableId, ThemeService,
};
use std::{collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Px(f32),
    /// A share of the space left after the fixed tracks.
    Fill(f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Row,
    Column,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    None,
    /// `CardBackgroundFillColorDefault` with its stroke.
    Card,
    /// The page layer beside the navigation pane.
    Layer,
    /// The window background behind navigation and status bar.
    Base,
}

type Tracks = Rc<dyn Fn(f32) -> Vec<Track>>;

#[derive(Clone)]
struct Layout {
    axis: Axis,
    tracks: Tracks,
    gap: f32,
    padding: [f32; 4],
}

/// Lays out its visible children along tracks in order. Children past the last
/// track cover the whole panel, such as a toast overlay.
pub struct Panel {
    name: &'static str,
    layout: Layout,
    surface: Surface,
    theme: Option<ThemeService>,
    visible: Option<Box<dyn Fn() -> bool>>,
    interactive: bool,
    bounds: Rect,
}

impl Panel {
    fn new(name: &'static str, axis: Axis, tracks: Tracks) -> Self {
        Self {
            name,
            layout: Layout {
                axis,
                tracks,
                gap: 0.,
                padding: [0.; 4],
            },
            surface: Surface::None,
            theme: None,
            visible: None,
            interactive: false,
            bounds: Rect::default(),
        }
    }

    pub fn column(name: &'static str, tracks: Vec<Track>) -> Self {
        Self::new(name, Axis::Column, Rc::new(move |_| tracks.clone()))
    }

    pub fn row(name: &'static str, tracks: Vec<Track>) -> Self {
        Self::new(name, Axis::Row, Rc::new(move |_| tracks.clone()))
    }

    /// A row whose tracks depend on its width, such as a pane hidden when
    /// narrow. Give one track per visible child.
    pub fn adaptive_row(name: &'static str, tracks: impl Fn(f32) -> Vec<Track> + 'static) -> Self {
        Self::new(name, Axis::Row, Rc::new(tracks))
    }

    /// A column whose tracks depend on its height.
    pub fn adaptive_column(
        name: &'static str,
        tracks: impl Fn(f32) -> Vec<Track> + 'static,
    ) -> Self {
        Self::new(name, Axis::Column, Rc::new(tracks))
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.layout.gap = gap;
        self
    }

    pub fn padding(mut self, value: f32) -> Self {
        self.layout.padding = [value; 4];
        self
    }

    /// Left, top, right and bottom.
    pub fn padding_each(mut self, value: [f32; 4]) -> Self {
        self.layout.padding = value;
        self
    }

    pub fn surface(mut self, surface: Surface, theme: &ThemeService) -> Self {
        self.surface = surface;
        self.theme = Some(theme.clone());
        self
    }

    pub fn card(self, theme: &ThemeService) -> Self {
        self.surface(Surface::Card, theme)
    }

    /// Takes clicks inside a custom title bar, which otherwise drags the window.
    pub fn interactive(mut self) -> Self {
        self.interactive = true;
        self
    }

    /// Hides the panel and its children, which also leave the layout.
    pub fn visible_when(mut self, visible: impl Fn() -> bool + 'static) -> Self {
        self.visible = Some(Box::new(visible));
        self
    }
}

impl Control for Panel {
    fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(|visible| visible())
    }

    fn panel_layout(&self) -> Option<Box<dyn PanelLayout>> {
        Some(Box::new(self.layout.clone()))
    }

    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        if self.interactive {
            context.mark_interactive_area(self.bounds);
        }
        let Some(theme) = &self.theme else {
            return Ok(());
        };
        let palette = FluentPalette::of(theme);
        match self.surface {
            Surface::None => {}
            Surface::Base => context.fill_rect(self.bounds, palette.base),
            Surface::Card => context.draw_surface(
                self.bounds,
                CornerRadii::all(8.),
                palette.card,
                palette.card_stroke,
                1.,
            ),
            Surface::Layer => context.draw_surface(
                self.bounds,
                CornerRadii::new(8., 0., 8., 0.),
                palette.layer,
                palette.card_stroke,
                1.,
            ),
        }
        Ok(())
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, self.name))
    }
}

impl PanelLayout for Layout {
    fn content_available(&self, available: Size) -> Size {
        available
    }

    fn measure(&self, _: &[PanelChild], available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(
        &self,
        children: &[PanelChild],
        bounds: Rect,
    ) -> Result<BTreeMap<StableId, Rect>, GafError> {
        let [left, top, right, bottom] = self.padding;
        let origin = bounds.origin();
        let size = bounds.size();
        // GAF rejects children outside the panel, so padding and tracks that do
        // not fit shrink to nothing at its edges.
        let left = left.clamp(0., size.width());
        let top = top.clamp(0., size.height());
        let inner = (
            origin.x() + left,
            origin.y() + top,
            (size.width() - left - right.max(0.)).max(0.),
            (size.height() - top - bottom.max(0.)).max(0.),
        );
        let length = match self.axis {
            Axis::Row => inner.2,
            Axis::Column => inner.3,
        };
        let tracks = (self.tracks)(length);
        let used = tracks.len().min(children.len());
        let shown = tracks[..used]
            .iter()
            .filter(|track| !matches!(track, Track::Px(size) if *size <= 0.))
            .count();
        let fixed: f32 = tracks[..used]
            .iter()
            .map(|track| match track {
                Track::Px(size) => *size,
                Track::Fill(_) => 0.,
            })
            .sum::<f32>()
            + self.gap * shown.saturating_sub(1) as f32;
        let weights: f32 = tracks[..used]
            .iter()
            .map(|track| match track {
                Track::Fill(weight) => *weight,
                Track::Px(_) => 0.,
            })
            .sum();
        let free = (length - fixed).max(0.);
        let mut offset = 0.0_f32;
        let rect = |x: f32, y: f32, width: f32, height: f32| {
            Rect::new(Point::new(x, y)?, Size::new(width.max(0.), height.max(0.))?)
        };
        let mut result = BTreeMap::new();
        for (index, child) in children.iter().enumerate() {
            let Some(track) = tracks.get(index) else {
                result.insert(child.id(), bounds);
                continue;
            };
            let position = offset.min(length);
            let extent = match *track {
                Track::Px(size) => size,
                Track::Fill(weight) => free * weight / weights,
            }
            .clamp(0., length - position);
            let area = match self.axis {
                Axis::Row => rect(inner.0 + position, inner.1, extent, inner.3)?,
                Axis::Column => rect(inner.0, inner.1 + position, inner.2, extent)?,
            };
            result.insert(child.id(), area);
            if extent > 0. {
                offset += extent + self.gap;
            }
        }
        Ok(result)
    }
}
