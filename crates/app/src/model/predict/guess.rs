//! One guess of a pane's, and what its frame says of it: confirmed,
//! pending or wrong.

use super::super::render::Frame;
use std::time::Instant;

/// One guess: where the program would draw it, and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// This character in this cell.
    Char(char),
    /// Backspace over a predicted character: the cell is drawn blank again
    /// (the character's own echo, and the Backspace's, are still to come).
    Erase(char),
    /// The cursor moved right past this cell.
    Right,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Guess {
    pub(super) kind: Kind,
    pub(super) col: u16,
    pub(super) row: u16,
    /// When its key was typed.
    pub(super) at: Instant,
    /// Drawn: typed once the last [`ECHOES`](super::ECHOES) keys had echoed.
    pub(super) shown: bool,
    /// Typed before a key that guesses nothing (Enter, say): kept drawn
    /// until the frame next changes, then dropped unless it was confirmed,
    /// since what the program does with that key (a new line, a scroll)
    /// moves what the guess would be checked against.
    pub(super) closing: bool,
}

impl Guess {
    /// Where the next key's guess goes, after this one.
    pub(super) fn next(&self) -> (u16, u16) {
        match self.kind {
            Kind::Char(_) | Kind::Right => (self.col + 1, self.row),
            Kind::Erase(_) => (self.col, self.row),
        }
    }

    /// What `frame`, with its cursor at `cursor`, says of this guess.
    pub(super) fn verdict(&self, frame: &Frame, cursor: (u16, u16)) -> Verdict {
        let Some(text) = cell(frame, self.col, self.row) else { return Verdict::Wrong };
        let before = cursor.1 == self.row && cursor.0 <= self.col;
        match self.kind {
            Kind::Char(c) => char_verdict(c, text, before),
            // Until the next character typed there shows: before it, the
            // cell is blank or still has the one taken back.
            Kind::Erase(c) if text.is_empty() || is(text, c) => Verdict::Pending,
            Kind::Erase(_) => Verdict::Confirmed,
            Kind::Right => self.right_verdict(cursor),
        }
    }

    /// What the cursor, at `cursor`, says of the cursor moving right past
    /// this guess's cell.
    fn right_verdict(&self, cursor: (u16, u16)) -> Verdict {
        match cursor {
            (col, row) if row == self.row && col > self.col => Verdict::Confirmed,
            _ if cursor == (self.col, self.row) => Verdict::Pending,
            _ => Verdict::Wrong,
        }
    }
}

/// What the frame says of a guess.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Confirmed,
    Pending,
    Wrong,
}

/// The text of cell `(col, row)` of `frame`, `""` for a blank one; `None`
/// past its rows or columns, or on a cell that isn't one column.
pub(super) fn cell(frame: &Frame, col: u16, row: u16) -> Option<&str> {
    let row = frame.rows.get(usize::from(row))?;
    let c = row.cells.get(usize::from(col))?;
    if c.width != yori_vt::Width::Narrow {
        return None;
    }
    Some(match row.cell_text(c) {
        " " => "",
        t => t,
    })
}

fn is(text: &str, c: char) -> bool {
    let mut chars = text.chars();
    chars.next() == Some(c) && chars.next().is_none()
}

/// What a cell showing `text` says of a guess of `c` there (`before`: the
/// cursor is on the row, at or before it).
fn char_verdict(c: char, text: &str, before: bool) -> Verdict {
    if !text.is_empty() {
        return if is(text, c) { Verdict::Confirmed } else { Verdict::Wrong };
    }
    // A blank cell: before the cursor, the echo is still to come; past
    // it, only a space was echoed there.
    match (before, c) {
        (true, _) => Verdict::Pending,
        (false, ' ') => Verdict::Confirmed,
        (false, _) => Verdict::Wrong,
    }
}
