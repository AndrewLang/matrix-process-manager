//! The GAF control that hosts an element tree and routes input to it.

use super::{
    context::{Cx, Drag, DragPhase, Event, FocusRequest, KeyPress},
    element::{DragHandler, El, Handler},
    painter::{text_style, text_width},
    render::{render, Bounds, Frame, Hit, InputHit, Memory},
    text_input::TextInput,
};
use gaf::{
    Control, EditKey, EventPhase, GafError, InputEvent, Point, Rect, RenderContext, ScrollAction,
    ScrollDelta, Size,
};
use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    time::{Duration, Instant},
};

const LINE_SCROLL: f32 = 60.;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// A screen built from elements each frame.
pub trait Screen {
    fn render(&self, cx: &mut Cx) -> El;

    /// Handles a key that no text field consumed.
    fn key(&self, _key: &KeyPress, _cx: &mut Cx) -> bool {
        false
    }
}

#[derive(Default)]
struct State {
    hits: Vec<Hit>,
    memory: Memory,
    hovered: HashSet<u64>,
    pointer: Option<(f32, f32)>,
    focused: Option<Rc<TextInput>>,
    press: Option<Press>,
    last_click: Option<(u64, Instant)>,
    width: f32,
    height: f32,
}

struct Press {
    click: Option<(u64, Handler)>,
    drag: Option<DragHandler>,
    select: Option<InputHit>,
    start: (f32, f32),
}

pub struct Surface {
    screen: Rc<dyn Screen>,
    name: &'static str,
    bounds: Rect,
    state: RefCell<State>,
}

impl Surface {
    pub fn new(name: &'static str, screen: Rc<dyn Screen>) -> Self {
        Self {
            screen,
            name,
            bounds: Rect::new(Point::empty(), Size::empty()).expect("empty rect"),
            state: RefCell::default(),
        }
    }

    fn cx(&self) -> Cx {
        let state = self.state.borrow();
        Cx {
            width: state.width,
            height: state.height,
            focused: state.focused.as_ref().map(Rc::as_ptr),
            ..Cx::default()
        }
    }

    fn apply(&self, cx: Cx) {
        let mut state = self.state.borrow_mut();
        match cx.focus {
            Some(FocusRequest::Input(input)) => state.focused = Some(input),
            Some(FocusRequest::Clear) => state.focused = None,
            None => {}
        }
        state.memory.pending_scroll.extend(cx.scroll);
    }

    fn run(&self, handler: &Handler, event: Event) {
        let mut cx = self.cx();
        handler(&event, &mut cx);
        self.apply(cx);
    }

    fn drag(&self, handler: &DragHandler, start: (f32, f32), at: (f32, f32), phase: DragPhase) {
        let mut cx = self.cx();
        handler(
            &Drag {
                x: at.0,
                y: at.1,
                start_x: start.0,
                start_y: start.1,
                phase,
            },
            &mut cx,
        );
        self.apply(cx);
    }

    fn key(&self, key: KeyPress) -> bool {
        let mut cx = self.cx();
        let handled = self.screen.key(&key, &mut cx);
        self.apply(cx);
        handled
    }

    fn named(&self, name: &str, control: bool, shift: bool) -> bool {
        self.key(KeyPress {
            key: name.to_owned(),
            control,
            shift,
            text: None,
        })
    }

    /// Hit indices from the topmost element under the pointer up to the root.
    fn chain(&self, x: f32, y: f32) -> Vec<usize> {
        let state = self.state.borrow();
        let top = state.hits.iter().rposition(|hit| hit.area.contains(x, y));
        let mut chain = Vec::new();
        let mut next = top;
        while let Some(index) = next {
            chain.push(index);
            next = state.hits[index].parent;
        }
        chain
    }

    /// The chain truncated at the first element that stops bubbling.
    fn bubble(&self, x: f32, y: f32) -> Vec<usize> {
        let chain = self.chain(x, y);
        let state = self.state.borrow();
        match chain.iter().position(|index| state.hits[*index].occlude) {
            Some(stop) => chain[..=stop].to_vec(),
            None => chain,
        }
    }

    fn update_hover(&self, pointer: Option<(f32, f32)>) -> bool {
        let keys: HashSet<u64> = match pointer {
            Some((x, y)) => {
                let chain = self.chain(x, y);
                let state = self.state.borrow();
                chain.iter().map(|index| state.hits[*index].key).collect()
            }
            None => HashSet::new(),
        };
        let mut state = self.state.borrow_mut();
        state.pointer = pointer;
        let changed = state.hovered != keys;
        state.hovered = keys;
        changed
    }

    fn caret_at(input: &InputHit, x: f32) -> usize {
        let value = input.model.value();
        let style = text_style(input.family, input.weight);
        let mut previous = 0.;
        for (offset, character) in value.char_indices() {
            let end = offset + character.len_utf8();
            let width = if input.model.is_masked() {
                text_width(
                    &"•".repeat(value[..end].chars().count()),
                    input.size,
                    style,
                )
            } else {
                text_width(&value[..end], input.size, style)
            };
            if x - input.text_x < (previous + width) / 2. {
                return offset;
            }
            previous = width;
        }
        value.len()
    }

    fn press(&self, x: f32, y: f32) -> bool {
        self.update_hover(Some((x, y)));
        let chain = self.bubble(x, y);
        let (mouse_down, drag, click, input) = {
            let state = self.state.borrow();
            let find = |pick: &dyn Fn(&Hit) -> Option<Handler>| {
                chain.iter().find_map(|index| pick(&state.hits[*index]))
            };
            let mouse_down = find(&|hit| hit.events.mouse_down.clone());
            let drag = chain
                .iter()
                .find_map(|index| state.hits[*index].events.drag.clone());
            let click = chain.iter().find_map(|index| {
                let hit = &state.hits[*index];
                hit.events.click.clone().map(|click| (hit.key, click))
            });
            let input = chain
                .iter()
                .find_map(|index| state.hits[*index].input.clone());
            (mouse_down, drag, click, input)
        };
        match &input {
            Some(input) => {
                let offset = Self::caret_at(input, x);
                input.model.move_to(offset, false);
                self.state.borrow_mut().focused = Some(input.model.clone());
            }
            None => self.state.borrow_mut().focused = None,
        }
        let event = Event {
            x,
            y,
            click_count: 1,
        };
        if let Some(handler) = mouse_down {
            self.run(&handler, event);
        }
        if let Some(handler) = &drag {
            self.drag(handler, (x, y), (x, y), DragPhase::Start);
        }
        self.state.borrow_mut().press = Some(Press {
            click,
            drag,
            select: input,
            start: (x, y),
        });
        true
    }

    fn release(&self, point: Option<(f32, f32)>) -> bool {
        let Some(press) = self.state.borrow_mut().press.take() else {
            return false;
        };
        let at = point.unwrap_or(press.start);
        if let Some(handler) = &press.drag {
            self.drag(handler, press.start, at, DragPhase::End);
        }
        let Some((key, handler)) = press.click.filter(|_| point.is_some()) else {
            return true;
        };
        let still_over = {
            let chain = self.bubble(at.0, at.1);
            let state = self.state.borrow();
            chain.iter().any(|index| state.hits[*index].key == key)
        };
        if !still_over {
            return true;
        }
        let now = Instant::now();
        let double = matches!(
            self.state.borrow().last_click,
            Some((last, time)) if last == key && now - time < DOUBLE_CLICK
        );
        self.state.borrow_mut().last_click = (!double).then_some((key, now));
        self.run(
            &handler,
            Event {
                x: at.0,
                y: at.1,
                click_count: if double { 2 } else { 1 },
            },
        );
        true
    }

    fn pointer_moved(&self, x: f32, y: f32) -> bool {
        let (drag, select, start) = match &self.state.borrow().press {
            Some(press) => (press.drag.clone(), press.select.clone(), press.start),
            None => return false,
        };
        if let Some(handler) = drag {
            self.drag(&handler, start, (x, y), DragPhase::Move);
            return true;
        }
        if let Some(input) = select {
            input.model.move_to(Self::caret_at(&input, x), true);
            return true;
        }
        false
    }

    fn scroll(&self, x: f32, y: f32, delta: f32) -> bool {
        let chain = self.bubble(x, y);
        let mut state = self.state.borrow_mut();
        for index in chain {
            let hit = &state.hits[index];
            if !hit.scroll {
                continue;
            }
            let key = hit.key;
            let max = state.memory.scroll_max.get(&key).copied().unwrap_or_default();
            let offset = state.memory.scroll.entry(key).or_default();
            let horizontal = max.1 <= 0.;
            let (current, limit) = if horizontal {
                (&mut offset.0, max.0)
            } else {
                (&mut offset.1, max.1)
            };
            let next = (*current + delta).clamp(0., limit);
            if next != *current {
                *current = next;
                return true;
            }
        }
        false
    }

    fn focused(&self) -> Option<Rc<TextInput>> {
        self.state.borrow().focused.clone()
    }

    fn accelerator(&self, name: &str) -> bool {
        let mut parts: Vec<&str> = name.split('+').collect();
        let key = parts.pop().unwrap_or_default().to_lowercase();
        let control = parts.contains(&"Ctrl");
        let shift = parts.contains(&"Shift");
        self.named(&key, control, shift)
    }

    fn handle(&mut self, event: &InputEvent) -> bool {
        let xy = |p: &Point| (p.x(), p.y());
        match event {
            InputEvent::PointerPressed(p) => self.press(p.x(), p.y()),
            InputEvent::PointerReleased(p) => self.release(Some(xy(p))),
            InputEvent::PointerCancelled => self.release(None),
            InputEvent::PointerMoved(p) => self.pointer_moved(p.x(), p.y()),
            InputEvent::ScrollAt { position, delta } => {
                let delta = match delta {
                    ScrollDelta::Pixels(value) => *value as f32,
                    ScrollDelta::Lines(value) => *value as f32 * LINE_SCROLL,
                    ScrollDelta::Pages(value) => *value as f32 * self.state.borrow().height,
                };
                self.scroll(position.x(), position.y(), delta)
            }
            InputEvent::Scroll(action) => match action {
                ScrollAction::PageUp => self.named("pageup", false, false),
                ScrollAction::PageDown => self.named("pagedown", false, false),
                _ => false,
            },
            InputEvent::TextCommit(text) => match self.focused() {
                Some(input) => {
                    input.insert(text);
                    true
                }
                None => self.key(KeyPress {
                    key: text.to_lowercase(),
                    control: false,
                    shift: false,
                    text: Some(text.clone()),
                }),
            },
            InputEvent::Backspace => match self.focused() {
                Some(input) => {
                    input.backspace(false);
                    true
                }
                None => self.named("backspace", false, false),
            },
            InputEvent::Activate => match self.focused() {
                Some(input) if input.is_multiline() => {
                    input.insert("\n");
                    true
                }
                Some(input) => match input.submit() {
                    Some(submit) => {
                        let mut cx = self.cx();
                        submit(&mut cx);
                        self.apply(cx);
                        true
                    }
                    None => self.named("enter", false, false),
                },
                None => self.named("enter", false, false),
            },
            InputEvent::Dismiss => {
                let handled = self.named("escape", false, false);
                let blurred = self.state.borrow_mut().focused.take().is_some();
                handled || blurred
            }
            InputEvent::TraverseFocus { backward } => self.named("tab", false, *backward),
            InputEvent::EditKey { key, extend, word } => match self.focused() {
                Some(input) => {
                    if matches!(key, EditKey::Up | EditKey::Down) && !input.is_multiline() {
                        let name = if *key == EditKey::Up { "up" } else { "down" };
                        if self.named(name, *word, *extend) {
                            return true;
                        }
                    }
                    input.edit(*key, *extend, *word);
                    true
                }
                None => {
                    let name = match key {
                        EditKey::Left => "left",
                        EditKey::Right => "right",
                        EditKey::Up => "up",
                        EditKey::Down => "down",
                        EditKey::Home => "home",
                        EditKey::End => "end",
                        EditKey::Delete => "delete",
                        _ => return false,
                    };
                    self.named(name, *word, *extend)
                }
            },
            InputEvent::Copy { cut, buffer } => match self.focused() {
                Some(input) if !input.selected_text().is_empty() => {
                    if !input.is_masked() {
                        buffer.set(input.selected_text());
                        if *cut {
                            input.delete_selection();
                        }
                    }
                    true
                }
                _ => false,
            },
            InputEvent::Accelerator(name) => self.accelerator(name),
            // GAF reports Ctrl+Z as undo; terminals need the key.
            InputEvent::Undo if self.focused().is_none() => self.named("z", true, false),
            _ => false,
        }
    }
}

impl Control for Surface {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let mut state = self.state.borrow_mut();
        state.width = bounds.size().width();
        state.height = bounds.size().height();
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        let mut cx = self.cx();
        let root = self.screen.render(&mut cx);
        self.apply(cx);
        let time = context.frame_time();
        let area = Bounds {
            x: self.bounds.origin().x(),
            y: self.bounds.origin().y(),
            w: self.bounds.size().width(),
            h: self.bounds.size().height(),
        };
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let mut frame = Frame {
            opacity: 1.,
            memory: &mut state.memory,
            hovered: &state.hovered,
            focused: state.focused.as_ref().map(Rc::as_ptr),
            time,
            hits: Vec::new(),
            animating: false,
        };
        render(context, &mut frame, root, area);
        let animating = frame.animating;
        state.hits = frame.hits;
        if animating {
            context.request_animation_frame();
        }
        Ok(())
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase == EventPhase::Capture {
            return Ok(false);
        }
        Ok(self.handle(event))
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        self.update_hover(position.map(|p| (p.x(), p.y())))
    }

    fn focusable(&self) -> bool {
        true
    }

    fn accepts_unfocused_input(&self) -> bool {
        true
    }

    fn semantics(&self) -> Option<(gaf::SemanticRole, &str)> {
        Some((gaf::SemanticRole::Group, self.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::kit::{div, input};
    use gaf::Color;
    use std::cell::Cell;

    struct Popup {
        backdrop: Rc<Cell<u32>>,
        button: Rc<Cell<u32>>,
        field: Rc<TextInput>,
    }

    impl Screen for Popup {
        fn render(&self, _: &mut Cx) -> El {
            let backdrop = self.backdrop.clone();
            let button = self.button.clone();
            div()
                .size_full()
                .on_click(move |_, _| backdrop.set(backdrop.get() + 1))
                .child(
                    div()
                        .occlude()
                        .w(100.)
                        .h(100.)
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .h(40.)
                                .on_click(move |_, _| button.set(button.get() + 1)),
                        )
                        .child(input(&self.field).h(30.).w_full()),
                )
        }
    }

    fn click(surface: &mut Surface, x: f32, y: f32) {
        let point = Point::new(x, y).unwrap();
        surface
            .on_event(&InputEvent::PointerPressed(point), EventPhase::Target)
            .unwrap();
        surface
            .on_event(&InputEvent::PointerReleased(point), EventPhase::Target)
            .unwrap();
    }

    #[test]
    fn routes_clicks_and_typing_to_the_topmost_element() {
        let backdrop = Rc::new(Cell::new(0));
        let button = Rc::new(Cell::new(0));
        let field = TextInput::new("");
        let mut surface = Surface::new(
            "test",
            Rc::new(Popup {
                backdrop: backdrop.clone(),
                button: button.clone(),
                field: field.clone(),
            }),
        );
        let size = Size::new(400., 300.).unwrap();
        surface.arrange(Rect::new(Point::empty(), size).unwrap());
        surface
            .paint(&mut RenderContext::new(size, Color::rgba(0, 0, 0, 255)))
            .unwrap();

        click(&mut surface, 10., 10.);
        click(&mut surface, 10., 90.);
        assert_eq!((button.get(), backdrop.get()), (1, 0));

        click(&mut surface, 10., 50.);
        surface
            .on_event(&InputEvent::TextCommit("ab".into()), EventPhase::Target)
            .unwrap();
        assert_eq!(field.value(), "ab");

        click(&mut surface, 300., 200.);
        assert_eq!(backdrop.get(), 1);
    }
}
