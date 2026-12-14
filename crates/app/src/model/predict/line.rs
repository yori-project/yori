//! Virtual view of a single terminal row after applying pending predicted
//! edits, used both for placing new editing guesses (mid-line insert, word/line
//! delete, word/line motion) and for building a deduplicated [`Overlay`].

use super::super::render::Frame;
use super::guess::{Guess, Kind, single_char};
use super::key::WordKind;
use super::overlay::Cell;
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
struct Slot {
    ch: Option<char>,
    faint: bool,
    narrow: bool,
    edited_at: Option<Instant>,
    changed: bool,
}

/// One row of the viewport with pending guesses applied in order.
pub(super) struct VirtualLine {
    row: u16,
    slots: Vec<Slot>,
}

impl VirtualLine {
    /// Build from `frame`'s `row` and apply every guess on `row` matching `keep`.
    pub(super) fn of<'a>(frame: &Frame, row: u16, guesses: impl Iterator<Item = &'a Guess>) -> Option<Self> {
        let r = frame.rows.get(usize::from(row))?;
        let mut slots = Vec::with_capacity(r.cells.len());
        for c in &r.cells {
            let narrow = c.width == yori_vt::Width::Narrow;
            let text = if narrow { r.cell_text(c) } else { "" };
            let ch = match text {
                "" | " " => None,
                t => single_char(t),
            };
            slots.push(Slot { ch, faint: narrow && c.style.faint, narrow, edited_at: None, changed: false });
        }
        let mut line = Self { row, slots };
        for g in guesses {
            if g.row == row {
                line.apply(g);
            }
        }
        Some(line)
    }

    pub(super) fn cols(&self) -> u16 {
        self.slots.len() as u16
    }

    pub(super) fn char_at(&self, col: u16) -> Option<char> {
        let s = self.slots.get(usize::from(col))?;
        if s.narrow && !s.faint { s.ch.filter(|&c| c != ' ') } else { None }
    }

    pub(super) fn is_narrow(&self, col: u16) -> bool {
        self.slots.get(usize::from(col)).is_some_and(|s| s.narrow)
    }

    pub(super) fn is_faint(&self, col: u16) -> bool {
        self.slots.get(usize::from(col)).is_some_and(|s| s.narrow && s.faint)
    }

    pub(super) fn is_open(&self, col: u16) -> bool {
        self.slots.get(usize::from(col)).is_some_and(|s| s.narrow && (s.faint || s.ch.is_none() || s.ch == Some(' ')))
    }

    pub(super) fn apply(&mut self, g: &Guess) {
        match g.kind {
            Kind::Char(ch) => self.set(g.col, Some(ch), g.at),
            Kind::Erase(_) => self.set(g.col, None, g.at),
            Kind::Insert { ch, shift_end, .. } => self.apply_insert(g.col, ch, shift_end, g.at),
            Kind::DeleteRange(span) => self.apply_delete(span.start, span.end, span.tail_end, g.at),
            Kind::Move(_) => {}
        }
    }

    fn set(&mut self, col: u16, ch: Option<char>, at: Instant) {
        if let Some(s) = self.slots.get_mut(usize::from(col)) {
            s.ch = ch;
            s.faint = false;
            s.narrow = true;
            s.edited_at = Some(at);
            s.changed = true;
        }
    }

    fn apply_insert(&mut self, col: u16, ch: char, shift_end: u16, at: Instant) {
        let from = usize::from(col);
        let to = usize::from(shift_end).min(self.slots.len().saturating_sub(1));
        if from > to {
            return;
        }
        for i in (from + 1..=to).rev() {
            let prev = self.slots[i - 1];
            self.slots[i] = Slot {
                ch: if prev.faint { None } else { prev.ch },
                faint: false,
                narrow: true,
                edited_at: prev.edited_at.or(Some(at)),
                changed: true,
            };
        }
        self.set(col, Some(ch), at);
    }

    fn apply_delete(&mut self, start: u16, end: u16, tail_end: u16, at: Instant) {
        let s = usize::from(start);
        let e = usize::from(end);
        let t = usize::from(tail_end).min(self.slots.len());
        if s >= e || e > t {
            return;
        }
        let count = e - s;
        for i in s..(t - count) {
            let src = self.slots[i + count];
            self.slots[i] = Slot {
                ch: if src.faint { None } else { src.ch },
                faint: false,
                narrow: true,
                edited_at: src.edited_at.or(Some(at)),
                changed: true,
            };
        }
        for slot in &mut self.slots[(t - count)..t] {
            slot.ch = None;
            slot.faint = false;
            slot.narrow = true;
            slot.edited_at = Some(at);
            slot.changed = true;
        }
    }

    /// Column one past the last editable character scanning right from `from`,
    /// stopping before any 2+ space gap (RPROMPT), faint ghost text, non-narrow
    /// cell, or vertical box-drawing border.
    pub(super) fn tail_end_from(&self, from: u16) -> u16 {
        let mut last = from;
        let mut blanks = 0u16;
        for col in from..self.cols() {
            let s = self.slots[usize::from(col)];
            if !s.narrow || s.faint {
                break;
            }
            match s.ch {
                Some(c) if is_border(c) => break,
                Some(c) if c != ' ' => {
                    blanks = 0;
                    last = col + 1;
                }
                _ => {
                    blanks += 1;
                    if blanks >= 2 {
                        break;
                    }
                }
            }
        }
        last
    }

    /// Column where backward word motion/deletion lands from `col`, clamped to `>= origin`.
    pub(super) fn word_left(&self, origin: u16, col: u16, kind: WordKind) -> u16 {
        let mut c = col.min(self.cols());
        while c > origin && !is_word_cell(self.char_at(c - 1), kind) {
            c -= 1;
        }
        while c > origin && is_word_cell(self.char_at(c - 1), kind) {
            c -= 1;
        }
        c
    }

    /// Column where forward word motion lands from `col`, clamped to `<= end`.
    pub(super) fn word_right(&self, col: u16, end: u16) -> u16 {
        let limit = end.min(self.cols());
        let mut c = col.min(limit);
        while c < limit && !is_word_cell(self.char_at(c), WordKind::Alnum) {
            c += 1;
        }
        while c < limit && is_word_cell(self.char_at(c), WordKind::Alnum) {
            c += 1;
        }
        c
    }

    /// Emit deduplicated overlay cells for every modified column on this row.
    pub(super) fn emit_overlay(&self, out: &mut Vec<Cell>) {
        for (i, s) in self.slots.iter().enumerate() {
            if s.changed
                && let Some(at) = s.edited_at
            {
                out.push(Cell { col: i as u16, row: self.row, text: s.ch, at });
            }
        }
    }
}

fn is_word_cell(ch: Option<char>, kind: WordKind) -> bool {
    let Some(c) = ch else { return false };
    match kind {
        WordKind::Space => !c.is_whitespace(),
        WordKind::Alnum => c.is_alphanumeric(),
    }
}

fn is_border(c: char) -> bool {
    matches!(c, '│' | '┃' | '║' | '┤' | '╡' | '╢' | '╣' | '┐' | '┘')
}

/// End column of contiguous shell autosuggestion text starting at `start_col`
/// on `row` (at most single spaces between words, stopping before 2+ blanks,
/// box-drawing borders, or non-narrow cells).
pub(super) fn ghost_span_end(frame: &Frame, start_col: u16, row: u16) -> Option<u16> {
    if !has_ghost_start(frame, start_col, row) {
        return None;
    }
    let mut last = start_col;
    let mut blanks = 0u16;
    for col in start_col..frame.size.0 {
        let Some(text) = super::guess::cell(frame, col, row) else { break };
        if text.is_empty() {
            blanks += 1;
            if blanks >= 2 {
                break;
            }
        } else if single_char(text).is_some_and(is_border) {
            break;
        } else {
            blanks = 0;
            last = col + 1;
        }
    }
    (last > start_col).then_some(last)
}

fn has_ghost_start(frame: &Frame, start_col: u16, row: u16) -> bool {
    let Some(first) = super::guess::cell(frame, start_col, row) else { return false };
    if !first.is_empty() {
        return !single_char(first).is_some_and(is_border);
    }
    // Leading space of a suggestion (e.g. `" hello"` after `"echo"`): require a
    // real token immediately after, never a lone `|` border followed by blanks.
    let Some(next) = super::guess::cell(frame, start_col + 1, row) else { return false };
    let lone_pipe = next == "|"
        && super::guess::cell(frame, start_col + 2, row) == Some("")
        && super::guess::cell(frame, start_col + 3, row) == Some("");
    !next.is_empty() && !single_char(next).is_some_and(is_border) && !lone_pipe
}
