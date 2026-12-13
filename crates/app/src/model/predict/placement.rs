//! Where each typed key places a guess on the current [`Frame`]: printable
//! characters (with right-prompt/border headroom, faint autosuggestions, and
//! blank-line wrap), Backspace over unconfirmed or confirmed cells, and
//! Left/Right cursor movement.

use super::super::render::Frame;
use super::Predictor;
use super::guess::{Guess, Kind, cell, is_faint, single_char};
use super::key::Key;
use std::time::Instant;

#[derive(Clone, Copy)]
struct Pos {
    col: u16,
    row: u16,
}

impl Predictor {
    /// Where the next guess goes: after the last one, else at `frame`'s cursor.
    fn place(&self, frame: &Frame) -> Option<Pos> {
        let (col, row) = match self.guesses.back() {
            Some(g) => g.next(frame.size.0),
            None if frame.cursor.on_wide_tail => return None,
            None => frame.cursor.position?,
        };
        Some(Pos { col, row })
    }

    pub(super) fn make_guess(&mut self, key: Key, frame: &Frame, now: Instant) -> Option<Guess> {
        let pos = self.place(frame)?;
        match key {
            Key::Char(ch) => self.guess_char(ch, frame, pos, now),
            Key::Backspace => self.guess_backspace(frame, pos, now),
            Key::Left => self.guess_left(frame, pos, now),
            Key::Right => self.guess_right(frame, pos, now),
            Key::Other => None,
        }
    }

    fn guess_char(&mut self, ch: char, frame: &Frame, pos: Pos, now: Instant) -> Option<Guess> {
        let ghost = self.may_type_at(ch, frame, pos)?;
        if self.burst_origin.is_none() {
            self.burst_origin = Some((pos.col, pos.row));
        }
        Some(Guess {
            kind: Kind::Char { ch, ghost },
            col: pos.col,
            row: pos.row,
            at: now,
            burst: self.burst,
            closing: false,
        })
    }

    fn guess_backspace(&mut self, frame: &Frame, pos: Pos, now: Instant) -> Option<Guess> {
        // Case 1: Backspace over an unconfirmed predicted character (drawn or not).
        if let Some(g @ Guess { kind: Kind::Char { ch, .. }, .. }) = self.guesses.back().copied() {
            self.guesses.pop_back();
            return Some(Guess { kind: Kind::Erase(ch), at: now, ..g });
        }
        // Case 2: Backspace over an already-confirmed character within the current burst's line.
        let origin = self.burst_origin?;
        if pos.row != origin.1 || pos.col <= origin.0 {
            return None;
        }
        let target_col = pos.col - 1;
        if self.guessed_at(target_col, pos.row) {
            return None;
        }
        let was = single_char(cell(frame, target_col, pos.row)?)?;
        Some(Guess {
            kind: Kind::EraseConfirmed(was),
            col: target_col,
            row: pos.row,
            at: now,
            burst: self.burst,
            closing: false,
        })
    }

    fn guess_left(&self, frame: &Frame, pos: Pos, now: Instant) -> Option<Guess> {
        if pos.col == 0 {
            return None;
        }
        let target_col = pos.col - 1;
        if self.guessed_at(target_col, pos.row) || !cell(frame, target_col, pos.row).is_some_and(|t| !t.is_empty()) {
            return None;
        }
        Some(Guess { kind: Kind::Left, col: target_col, row: pos.row, at: now, burst: self.burst, closing: false })
    }

    fn guess_right(&self, frame: &Frame, pos: Pos, now: Instant) -> Option<Guess> {
        if pos.col + 1 >= frame.size.0
            || self.guessed_at(pos.col, pos.row)
            || !cell(frame, pos.col, pos.row).is_some_and(|t| !t.is_empty())
        {
            return None;
        }
        Some(Guess { kind: Kind::Right, col: pos.col, row: pos.row, at: now, burst: self.burst, closing: false })
    }

    /// Returns `Some(ghost)` if `ch` may be guessed at `pos`, or `None` if
    /// typing here could shift mid-line text or collide with a right-hand
    /// prompt / TUI border.
    fn may_type_at(&self, ch: char, frame: &Frame, pos: Pos) -> Option<bool> {
        let (cols, rows) = frame.size;
        if pos.col >= cols || pos.row >= rows || self.guesses.back().is_some_and(|g| g.kind == Kind::Erase(ch)) {
            return None;
        }
        if is_faint(frame, pos.col, pos.row) && !self.guessed_at(pos.col, pos.row) {
            return Some(true);
        }
        if !self.cell_is_open(frame, pos.col, pos.row) {
            return None;
        }
        self.has_room_after(frame, pos).then_some(false)
    }

    /// Require one open cell ahead on the row (before an RPROMPT or TUI border),
    /// or blank continuation cells at the start of the next row for wrapping.
    fn has_room_after(&self, frame: &Frame, pos: Pos) -> bool {
        let (cols, rows) = frame.size;
        if pos.col + 1 < cols {
            return self.cell_is_open(frame, pos.col + 1, pos.row) || is_faint(frame, pos.col + 1, pos.row);
        }
        pos.row + 1 < rows
            && self.cell_is_open(frame, 0, pos.row + 1)
            && (cols < 2 || self.cell_is_open(frame, 1, pos.row + 1))
    }

    fn cell_is_open(&self, frame: &Frame, col: u16, row: u16) -> bool {
        cell(frame, col, row) == Some("") || self.guessed_at(col, row)
    }

    fn guessed_at(&self, col: u16, row: u16) -> bool {
        self.guesses.iter().any(|g| {
            g.row == row
                && g.col == col
                && matches!(g.kind, Kind::Char { .. } | Kind::Erase(_) | Kind::EraseConfirmed(_))
        })
    }
}
