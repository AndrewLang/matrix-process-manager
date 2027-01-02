//! The element tree views build: boxes, text, icons and inputs with flexbox styles.

use super::context::{Cx, Drag, Event};
use super::painter::Painter;
use super::style::{Background, FontWeight, Length};
use super::text_input::TextInput;
use gaf::{Color, RasterImage, Rect};
use std::{ops::Range, rc::Rc};
use taffy::prelude::*;
use taffy::{Overflow, Position};

pub type Handler = Rc<dyn Fn(&Event, &mut Cx)>;
pub type DragHandler = Rc<dyn Fn(&Drag, &mut Cx)>;
pub type Draw = Box<dyn FnOnce(&mut Painter, Rect)>;
pub type Rows = Box<dyn Fn(Range<usize>) -> Vec<El>>;

#[derive(Clone, Copy, Default)]
pub struct TextProps {
    pub color: Option<Color>,
    pub size: Option<f32>,
    pub weight: Option<FontWeight>,
    pub family: Option<&'static str>,
    pub line_height: Option<f32>,
    pub nowrap: Option<bool>,
    pub ellipsis: Option<bool>,
    pub right: Option<bool>,
}

#[derive(Clone, Default)]
pub struct Visual {
    pub background: Option<Background>,
    pub border_color: Option<Color>,
    /// Top, right, bottom, left.
    pub border: [f32; 4],
    pub radius: f32,
    pub shadow: bool,
    pub opacity: Option<f32>,
    pub text: TextProps,
    pub clip: bool,
    pub scroll_x: bool,
    pub scroll_y: bool,
    pub occlude: bool,
    pub resize_cursor: bool,
    pub deferred: bool,
}

#[derive(Default)]
pub struct Hover {
    pub background: Option<Background>,
    pub border_color: Option<Color>,
    pub text_color: Option<Color>,
}

impl Hover {
    pub fn bg(mut self, value: impl Into<Background>) -> Self {
        self.background = Some(value.into());
        self
    }

    pub fn border_color(mut self, value: Color) -> Self {
        self.border_color = Some(value);
        self
    }

    pub fn text_color(mut self, value: Color) -> Self {
        self.text_color = Some(value);
        self
    }
}

pub enum Content {
    None,
    Text(Rc<str>),
    Icon {
        name: Rc<str>,
        size: f32,
        color: Option<Color>,
        spin: bool,
    },
    Image(RasterImage),
    Canvas(Draw),
    Input(Rc<TextInput>),
    List {
        count: usize,
        row_height: f32,
        rows: Rows,
    },
}

#[derive(Default, Clone)]
pub struct Events {
    pub click: Option<Handler>,
    pub mouse_down: Option<Handler>,
    pub drag: Option<DragHandler>,
}

impl Events {
    pub fn is_empty(&self) -> bool {
        self.click.is_none() && self.mouse_down.is_none() && self.drag.is_none()
    }
}

pub struct El {
    pub(crate) style: Style,
    pub(crate) block: bool,
    pub(crate) visual: Visual,
    pub(crate) content: Content,
    pub(crate) children: Vec<El>,
    pub(crate) id: Option<Rc<str>>,
    pub(crate) events: Events,
    pub(crate) hover: Option<Box<Hover>>,
}

/// Anything that can be added to an element.
pub trait IntoEl {
    fn into_el(self) -> El;
}

impl IntoEl for El {
    fn into_el(self) -> El {
        self
    }
}

impl IntoEl for &str {
    fn into_el(self) -> El {
        text(self)
    }
}

impl IntoEl for String {
    fn into_el(self) -> El {
        text(self)
    }
}

impl IntoEl for &String {
    fn into_el(self) -> El {
        text(self.as_str())
    }
}

impl IntoEl for Rc<str> {
    fn into_el(self) -> El {
        El::new(Content::Text(self))
    }
}

pub fn div() -> El {
    El::new(Content::None)
}

pub fn text(value: impl AsRef<str>) -> El {
    El::new(Content::Text(Rc::from(value.as_ref())))
}

/// A Bootstrap icon drawn in `color`.
pub fn icon_view(name: impl AsRef<str>, size: f32, color: impl Into<Color>) -> El {
    let mut element = El::new(Content::Icon {
        name: Rc::from(name.as_ref()),
        size,
        color: Some(color.into()),
        spin: false,
    });
    element.style.size = Size {
        width: Dimension::length(size),
        height: Dimension::length(size),
    };
    element.style.flex_shrink = 0.;
    element
}

pub fn img(image: RasterImage) -> El {
    El::new(Content::Image(image))
}

pub fn canvas(draw: impl FnOnce(&mut Painter, Rect) + 'static) -> El {
    El::new(Content::Canvas(Box::new(draw)))
}

pub fn input(model: &Rc<TextInput>) -> El {
    El::new(Content::Input(model.clone()))
}

/// A virtualized list of equal-height rows that builds only the visible ones.
pub fn uniform_list(
    id: impl AsRef<str>,
    count: usize,
    row_height: f32,
    rows: impl Fn(Range<usize>) -> Vec<El> + 'static,
) -> El {
    let mut element = El::new(Content::List {
        count,
        row_height,
        rows: Box::new(rows),
    });
    element.id = Some(Rc::from(id.as_ref()));
    element.visual.scroll_y = true;
    element.visual.clip = true;
    element.style.overflow.y = Overflow::Scroll;
    element
}

macro_rules! edges {
    ($($name:ident => $field:ident . $($side:ident)+),* $(,)?) => {$(
        pub fn $name(mut self, value: f32) -> Self {
            $( self.style.$field.$side = LengthPercentage::length(value); )+
            self
        }
    )*};
}

macro_rules! margins {
    ($($name:ident => $($side:ident)+),* $(,)?) => {$(
        pub fn $name(mut self, value: f32) -> Self {
            $( self.style.margin.$side = LengthPercentageAuto::length(value); )+
            self
        }
    )*};
}

fn dimension(value: Length) -> Dimension {
    match value {
        Length::Px(value) => Dimension::length(value),
        Length::Relative(value) => Dimension::percent(value),
    }
}

fn limit(value: Length) -> LengthPercentageAuto {
    match value {
        Length::Px(value) => LengthPercentageAuto::length(value),
        Length::Relative(value) => LengthPercentageAuto::percent(value),
    }
}

impl El {
    fn new(content: Content) -> Self {
        El {
            style: Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                ..Style::default()
            },
            block: true,
            visual: Visual::default(),
            content,
            children: Vec::new(),
            id: None,
            events: Events::default(),
            hover: None,
        }
    }

    pub fn id(mut self, id: impl AsRef<str>) -> Self {
        self.id = Some(Rc::from(id.as_ref()));
        self
    }

    pub fn child(mut self, child: impl IntoEl) -> Self {
        self.children.push(child.into_el());
        self
    }

    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoEl,
    {
        self.children
            .extend(children.into_iter().map(IntoEl::into_el));
        self
    }

    pub fn when(self, condition: bool, apply: impl FnOnce(Self) -> Self) -> Self {
        if condition {
            apply(self)
        } else {
            self
        }
    }

    pub fn when_some<T>(self, value: Option<T>, apply: impl FnOnce(Self, T) -> Self) -> Self {
        match value {
            Some(value) => apply(self, value),
            None => self,
        }
    }

    pub fn flex(mut self) -> Self {
        self.block = false;
        self.style.flex_direction = FlexDirection::Row;
        self
    }

    pub fn flex_col(mut self) -> Self {
        self.block = false;
        self.style.flex_direction = FlexDirection::Column;
        self
    }

    pub fn flex_wrap(mut self) -> Self {
        self.style.flex_wrap = FlexWrap::Wrap;
        self
    }

    pub fn flex_1(mut self) -> Self {
        self.style.flex_grow = 1.;
        self.style.flex_shrink = 1.;
        self.style.flex_basis = Dimension::percent(0.);
        self
    }

    pub fn flex_none(mut self) -> Self {
        self.style.flex_grow = 0.;
        self.style.flex_shrink = 0.;
        self
    }

    pub fn flex_shrink_0(mut self) -> Self {
        self.style.flex_shrink = 0.;
        self
    }

    /// Shares space in proportion to `width`, which is also the preferred width.
    pub fn flex_weight(mut self, width: f32) -> Self {
        self.style.flex_grow = width;
        self.style.flex_shrink = 1.;
        self.style.flex_basis = Dimension::length(width);
        self
    }

    pub fn gap(mut self, value: f32) -> Self {
        self.style.gap = Size {
            width: LengthPercentage::length(value),
            height: LengthPercentage::length(value),
        };
        self
    }

    pub fn gap_x(mut self, value: f32) -> Self {
        self.style.gap.width = LengthPercentage::length(value);
        self
    }

    pub fn gap_y(mut self, value: f32) -> Self {
        self.style.gap.height = LengthPercentage::length(value);
        self
    }

    edges!(
        p => padding.left right top bottom,
        px => padding.left right,
        py => padding.top bottom,
        pt => padding.top,
        pb => padding.bottom,
        pl => padding.left,
        pr => padding.right,
    );

    margins!(
        mt => top,
        mb => bottom,
        ml => left,
        mr => right,
        my => top bottom,
    );

    pub fn mx_auto(mut self) -> Self {
        self.style.margin.left = LengthPercentageAuto::auto();
        self.style.margin.right = LengthPercentageAuto::auto();
        self
    }

    pub fn ml_auto(mut self) -> Self {
        self.style.margin.left = LengthPercentageAuto::auto();
        self
    }

    pub fn mr_auto(mut self) -> Self {
        self.style.margin.right = LengthPercentageAuto::auto();
        self
    }

    pub fn w(mut self, value: impl Into<Length>) -> Self {
        self.style.size.width = dimension(value.into());
        self
    }

    pub fn h(mut self, value: impl Into<Length>) -> Self {
        self.style.size.height = dimension(value.into());
        self
    }

    pub fn size(self, value: impl Into<Length>) -> Self {
        let value = value.into();
        let mut element = self.w(value).h(value);
        if let Content::Icon { size, .. } = &mut element.content {
            if let Length::Px(value) = value {
                *size = value;
            }
        }
        element
    }

    pub fn w_full(self) -> Self {
        self.w(Length::Relative(1.))
    }

    pub fn h_full(self) -> Self {
        self.h(Length::Relative(1.))
    }

    pub fn size_full(self) -> Self {
        self.w_full().h_full()
    }

    pub fn min_w(mut self, value: impl Into<Length>) -> Self {
        self.style.min_size.width = limit(value.into());
        self
    }

    pub fn min_h(mut self, value: impl Into<Length>) -> Self {
        self.style.min_size.height = limit(value.into());
        self
    }

    pub fn min_w_0(self) -> Self {
        self.min_w(0.)
    }

    pub fn min_h_0(self) -> Self {
        self.min_h(0.)
    }

    pub fn min_w_full(self) -> Self {
        self.min_w(Length::Relative(1.))
    }

    pub fn max_w(mut self, value: impl Into<Length>) -> Self {
        self.style.max_size.width = limit(value.into());
        self
    }

    pub fn max_h(mut self, value: impl Into<Length>) -> Self {
        self.style.max_size.height = limit(value.into());
        self
    }

    pub fn items_center(mut self) -> Self {
        self.style.align_items = AlignItems::CENTER;
        self
    }

    pub fn items_start(mut self) -> Self {
        self.style.align_items = AlignItems::FLEX_START;
        self
    }

    pub fn items_baseline(mut self) -> Self {
        self.style.align_items = AlignItems::BASELINE;
        self
    }

    pub fn justify_start(mut self) -> Self {
        self.style.justify_content = JustifyContent::FLEX_START;
        self
    }

    pub fn justify_center(mut self) -> Self {
        self.style.justify_content = JustifyContent::CENTER;
        self
    }

    pub fn justify_end(mut self) -> Self {
        self.style.justify_content = JustifyContent::FLEX_END;
        self
    }

    pub fn justify_between(mut self) -> Self {
        self.style.justify_content = JustifyContent::SPACE_BETWEEN;
        self
    }

    pub fn absolute(mut self) -> Self {
        self.style.position = Position::Absolute;
        self
    }

    pub fn relative(mut self) -> Self {
        self.style.position = Position::Relative;
        self
    }

    pub fn top(mut self, value: f32) -> Self {
        self.style.inset.top = LengthPercentageAuto::length(value);
        self
    }

    pub fn left(mut self, value: f32) -> Self {
        self.style.inset.left = LengthPercentageAuto::length(value);
        self
    }

    pub fn right(mut self, value: f32) -> Self {
        self.style.inset.right = LengthPercentageAuto::length(value);
        self
    }

    pub fn bottom(mut self, value: f32) -> Self {
        self.style.inset.bottom = LengthPercentageAuto::length(value);
        self
    }

    pub fn top_0(self) -> Self {
        self.top(0.)
    }

    pub fn right_0(self) -> Self {
        self.right(0.)
    }

    pub fn left_0(self) -> Self {
        self.left(0.)
    }

    pub fn bottom_0(self) -> Self {
        self.bottom(0.)
    }

    pub fn inset_0(self) -> Self {
        self.top_0().right_0().left_0().bottom_0()
    }

    pub fn rounded(mut self, value: f32) -> Self {
        self.visual.radius = value;
        self
    }

    pub fn rounded_full(self) -> Self {
        self.rounded(f32::MAX)
    }

    fn set_border(mut self, side: usize, value: f32) -> Self {
        self.visual.border[side] = value;
        let width = LengthPercentage::length(value);
        match side {
            0 => self.style.border.top = width,
            1 => self.style.border.right = width,
            2 => self.style.border.bottom = width,
            _ => self.style.border.left = width,
        }
        self
    }

    pub fn border_1(self) -> Self {
        self.set_border(0, 1.)
            .set_border(1, 1.)
            .set_border(2, 1.)
            .set_border(3, 1.)
    }

    pub fn border_t_1(self) -> Self {
        self.set_border(0, 1.)
    }

    pub fn border_r_1(self) -> Self {
        self.set_border(1, 1.)
    }

    pub fn border_b_1(self) -> Self {
        self.set_border(2, 1.)
    }

    pub fn border_b_2(self) -> Self {
        self.set_border(2, 2.)
    }

    pub fn border_color(mut self, value: Color) -> Self {
        self.visual.border_color = Some(value);
        self
    }

    pub fn bg(mut self, value: impl Into<Background>) -> Self {
        self.visual.background = Some(value.into());
        self
    }

    /// The soft drop shadow of popups and dialogs.
    pub fn shadow(mut self) -> Self {
        self.visual.shadow = true;
        self
    }

    pub fn opacity(mut self, value: f32) -> Self {
        self.visual.opacity = Some(value);
        self
    }

    pub fn text_color(mut self, value: Color) -> Self {
        self.visual.text.color = Some(value);
        self
    }

    pub fn text_size(mut self, value: f32) -> Self {
        self.visual.text.size = Some(value);
        self
    }

    pub fn font_weight(mut self, value: FontWeight) -> Self {
        self.visual.text.weight = Some(value);
        self
    }

    pub fn font_family(mut self, value: &'static str) -> Self {
        self.visual.text.family = Some(value);
        self
    }

    pub fn line_height(mut self, value: f32) -> Self {
        self.visual.text.line_height = Some(value);
        self
    }

    pub fn whitespace_nowrap(mut self) -> Self {
        self.visual.text.nowrap = Some(true);
        self
    }

    pub fn text_ellipsis(mut self) -> Self {
        self.visual.text.ellipsis = Some(true);
        self
    }

    pub fn text_right(mut self) -> Self {
        self.visual.text.right = Some(true);
        self
    }

    pub fn overflow_hidden(mut self) -> Self {
        self.visual.clip = true;
        self.style.overflow = taffy::Point {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        };
        self
    }

    pub fn overflow_y_scroll(mut self) -> Self {
        self.visual.clip = true;
        self.visual.scroll_y = true;
        self.style.overflow.y = Overflow::Scroll;
        self
    }

    pub fn overflow_x_scroll(mut self) -> Self {
        self.visual.clip = true;
        self.visual.scroll_x = true;
        self.style.overflow.x = Overflow::Scroll;
        self
    }

    /// Kept so views read like the original; the host has no hand cursor.
    pub fn cursor_pointer(self) -> Self {
        self
    }

    pub fn cursor_default(self) -> Self {
        self
    }

    pub fn cursor_col_resize(mut self) -> Self {
        self.visual.resize_cursor = true;
        self
    }

    /// Blocks the pointer from elements underneath and stops clicks bubbling.
    pub fn occlude(mut self) -> Self {
        self.visual.occlude = true;
        self
    }

    /// Paints and hit-tests after everything else, for menus and popups.
    pub fn deferred(mut self) -> Self {
        self.visual.deferred = true;
        self
    }

    /// Spins an icon once a second.
    pub fn spinning(mut self) -> Self {
        if let Content::Icon { spin, .. } = &mut self.content {
            *spin = true;
        }
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&Event, &mut Cx) + 'static) -> Self {
        self.events.click = Some(Rc::new(handler));
        self
    }

    pub fn on_mouse_down(mut self, handler: impl Fn(&Event, &mut Cx) + 'static) -> Self {
        self.events.mouse_down = Some(Rc::new(handler));
        self
    }

    /// Follows the pointer from a press until its release.
    pub fn on_drag(mut self, handler: impl Fn(&Drag, &mut Cx) + 'static) -> Self {
        self.events.drag = Some(Rc::new(handler));
        self
    }

    pub fn hover(mut self, style: impl FnOnce(Hover) -> Hover) -> Self {
        self.hover = Some(Box::new(style(Hover::default())));
        self
    }
}
