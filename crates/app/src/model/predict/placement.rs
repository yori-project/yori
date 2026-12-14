//! Where each typed key places one or more guesses on the current [`Frame`]:
//! printable characters (append, faint autosuggestion, blank-line wrap, and
//! mid-line insert), Backspace/Delete (including backspacing across soft-wrap
//! boundaries), word & line deletion, and delegating cursor motion to `motion`.

use super::super::render::Frame;
use super::Predictor;
use super::guess::{DeleteSpan, Guess, Kind, cell, single_char};
use super::key::{Key, WordKind};
use super::line::{VirtualLine, ghost_span_end};
use std::time::Instant;

/// Maximum wrapped continuation rows below the burst/prompt origin treated as
/// part of the same editable line.
pub(super) const MAX_WRAP_ROWS: u16 = 8;

#[derive(Clone, Copy)]
pub(super) struct Pos {
    pub(super) col: u16,
    pub(super) row: u16,
}

pub(super) struct EditCtx<'a> {
    pub(super) frame: &'a Frame,
    pub(super) line: &'a VirtualLine,
    pub(super) pos: Pos,
    pub(super) now: Instant,
}

pub(super) enum Placed {
    One(Guess),
    Many(Vec<Guess>),
    /// Recognized editing/navigation key at a boundary where it does nothing:
    /// keep the current burst alive without closing guesses.
    NoOp,
    /// Unpredicted key or unsafe location: close prior guesses and start fresh.
    Close,
}

impl Predictor {
    /// Where the next guess goes: after the last one, else at `frame`'s cursor
    /// (accounting for VT100 pending-wrap at column `cols - 1`).
    fn place(&self, frame: &Frame) -> Option<Pos> {
        let (col, row) = match self.guesses.back() {
            Some(g) => g.next(frame.size.0),
            None if frame.cursor.on_wide_tail => return None,
            None if self.at_pending_wrap(frame) => self.last_confirmed_cursor?,
            None => frame.cursor.position?,
        };
        Some(Pos { col, row })
    }

    pub(super) fn place_key(&mut self, key: Key, frame: &Frame, now: Instant) -> Placed {
        let Some(pos) = self.place(frame) else { return Placed::Close };
        if matches!(key, Key::Other) {
            return Placed::Close;
        }
        if matches!(key, Key::Backspace)
            && let Some(g @ Guess { kind: Kind::Char(ch), .. }) = self.guesses.back().copied()
        {
            self.guesses.pop_back();
            return Placed::One(Guess { kind: Kind::Erase(ch), at: now, ..g });
        }
        let Some(line) = VirtualLine::of(frame, pos.row, self.guesses.iter()) else { return Placed::Close };
        let ctx = EditCtx { frame, line: &line, pos, now };
        self.dispatch_key(key, &ctx)
    }

    fn dispatch_key(&mut self, key: Key, ctx: &EditCtx<'_>) -> Placed {
        match key {
            Key::Char(ch) => self.place_char(ch, ctx),
            Key::Backspace => self.place_backspace(ctx),
            Key::Delete => self.place_forward_delete(ctx),
            Key::DeleteWord(kind) => self.place_delete_word(kind, ctx),
            Key::DeleteToLineStart => self.place_delete_to_start(ctx),
            Key::DeleteToLineEnd => self.place_delete_to_end(ctx),
            other => self.place_motion_key(other, ctx),
        }
    }

    fn place_char(&mut self, ch: char, ctx: &EditCtx<'_>) -> Placed {
        let (cols, rows) = ctx.frame.size;
        let pos = ctx.pos;
        if pos.col >= cols || pos.row >= rows || self.guesses.back().is_some_and(|g| g.kind == Kind::Erase(ch)) {
            return Placed::Close;
        }
        if self.can_append_char(ctx) {
            self.record_origin(pos);
            return Placed::One(self.guess_at(Kind::Char(ch), pos, ctx.now));
        }
        if ctx.line.is_open(pos.col) {
            return Placed::Close;
        }
        self.place_mid_line_insert(ch, ctx)
    }

    fn can_append_char(&self, ctx: &EditCtx<'_>) -> bool {
        let pos = ctx.pos;
        if ctx.line.is_faint(pos.col) && !self.guessed_at(pos.col, pos.row) {
            return true;
        }
        if self.overwrites_frontier_ghost(ctx) {
            return pos.col + 1 < ctx.frame.size.0 || has_wrap_room(ctx.frame, pos);
        }
        ctx.line.is_open(pos.col) && has_room_after(ctx.line, ctx.frame, pos)
    }

    fn place_mid_line_insert(&mut self, ch: char, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let pos = ctx.pos;
        let Some(was) = ctx.line.char_at(pos.col) else { return Placed::Close };
        let tail_end = self.editable_tail_end(ctx);
        if tail_end <= pos.col || !self.can_shift_into(ctx, tail_end) {
            return Placed::Close;
        }
        self.record_origin(pos);
        Placed::One(self.guess_at(Kind::Insert { ch, was, shift_end: tail_end }, pos, ctx.now))
    }

    fn place_backspace(&mut self, ctx: &EditCtx<'_>) -> Placed {
        if ctx.pos.col == 0 && self.is_continuation_row(ctx.pos.row) {
            return self.place_wrapped_backspace(ctx);
        }
        let Some(origin) = self.row_origin(ctx.pos.row) else { return Placed::Close };
        if ctx.pos.col <= origin {
            return if self.burst_confirmed() { Placed::NoOp } else { Placed::Close };
        }
        let tail_end = self.editable_tail_end(ctx).max(ctx.pos.col);
        self.delete_backward_span(ctx, ctx.pos.col - 1, tail_end)
    }

    fn place_wrapped_backspace(&self, ctx: &EditCtx<'_>) -> Placed {
        let cols = ctx.frame.size.0;
        if cols == 0 || ctx.line.tail_end_from(0) != 0 {
            return Placed::Close;
        }
        let prev_row = ctx.pos.row - 1;
        let last_col = cols - 1;
        if self.has_unconfirmed_edit_in(prev_row, last_col, cols) {
            return Placed::Close;
        }
        let Some(was) = frame_char_or_space(ctx.frame, last_col, prev_row) else { return Placed::Close };
        let span = DeleteSpan {
            start: last_col,
            end: cols,
            tail_end: cols,
            start_was: was,
            tail_was: was,
            cursor_before: cols,
            wrapped_from_next_row: true,
        };
        Placed::One(self.guess_at(Kind::DeleteRange(span), Pos { col: last_col, row: prev_row }, ctx.now))
    }

    fn place_forward_delete(&self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let tail_end = self.editable_tail_end(ctx);
        if ctx.pos.col >= tail_end {
            return Placed::NoOp;
        }
        self.make_forward_delete(ctx, ctx.pos.col + 1, tail_end)
    }

    fn place_delete_word(&mut self, kind: WordKind, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let Some(origin) = self.row_origin(ctx.pos.row) else { return Placed::Close };
        if ctx.pos.col <= origin {
            return Placed::NoOp;
        }
        let start = ctx.line.word_left(origin, ctx.pos.col, kind);
        if start >= ctx.pos.col {
            return Placed::NoOp;
        }
        let tail_end = self.editable_tail_end(ctx).max(ctx.pos.col);
        self.delete_backward_span(ctx, start, tail_end)
    }

    fn place_delete_to_start(&mut self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let Some(origin) = self.safe_line_start(ctx.frame, ctx.pos.row) else { return Placed::Close };
        if ctx.pos.col <= origin {
            return Placed::NoOp;
        }
        let tail_end = self.editable_tail_end(ctx).max(ctx.pos.col);
        self.delete_backward_span(ctx, origin, tail_end)
    }

    fn place_delete_to_end(&self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let tail_end = self.editable_tail_end(ctx);
        if ctx.pos.col >= tail_end {
            return Placed::NoOp;
        }
        self.make_forward_delete(ctx, tail_end, tail_end)
    }

    fn make_forward_delete(&self, ctx: &EditCtx<'_>, end: u16, tail_end: u16) -> Placed {
        if self.has_unconfirmed_edit_in(ctx.pos.row, ctx.pos.col, tail_end) {
            return Placed::Close;
        }
        let Some(tail_was) = ctx.line.char_at(tail_end - 1) else { return Placed::Close };
        let start_was = frame_char_or_space(ctx.frame, ctx.pos.col, ctx.pos.row).unwrap_or(' ');
        let span = DeleteSpan {
            start: ctx.pos.col,
            end,
            tail_end,
            start_was,
            tail_was,
            cursor_before: ctx.pos.col,
            wrapped_from_next_row: false,
        };
        Placed::One(self.guess_at(Kind::DeleteRange(span), ctx.pos, ctx.now))
    }

    fn delete_backward_span(&mut self, ctx: &EditCtx<'_>, start: u16, tail_end: u16) -> Placed {
        let (mut out, cur_end) = self.pop_unconfirmed_tail(ctx, start, tail_end);
        if cur_end == start {
            return Placed::Many(out);
        }
        let eff_tail = if tail_end == ctx.pos.col { cur_end } else { tail_end };
        if self.has_unconfirmed_edit_in(ctx.pos.row, start, eff_tail) {
            self.restore_erased(out);
            return Placed::Close;
        }
        let Some(start_was) = frame_char_or_space(ctx.frame, start, ctx.pos.row) else {
            self.restore_erased(out);
            return Placed::Close;
        };
        let Some(tail_was) =
            ctx.line.char_at(eff_tail - 1).or_else(|| frame_char_or_space(ctx.frame, eff_tail - 1, ctx.pos.row))
        else {
            self.restore_erased(out);
            return Placed::Close;
        };
        let span = DeleteSpan {
            start,
            end: cur_end,
            tail_end: eff_tail,
            start_was,
            tail_was,
            cursor_before: cur_end,
            wrapped_from_next_row: false,
        };
        out.push(self.guess_at(Kind::DeleteRange(span), Pos { col: start, row: ctx.pos.row }, ctx.now));
        Placed::Many(out)
    }

    fn pop_unconfirmed_tail(&mut self, ctx: &EditCtx<'_>, start: u16, tail_end: u16) -> (Vec<Guess>, u16) {
        let mut out = Vec::new();
        let mut cur_end = ctx.pos.col;
        if tail_end != ctx.pos.col {
            return (out, cur_end);
        }
        while let Some(g @ Guess { kind: Kind::Char(ch), .. }) = self.guesses.back().copied() {
            if g.row == ctx.pos.row && g.col >= start && g.col + 1 == cur_end {
                self.guesses.pop_back();
                out.push(Guess { kind: Kind::Erase(ch), at: ctx.now, ..g });
                cur_end = g.col;
            } else {
                break;
            }
        }
        (out, cur_end)
    }

    fn restore_erased(&mut self, erased: Vec<Guess>) {
        for g in erased.into_iter().rev() {
            if let Kind::Erase(ch) = g.kind {
                self.guesses.push_back(Guess { kind: Kind::Char(ch), ..g });
            }
        }
    }

    pub(super) fn at_frontier(&self, pos: Pos) -> bool {
        self.typed_end.is_some_and(|(ec, er)| pos.row > er || (pos.row == er && pos.col >= ec))
    }

    pub(super) fn editable_tail_end(&self, ctx: &EditCtx<'_>) -> u16 {
        if self.at_frontier(ctx.pos) {
            return ctx.pos.col;
        }
        let raw = ctx.line.tail_end_from(ctx.pos.col);
        match self.typed_end {
            Some((ec, er)) if er == ctx.pos.row => raw.min(ec).max(ctx.pos.col),
            _ => raw,
        }
    }

    pub(super) fn has_frontier_ghost(&self, ctx: &EditCtx<'_>) -> bool {
        self.at_frontier(ctx.pos)
            && (ctx.line.is_faint(ctx.pos.col)
                || self.frontier_ghost_end(ctx.frame, ctx.pos.row).is_some_and(|end| ctx.pos.col < end))
    }

    fn overwrites_frontier_ghost(&self, ctx: &EditCtx<'_>) -> bool {
        self.at_frontier(ctx.pos)
            && ctx.line.is_narrow(ctx.pos.col)
            && self.frontier_ghost_end(ctx.frame, ctx.pos.row).is_some_and(|end| ctx.pos.col < end)
    }

    fn frontier_ghost_end(&self, frame: &Frame, row: u16) -> Option<u16> {
        let (fc, fr) = frame.cursor.position?;
        (fr == row).then(|| ghost_span_end(frame, fc, row)).flatten()
    }

    fn can_shift_into(&self, ctx: &EditCtx<'_>, tail_end: u16) -> bool {
        tail_end + 1 < ctx.line.cols()
            && ((ctx.line.is_open(tail_end) && ctx.line.is_open(tail_end + 1))
                || (self.typed_end == Some((tail_end, ctx.pos.row))
                    && ghost_span_end(ctx.frame, tail_end, ctx.pos.row).is_some()))
    }

    fn record_origin(&mut self, pos: Pos) {
        if self.burst_origin.is_none() {
            self.burst_origin = Some((pos.col, pos.row));
        }
    }

    pub(super) fn row_origin(&self, row: u16) -> Option<u16> {
        let (col, origin_row) = self.prompt.origin().or(self.burst_origin)?;
        if row == origin_row {
            Some(col)
        } else if row > origin_row && row <= origin_row.saturating_add(MAX_WRAP_ROWS) {
            Some(0)
        } else {
            None
        }
    }

    pub(super) fn is_continuation_row(&self, row: u16) -> bool {
        let Some((_, origin_row)) = self.prompt.origin().or(self.burst_origin) else { return false };
        row > origin_row && row <= origin_row.saturating_add(MAX_WRAP_ROWS)
    }

    pub(super) fn guess_at(&self, kind: Kind, pos: Pos, at: Instant) -> Guess {
        Guess { kind, col: pos.col, row: pos.row, at, burst: self.burst, closing: false }
    }

    pub(super) fn guessed_at(&self, col: u16, row: u16) -> bool {
        self.guesses.iter().any(|g| g.row == row && g.col == col && !matches!(g.kind, Kind::Move(_)))
    }

    fn has_unconfirmed_edit_in(&self, row: u16, start: u16, end: u16) -> bool {
        self.guesses.iter().any(|g| match g.kind {
            Kind::Char(_) | Kind::Insert { .. } => g.row == row && g.col >= start && g.col < end,
            _ => false,
        })
    }
}

fn has_room_after(line: &VirtualLine, frame: &Frame, pos: Pos) -> bool {
    if pos.col + 1 < frame.size.0 {
        return line.is_open(pos.col + 1);
    }
    has_wrap_room(frame, pos)
}

fn has_wrap_room(frame: &Frame, pos: Pos) -> bool {
    let (cols, rows) = frame.size;
    pos.row + 1 < rows
        && cell(frame, 0, pos.row + 1) == Some("")
        && (cols < 2 || cell(frame, 1, pos.row + 1) == Some(""))
}

fn frame_char_or_space(frame: &Frame, col: u16, row: u16) -> Option<char> {
    let text = cell(frame, col, row)?;
    if text.is_empty() { Some(' ') } else { single_char(text) }
}
