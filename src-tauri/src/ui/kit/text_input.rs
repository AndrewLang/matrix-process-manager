//! A single- or multi-line text field model bound to a signal.

use super::context::Cx;
use gaf::{EditKey, Signal};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub type Submit = Rc<dyn Fn(&mut Cx)>;

pub struct TextInput {
    text: Signal<String>,
    placeholder: RefCell<String>,
    /// Caret and selection anchor as byte offsets.
    selection: Cell<(usize, usize)>,
    masked: Cell<bool>,
    multiline: bool,
    submit: RefCell<Option<Submit>>,
}

impl TextInput {
    pub fn new(placeholder: impl Into<String>) -> Rc<Self> {
        Rc::new(Self::build(placeholder, false))
    }

    pub fn multiline(placeholder: impl Into<String>) -> Rc<Self> {
        Rc::new(Self::build(placeholder, true))
    }

    fn build(placeholder: impl Into<String>, multiline: bool) -> Self {
        Self {
            text: Signal::new(String::new()),
            placeholder: RefCell::new(placeholder.into()),
            selection: Cell::new((0, 0)),
            masked: Cell::new(false),
            multiline,
            submit: RefCell::new(None),
        }
    }

    pub fn value(&self) -> String {
        self.text.get()
    }

    /// The signal behind the field, for computed values and effects.
    pub fn text(&self) -> Signal<String> {
        self.text.clone()
    }

    /// Replaces the text and puts the caret at the end.
    pub fn set_value(&self, value: impl Into<String>) {
        let value = value.into();
        let end = value.len();
        self.selection.set((end, end));
        self.text.set(value);
    }

    pub fn placeholder(&self) -> String {
        self.placeholder.borrow().clone()
    }

    pub fn is_masked(&self) -> bool {
        self.masked.get()
    }

    pub fn set_masked(&self, masked: bool) {
        self.masked.set(masked);
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// Runs `submit` when Enter is pressed in the field.
    pub fn on_submit(&self, submit: impl Fn(&mut Cx) + 'static) {
        *self.submit.borrow_mut() = Some(Rc::new(submit));
    }

    pub(crate) fn submit(&self) -> Option<Submit> {
        self.submit.borrow().clone()
    }

    /// The caret and anchor, clamped to the current text.
    pub fn selection(&self) -> (usize, usize) {
        let text = self.text.get();
        let clamp = |mut offset: usize| {
            offset = offset.min(text.len());
            while !text.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        };
        let (caret, anchor) = self.selection.get();
        (clamp(caret), clamp(anchor))
    }

    pub fn move_to(&self, offset: usize, extend: bool) {
        let (_, anchor) = self.selection();
        self.selection
            .set((offset, if extend { anchor } else { offset }));
    }

    pub fn selected_text(&self) -> String {
        let (caret, anchor) = self.selection();
        self.text.get()[caret.min(anchor)..caret.max(anchor)].to_owned()
    }

    /// Replaces the selection with `inserted`.
    pub fn insert(&self, inserted: &str) {
        let inserted: String = if self.multiline {
            inserted.replace("\r\n", "\n")
        } else {
            inserted.chars().filter(|c| !c.is_control()).collect()
        };
        let (caret, anchor) = self.selection();
        let (start, end) = (caret.min(anchor), caret.max(anchor));
        let mut text = self.text.get();
        text.replace_range(start..end, &inserted);
        let next = start + inserted.len();
        self.selection.set((next, next));
        self.text.set(text);
    }

    pub fn delete_selection(&self) -> bool {
        let (caret, anchor) = self.selection();
        if caret == anchor {
            return false;
        }
        self.insert("");
        true
    }

    pub fn backspace(&self, word: bool) {
        if self.delete_selection() {
            return;
        }
        let (caret, _) = self.selection();
        let text = self.text.get();
        let start = if word {
            previous_word(&text, caret)
        } else {
            previous_char(&text, caret)
        };
        self.selection.set((start, caret));
        self.delete_selection();
    }

    pub fn edit(&self, key: EditKey, extend: bool, word: bool) {
        let (caret, anchor) = self.selection();
        let text = self.text.get();
        match key {
            EditKey::Left if !extend && caret != anchor => self.move_to(caret.min(anchor), false),
            EditKey::Right if !extend && caret != anchor => self.move_to(caret.max(anchor), false),
            EditKey::Left if word => self.move_to(previous_word(&text, caret), extend),
            EditKey::Right if word => self.move_to(next_word(&text, caret), extend),
            EditKey::Left => self.move_to(previous_char(&text, caret), extend),
            EditKey::Right => self.move_to(next_char(&text, caret), extend),
            EditKey::Home | EditKey::Up => self.move_to(0, extend),
            EditKey::End | EditKey::Down => self.move_to(text.len(), extend),
            EditKey::Backspace => self.backspace(word),
            EditKey::Delete => {
                if !self.delete_selection() {
                    let end = if word {
                        next_word(&text, caret)
                    } else {
                        next_char(&text, caret)
                    };
                    self.selection.set((end, caret));
                    self.delete_selection();
                }
            }
            EditKey::SelectAll => self.selection.set((text.len(), 0)),
            _ => {}
        }
    }
}

fn previous_char(text: &str, offset: usize) -> usize {
    text[..offset]
        .char_indices()
        .next_back()
        .map_or(0, |(index, _)| index)
}

fn next_char(text: &str, offset: usize) -> usize {
    text[offset..]
        .chars()
        .next()
        .map_or(text.len(), |c| offset + c.len_utf8())
}

fn previous_word(text: &str, offset: usize) -> usize {
    let trimmed = text[..offset].trim_end();
    trimmed
        .rfind(char::is_whitespace)
        .map_or(0, |index| index + 1)
}

fn next_word(text: &str, offset: usize) -> usize {
    let rest = &text[offset..];
    let start = rest.len() - rest.trim_start().len();
    rest[start..]
        .find(char::is_whitespace)
        .map_or(text.len(), |index| offset + start + index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_around_multibyte_text_and_selection() {
        let input = TextInput::new("");
        input.set_value("héllo world");
        input.edit(EditKey::Backspace, false, true);
        assert_eq!(input.value(), "héllo ");
        input.edit(EditKey::Home, false, false);
        input.edit(EditKey::Right, false, false);
        input.edit(EditKey::Delete, false, false);
        assert_eq!(input.value(), "hllo ");
        input.edit(EditKey::End, true, false);
        input.insert("i\n");
        assert_eq!(input.value(), "hi");
    }
}
