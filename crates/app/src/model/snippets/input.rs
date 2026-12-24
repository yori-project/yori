//! One of the form's fields: the text in it, and how far it is scrolled so
//! that the caret stays in the room it is drawn in.

use crate::model::viewer::{Editor, Encoding};

/// Lines and columns: how far a field is scrolled, or how much of it shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Extent {
    /// Lines.
    pub lines: usize,
    /// Columns, a character each and a tab up to its stop.
    pub columns: usize,
}

/// A field's text.
#[derive(Debug, Clone)]
pub struct Input {
    /// The text, its carets, selections and undo.
    pub editor: Editor,
    scrolled: Extent,
    room: Extent,
}

impl Input {
    /// A field saying `text`.
    pub(crate) fn new(text: &str) -> Input {
        let editor = Editor::new(text, Encoding::Utf8, false);
        Input { editor, scrolled: Extent::default(), room: Extent::default() }
    }

    /// What is scrolled out of it, above and at its left, as last drawn.
    pub fn scrolled(&self) -> Extent {
        self.scrolled
    }

    /// What is scrolled out of it when drawn with `room` for its text: as
    /// it was, or, where that room is new, as brings the caret in.
    pub fn scrolled_in(&self, room: Extent) -> Extent {
        if room == self.room { self.scrolled } else { self.following(room) }
    }

    /// It was drawn with `room` for its text.
    pub fn drawn(&mut self, room: Extent) {
        self.scrolled = self.scrolled_in(room);
        self.room = room;
    }

    /// Scroll as little as brings the caret in, once it moved.
    pub fn follow_caret(&mut self) {
        self.scrolled = self.following(self.room);
    }

    fn following(&self, room: Extent) -> Extent {
        let (line, column) = self.editor.primary_visual();
        let most = self.editor.line_count().saturating_sub(room.lines);
        Extent {
            lines: brought_in(self.scrolled.lines, line, room.lines).min(most),
            columns: brought_in(self.scrolled.columns, column, room.columns),
        }
    }

    /// Scroll by `lines`, held within the text. Whether it moved.
    pub fn scroll(&mut self, lines: isize) -> bool {
        let most = self.editor.line_count().saturating_sub(self.room.lines.max(1));
        let to = self.scrolled.lines.saturating_add_signed(lines).min(most);
        let moved = to != self.scrolled.lines;
        self.scrolled.lines = to;
        moved
    }
}

/// The first of `room` shown places, from `first`, moved as little as shows
/// `at`.
fn brought_in(first: usize, at: usize, room: usize) -> usize {
    first.min(at).max((at + 1).saturating_sub(room.max(1)))
}
