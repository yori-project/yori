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

/// Parameters for a range deletion on one row (`[start .. end)`, shifting
/// `[end .. tail_end)` left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DeleteSpan {
    pub(super) start: u16,
    pub(super) end: u16,
    pub(super) tail_end: u16,
    pub(super) start_was: char,
    pub(super) tail_was: char,
    pub(super) cursor_before: u16,
    /// True when Backspace wrapped back from column 0 of `row + 1` onto `(start, row)`.
    pub(super) wrapped_from_next_row: bool,
}

/// Parameters for a cursor move from `(from_col, row)` to `(to_col, to_row)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MoveSpan {
    pub(super) from_col: u16,
    pub(super) to_col: u16,
    pub(super) to_row: u16,
}

/// One guess: where the program would draw it, and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Append or overwrite one character in this cell (`ghost`: over faint text).
    Char { ch: char, ghost: bool },
    /// Mid-line insert at `(col, row)`, shifting `[col .. shift_end)` right by 1.
    Insert { ch: char, was: char, shift_end: u16 },
    /// Backspace/word-delete over a still-unconfirmed predicted character.
    Erase(char),
    /// Delete a range on `row`, shifting any trailing text left.
    DeleteRange(DeleteSpan),
    /// Pure cursor move.
    Move(MoveSpan),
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
            Kind::Char { .. } => {
                if self.col + 1 >= cols {
                    (0, self.row + 1)
                } else {
                    (self.col + 1, self.row)
                }
            }
            Kind::Insert { .. } => (self.col + 1, self.row),
            Kind::Erase(_) => (self.col, self.row),
            Kind::DeleteRange(span) => (span.start, self.row),
            Kind::Move(mv) => (mv.to_col, mv.to_row),
        }
    }

    /// Whether confirming this guess proves the program is echoing typed keys
    /// where guessed (so it can confirm its burst).
    pub(super) fn confirms_burst(&self) -> bool {
        match self.kind {
            Kind::Char { .. } | Kind::Insert { .. } => true,
            Kind::Move(mv) => {
                (mv.to_row == self.row && mv.from_col.abs_diff(mv.to_col) == 1) || mv.to_row.abs_diff(self.row) == 1
            }
            Kind::Erase(_) | Kind::DeleteRange(_) => false,
        }
    }

    /// What `frame`, with its cursor at `cursor`, says of this guess.
    pub(super) fn verdict(&self, frame: &Frame, cursor: (u16, u16)) -> Verdict {
        let ctx = FrameCursor { frame, cursor };
        match self.kind {
            Kind::Char { ch, ghost } => self.verdict_char(ctx, ch, ghost),
            Kind::Insert { ch, was, .. } => self.verdict_insert(ctx, ch, was),
            Kind::Erase(c) => cell(frame, self.col, self.row).map_or(Verdict::Wrong, |t| erase_verdict(c, t)),
            Kind::DeleteRange(span) => self.verdict_delete_range(ctx, span),
            Kind::Move(mv) => self.verdict_move(cursor, mv),
        }
    }

    fn verdict_char(&self, ctx: FrameCursor<'_>, ch: char, ghost: bool) -> Verdict {
        let Some(text) = cell(ctx.frame, self.col, self.row) else { return Verdict::Wrong };
        let before = ctx.cursor.1 < self.row || (ctx.cursor.1 == self.row && ctx.cursor.0 <= self.col);
        char_verdict(ch, ghost, text, before)
    }

    fn verdict_insert(&self, ctx: FrameCursor<'_>, ch: char, was: char) -> Verdict {
        let Some(text) = cell(ctx.frame, self.col, self.row) else { return Verdict::Wrong };
        let before = ctx.cursor.1 < self.row || (ctx.cursor.1 == self.row && ctx.cursor.0 <= self.col);
        if before {
            return if matches_cell(text, was) || matches_cell(text, ch) { Verdict::Pending } else { Verdict::Wrong };
        }
        if matches_cell(text, ch) {
            Verdict::Confirmed
        } else if !text.is_empty() {
            Verdict::WrongChar
        } else {
            Verdict::Wrong
        }
    }

    fn verdict_delete_range(&self, ctx: FrameCursor<'_>, span: DeleteSpan) -> Verdict {
        let Some(start_text) = cell(ctx.frame, span.start, self.row) else { return Verdict::Wrong };
        let Some(tail_text) = span.tail_end.checked_sub(1).and_then(|c| cell(ctx.frame, c, self.row)) else {
            return Verdict::Wrong;
        };
        if span.cursor_before == span.start {
            return verdict_forward_delete(self.row, ctx.cursor, span, tail_text);
        }
        verdict_backward_delete(self.row, ctx.cursor, span, (start_text, tail_text))
    }

    fn verdict_move(&self, cursor: (u16, u16), mv: MoveSpan) -> Verdict {
        if mv.to_row != self.row {
            return verdict_wrapped_move(self.row, cursor, mv);
        }
        if cursor.1 != self.row {
            return Verdict::Wrong;
        }
        if mv.to_col < mv.from_col {
            if cursor.0 <= mv.to_col {
                Verdict::Confirmed
            } else if cursor.0 <= mv.from_col {
                Verdict::Pending
            } else {
                Verdict::Wrong
            }
        } else if cursor.0 >= mv.to_col {
            Verdict::Confirmed
        } else if cursor.0 >= mv.from_col {
            Verdict::Pending
        } else {
            Verdict::Wrong
        }
    }
}

#[derive(Clone, Copy)]
struct FrameCursor<'a> {
    frame: &'a Frame,
    cursor: (u16, u16),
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

pub(super) fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let ch = chars.next()?;
    chars.next().is_none().then_some(ch)
}

fn is(text: &str, c: char) -> bool {
    single_char(text) == Some(c)
}

fn matches_cell(text: &str, c: char) -> bool {
    if c == ' ' { text.is_empty() } else { is(text, c) }
}

fn verdict_forward_delete(row: u16, cursor: (u16, u16), span: DeleteSpan, tail_text: &str) -> Verdict {
    if cursor.1 != row {
        return Verdict::Wrong;
    }
    if cursor.0 <= span.start && !matches_cell(tail_text, span.tail_was) {
        Verdict::Confirmed
    } else if cursor.0 == span.start && matches_cell(tail_text, span.tail_was) {
        Verdict::Pending
    } else {
        Verdict::Wrong
    }
}

fn verdict_backward_delete(row: u16, cursor: (u16, u16), span: DeleteSpan, texts: (&str, &str)) -> Verdict {
    if delete_still_pending(row, cursor, span, texts) {
        return Verdict::Pending;
    }
    if delete_settled(row, cursor, span, texts.1) || delete_overwritten(span, texts) {
        return Verdict::Confirmed;
    }
    Verdict::Wrong
}

fn verdict_wrapped_move(from_row: u16, cursor: (u16, u16), mv: MoveSpan) -> Verdict {
    if cursor == (mv.from_col, from_row) {
        return Verdict::Pending;
    }
    if cursor.1 != mv.to_row {
        return Verdict::Wrong;
    }
    let reached = if mv.to_row < from_row { cursor.0 <= mv.to_col } else { cursor.0 >= mv.to_col };
    if reached { Verdict::Confirmed } else { Verdict::Wrong }
}

fn delete_still_pending(row: u16, cursor: (u16, u16), span: DeleteSpan, (start_text, tail_text): (&str, &str)) -> bool {
    if span.wrapped_from_next_row {
        return cursor == (0, row + 1) && matches_cell(tail_text, span.tail_was);
    }
    cursor.1 == row
        && cursor.0 >= span.cursor_before
        && matches_cell(start_text, span.start_was)
        && matches_cell(tail_text, span.tail_was)
}

fn delete_settled(row: u16, cursor: (u16, u16), span: DeleteSpan, tail_text: &str) -> bool {
    if cursor.1 != row {
        return false;
    }
    let tail_erased = span.tail_was != ' ' && tail_text.is_empty();
    let cursor_back = cursor.0 <= span.start && (tail_text.is_empty() || !matches_cell(tail_text, span.tail_was));
    tail_erased || cursor_back
}

fn delete_overwritten(span: DeleteSpan, (start_text, tail_text): (&str, &str)) -> bool {
    let start_replaced = !start_text.is_empty() && !matches_cell(start_text, span.start_was);
    let tail_replaced = span.tail_was != ' ' && !tail_text.is_empty() && !matches_cell(tail_text, span.tail_was);
    start_replaced || tail_replaced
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
