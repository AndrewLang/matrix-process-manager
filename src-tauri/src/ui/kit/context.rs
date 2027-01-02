//! What event handlers and views can ask of the window.

use super::text_input::TextInput;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default)]
pub struct Event {
    pub x: f32,
    pub y: f32,
    pub click_count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub x: f32,
    pub y: f32,
    pub start_x: f32,
    pub start_y: f32,
    pub phase: DragPhase,
}

/// A key press, named like `"enter"`, `"up"`, `"k"` or typed text.
#[derive(Clone, Debug, Default)]
pub struct KeyPress {
    pub key: String,
    pub control: bool,
    pub shift: bool,
    /// Typed text, when the press produced any.
    pub text: Option<String>,
}

pub enum FocusRequest {
    Input(Rc<TextInput>),
    Clear,
}

#[derive(Default)]
pub struct Cx {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) focused: Option<*const TextInput>,
    pub(crate) focus: Option<FocusRequest>,
    pub(crate) scroll: Vec<(Rc<str>, f32)>,
}

impl Cx {
    /// The window's client width.
    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn is_focused(&self, input: &Rc<TextInput>) -> bool {
        self.focused == Some(Rc::as_ptr(input))
    }

    pub fn focus_input(&mut self, input: &Rc<TextInput>) {
        self.focus = Some(FocusRequest::Input(input.clone()));
    }

    pub fn blur(&mut self) {
        self.focus = Some(FocusRequest::Clear);
    }

    /// Scrolls the element with `id` to `offset`; `f32::MAX` means the end.
    pub fn scroll_to(&mut self, id: impl AsRef<str>, offset: f32) {
        self.scroll.push((Rc::from(id.as_ref()), offset));
    }

    pub fn scroll_to_bottom(&mut self, id: impl AsRef<str>) {
        self.scroll_to(id, f32::MAX);
    }
}
