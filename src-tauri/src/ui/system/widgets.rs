//! Small controls and helpers the System pages share.

use gaf::{
    Color, Command, Control, FluentPalette, GafError, Icon, IconGlyph, Point, Rect, RenderContext,
    SemanticRole, Size, TextMeasure, TextStyle, ThemeService,
};
use std::{borrow::Cow, cell::RefCell, rc::Rc};

/// The size of table text, as in Task Manager.
pub const TABLE_TEXT: f32 = 12.;

#[derive(Clone, Copy, PartialEq)]
pub enum Ink {
    Primary,
    Secondary,
    Tertiary,
    Accent,
    Success,
    Error,
}

impl Ink {
    pub fn color(self, palette: &FluentPalette) -> Color {
        match self {
            Ink::Primary => palette.text,
            Ink::Secondary => palette.text_secondary,
            Ink::Tertiary => palette.text_tertiary,
            Ink::Accent => palette.accent_text,
            Ink::Success => palette.success,
            Ink::Error => palette.error,
        }
    }
}

/// One line of live text, ellipsized to its bounds.
pub struct Label {
    theme: ThemeService,
    text: Box<dyn Fn() -> String>,
    size: f32,
    style: TextStyle,
    ink: Ink,
    error: Option<Box<dyn Fn() -> bool>>,
    right: bool,
    current: RefCell<String>,
    bounds: Rect,
}

impl Label {
    pub fn new(theme: &ThemeService, text: impl Fn() -> String + 'static) -> Self {
        Self {
            theme: theme.clone(),
            text: Box::new(text),
            size: 14.,
            style: TextStyle::BODY,
            ink: Ink::Primary,
            error: None,
            right: false,
            current: RefCell::default(),
            bounds: Rect::default(),
        }
    }

    pub fn fixed(theme: &ThemeService, text: impl Into<String>) -> Self {
        let text = text.into();
        Self::new(theme, move || text.clone())
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn strong(mut self) -> Self {
        self.style = TextStyle::STRONG;
        self
    }

    pub fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }

    /// Draws the text in the error color while `error` returns true.
    pub fn error_when(mut self, error: impl Fn() -> bool + 'static) -> Self {
        self.error = Some(Box::new(error));
        self
    }

    pub fn secondary(self) -> Self {
        self.ink(Ink::Secondary)
    }

    pub fn align_right(mut self) -> Self {
        self.right = true;
        self
    }
}

impl Control for Label {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        let width = TextMeasure::width(&(self.text)(), self.size, self.style).ceil();
        Size::new(
            width.min(available.width()),
            (self.size * 1.4).ceil().min(available.height()),
        )
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let text = (self.text)();
        let width = self.bounds.size().width();
        if width <= 0. || text.is_empty() {
            return Ok(());
        }
        let palette = FluentPalette::of(&self.theme);
        let shown = fit(&text, self.size, self.style, width);
        let x = if self.right {
            self.bounds.origin().x() + width - TextMeasure::width(&shown, self.size, self.style)
        } else {
            self.bounds.origin().x()
        };
        let middle = self.bounds.origin().y() + self.bounds.size().height() / 2.;
        draw(
            context,
            x,
            middle,
            &shown,
            self.size,
            self.style,
            if self.error.as_ref().is_some_and(|error| error()) {
                Ink::Error.color(&palette)
            } else {
                self.ink.color(&palette)
            },
        )?;
        drop(shown);
        *self.current.borrow_mut() = text;
        Ok(())
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::Group, "Text"))
    }

    fn semantic_value_snapshot(&self) -> Option<String> {
        Some(self.current.borrow().clone())
    }
}

/// Draws text whose line is centered on `middle`.
pub fn draw(
    context: &mut RenderContext,
    x: f32,
    middle: f32,
    text: &str,
    size: f32,
    style: TextStyle,
    color: Color,
) -> Result<(), GafError> {
    context.push_text_style(style).draw_text(
        Point::new(x, middle - size * 0.67)?,
        text,
        size,
        color,
    )
}

/// The Bootstrap icon `name`, as the Prism theme uses.
pub fn bi(name: &str) -> IconGlyph {
    Icon::base("bi")
        .find(name)
        .unwrap_or_else(|| panic!("unknown Bootstrap icon {name}"))
}

/// Draws the Bootstrap icon `name` centered on (`x`, `y`).
pub fn glyph(
    context: &mut RenderContext,
    x: f32,
    y: f32,
    name: &str,
    size: f32,
    color: Color,
) -> Result<(), GafError> {
    let icon = bi(name);
    let mut text = [0; 4];
    context.push_text_style(icon.style()).draw_text(
        // Centered in a 1.25 line, like GAF's `Icon`.
        Point::new(x - size / 2., y - size * 0.625)?,
        icon.code().encode_utf8(&mut text),
        size,
        color,
    )
}

/// Shortens `text` with an ellipsis until it fits `width`.
pub fn fit(text: &str, size: f32, style: TextStyle, width: f32) -> Cow<'_, str> {
    if TextMeasure::width(text, size, style) <= width {
        return Cow::Borrowed(text);
    }
    let mut end = text.len();
    let mut shown = String::from("\u{2026}");
    while end > 0 {
        end -= 1;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        shown = format!("{}\u{2026}", &text[..end]);
        if TextMeasure::width(&shown, size, style) <= width {
            break;
        }
    }
    Cow::Owned(shown)
}

/// Keeps subscriptions, such as ones bridging a control's signal to a
/// ViewModel, alive as long as the view. Give it a zero-size track.
pub struct Keep(#[allow(dead_code)] pub Vec<Box<dyn std::any::Any>>);

impl Control for Keep {
    fn measure(&self, _: Size) -> Result<Size, GafError> {
        Ok(Size::default())
    }

    fn arrange(&mut self, _: Rect) {}

    fn paint(&self, _: &mut RenderContext) -> Result<(), GafError> {
        Ok(())
    }
}

/// A command running a closure, for GAF buttons.
#[derive(Clone)]
pub struct Action {
    run: Rc<dyn Fn()>,
    can: Option<Rc<dyn Fn() -> bool>>,
}

impl Action {
    pub fn new(run: impl Fn() + 'static) -> Self {
        Self {
            run: Rc::new(run),
            can: None,
        }
    }

    pub fn enabled_when(mut self, can: impl Fn() -> bool + 'static) -> Self {
        self.can = Some(Rc::new(can));
        self
    }
}

impl Command for Action {
    fn can_execute(&self) -> bool {
        self.can.as_ref().is_none_or(|can| can())
    }

    fn execute(&self) -> Result<(), GafError> {
        if self.can_execute() {
            (self.run)();
        }
        Ok(())
    }
}
