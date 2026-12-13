//! One guess of a pane's, its burst identity, and what its frame says of it:
//! confirmed, pending or wrong.

use super::super::render::Frame;
use std::time::Instant;

/// A burst's monotonically increasing number (from 1; 0 means no burst drawn yet).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Burst(pub(super) u64);

impl Burst {
    pub(super) fn next(self) -> Burst {
        Burst(self.0 + 1)
    }
}

/// One guess: where the program would draw it, and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// This character in this cell (`ghost`: cell held faint autosuggestion text).
    Char { ch: char, ghost: bool },
    /// Backspace over a still-unconfirmed predicted character: the cell is drawn
    /// blank again (both the character's echo and the Backspace's are still to come).
    Erase(char),
    /// Backspace over an already-confirmed character `was` on the current line:
    /// the cell is drawn blank and the cursor steps back onto `(col, row)`.
    EraseConfirmed(char),
    /// The cursor moved left onto `(col, row)`.
    Left,
    /// The cursor moved right past `(col, row)`.
    Right,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Guess {
    pub(super) kind: Kind,
    pub(super) col: u16,
    pub(super) row: u16,
    /// When its key was typed.
    pub(super) at: Instant,
    /// Which burst this guess belongs to: drawn iff `burst <= drawn_through`.
    pub(super) burst: Burst,
    /// Typed before a key that guesses nothing (Enter, say): kept drawn
    /// until the frame next changes, then dropped unless it was confirmed.
    pub(super) closing: bool,
}

impl Guess {
    /// Where the next key's guess goes, after this one, on a screen `cols` wide.
    pub(super) fn next(&self, cols: u16) -> (u16, u16) {
        match self.kind {
            Kind::Char { .. } | Kind::Right => {
                if self.col + 1 >= cols {
                    (0, self.row + 1)
                } else {
                    (self.col + 1, self.row)
                }
            }
            Kind::Erase(_) | Kind::EraseConfirmed(_) | Kind::Left => (self.col, self.row),
        }
    }

    /// Whether confirming this guess proves the program is echoing typed keys
    /// where guessed (so it can confirm its burst).
    pub(super) fn confirms_burst(&self) -> bool {
        matches!(self.kind, Kind::Char { .. } | Kind::Right | Kind::Left)
    }

    /// What `frame`, with its cursor at `cursor`, says of this guess.
    pub(super) fn verdict(&self, frame: &Frame, cursor: (u16, u16)) -> Verdict {
        let Some(text) = cell(frame, self.col, self.row) else { return Verdict::Wrong };
        let before = cursor.1 < self.row || (cursor.1 == self.row && cursor.0 <= self.col);
        match self.kind {
            Kind::Char { ch, ghost } => char_verdict(ch, ghost, text, before),
            Kind::Erase(c) => erase_verdict(c, text),
            Kind::EraseConfirmed(was) => self.erase_confirmed_verdict(was, text, cursor),
            Kind::Left => self.left_verdict(cursor),
            Kind::Right => self.right_verdict(cursor),
        }
    }

    fn erase_confirmed_verdict(&self, was: char, text: &str, cursor: (u16, u16)) -> Verdict {
        if cursor.1 == self.row && cursor.0 > self.col && is(text, was) {
            return Verdict::Pending;
        }
        if text.is_empty() && cursor.1 == self.row && cursor.0 <= self.col {
            return Verdict::Confirmed;
        }
        if !text.is_empty() && !is(text, was) {
            return Verdict::Confirmed;
        }
        Verdict::Wrong
    }

    fn left_verdict(&self, cursor: (u16, u16)) -> Verdict {
        if cursor.1 == self.row && cursor.0 <= self.col {
            Verdict::Confirmed
        } else if cursor.1 == self.row && cursor.0 > self.col {
            Verdict::Pending
        } else {
            Verdict::Wrong
        }
    }

    fn right_verdict(&self, cursor: (u16, u16)) -> Verdict {
        let past = cursor.1 > self.row || (cursor.1 == self.row && cursor.0 > self.col);
        if past {
            Verdict::Confirmed
        } else if cursor == (self.col, self.row) {
            Verdict::Pending
        } else {
            Verdict::Wrong
        }
    }
}

/// What the frame says of a guess.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Confirmed,
    Pending,
    /// A different character was echoed into this cell (e.g. `*` password mask
    /// or `tr a-z A-Z`): lock guessing until a non-predicted key and frame move.
    WrongChar,
    /// The cursor moved elsewhere without echoing a different character here
    /// (e.g. modal command key): drop the burst without locking.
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

/// Whether cell `(col, row)` is a narrow cell rendered with the faint attribute
/// (e.g. shell autosuggestion ghost text).
pub(super) fn is_faint(frame: &Frame, col: u16, row: u16) -> bool {
    let Some(row) = frame.rows.get(usize::from(row)) else { return false };
    let Some(c) = row.cells.get(usize::from(col)) else { return false };
    c.width == yori_vt::Width::Narrow && c.style.faint
}

pub(super) fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let ch = chars.next()?;
    chars.next().is_none().then_some(ch)
}

fn is(text: &str, c: char) -> bool {
    single_char(text) == Some(c)
}

/// What a cell showing `text` says of a guess of `c` there (`before`: the
/// cursor is at or before the cell; `ghost`: the cell held faint ghost text).
fn char_verdict(c: char, ghost: bool, text: &str, before: bool) -> Verdict {
    // Over faint ghost text, wait until the cursor actually passes this cell so
    // matching ghost text can't falsely confirm before the echo arrives and
    // non-matching ghost text doesn't falsely roll back while in flight.
    if ghost && before {
        return Verdict::Pending;
    }
    if !text.is_empty() {
        return if is(text, c) { Verdict::Confirmed } else { Verdict::WrongChar };
    }
    // A blank cell: before the cursor, the echo is still to come; past
    // it, only a space was echoed there.
    match (before, c) {
        (true, _) => Verdict::Pending,
        (false, ' ') => Verdict::Confirmed,
        (false, _) => Verdict::Wrong,
    }
}

fn erase_verdict(c: char, text: &str) -> Verdict {
    if text.is_empty() || is(text, c) { Verdict::Pending } else { Verdict::Confirmed }
}
