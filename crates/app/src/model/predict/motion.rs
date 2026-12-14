//! Cursor-motion guess placement (`Left`, `Right`, `WordLeft`, `WordRight`,
//! `LineStart`, `LineEnd`), including wrapping across continuation rows.

use super::Predictor;
use super::guess::{Kind, MoveSpan, cell};
use super::key::WordKind;
use super::placement::{EditCtx, Placed};

impl Predictor {
    pub(super) fn place_motion_key(&self, key: super::key::Key, ctx: &EditCtx<'_>) -> Placed {
        use super::key::Key;
        match key {
            Key::Left => self.place_left(ctx),
            Key::Right => self.place_right(ctx),
            Key::WordLeft => self.place_word_left(ctx),
            Key::WordRight => self.place_word_right(ctx),
            Key::LineStart => self.place_line_start(ctx),
            Key::LineEnd => self.place_line_end(ctx),
            _ => Placed::Close,
        }
    }

    fn place_left(&self, ctx: &EditCtx<'_>) -> Placed {
        let pos = ctx.pos;
        if pos.col == 0 {
            return self.place_wrapped_left(ctx);
        }
        if self.row_origin(pos.row).is_some_and(|o| pos.col <= o) {
            return if self.burst_confirmed() { Placed::NoOp } else { Placed::Close };
        }
        let target = pos.col - 1;
        let inside_known_line = self.row_origin(pos.row).is_some_and(|o| target >= o);
        if !inside_known_line && (self.guessed_at(target, pos.row) || ctx.line.char_at(target).is_none()) {
            return Placed::Close;
        }
        Placed::One(self.guess_at(
            Kind::Move(MoveSpan { from_col: pos.col, to_col: target, to_row: pos.row }),
            pos,
            ctx.now,
        ))
    }

    fn place_wrapped_left(&self, ctx: &EditCtx<'_>) -> Placed {
        let pos = ctx.pos;
        if self.is_continuation_row(pos.row) && ctx.frame.size.0 > 0 {
            let to_col = ctx.frame.size.0 - 1;
            return Placed::One(self.guess_at(
                Kind::Move(MoveSpan { from_col: 0, to_col, to_row: pos.row - 1 }),
                pos,
                ctx.now,
            ));
        }
        if self.burst_confirmed() { Placed::NoOp } else { Placed::Close }
    }

    fn place_right(&self, ctx: &EditCtx<'_>) -> Placed {
        let pos = ctx.pos;
        if pos.col + 1 >= ctx.frame.size.0 {
            return self.place_wrapped_right(ctx);
        }
        if self.has_frontier_ghost(ctx) {
            return Placed::Close;
        }
        let tail_end = self.editable_tail_end(ctx);
        if pos.col >= tail_end {
            return if self.burst_confirmed() { Placed::NoOp } else { Placed::Close };
        }
        if !self.burst_confirmed() && (self.guessed_at(pos.col, pos.row) || ctx.line.char_at(pos.col).is_none()) {
            return Placed::Close;
        }
        Placed::One(self.guess_at(
            Kind::Move(MoveSpan { from_col: pos.col, to_col: pos.col + 1, to_row: pos.row }),
            pos,
            ctx.now,
        ))
    }

    fn place_wrapped_right(&self, ctx: &EditCtx<'_>) -> Placed {
        let pos = ctx.pos;
        let next_row = pos.row + 1;
        let has_next = self.burst_confirmed()
            && next_row < ctx.frame.size.1
            && self.is_continuation_row(next_row)
            && cell(ctx.frame, 0, next_row).is_some_and(|t| !t.is_empty());
        if has_next {
            return Placed::One(self.guess_at(
                Kind::Move(MoveSpan { from_col: pos.col, to_col: 0, to_row: next_row }),
                pos,
                ctx.now,
            ));
        }
        if self.burst_confirmed() { Placed::NoOp } else { Placed::Close }
    }

    fn place_word_left(&self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let Some(origin) = self.row_origin(ctx.pos.row) else { return Placed::Close };
        let to = ctx.line.word_left(origin, ctx.pos.col, WordKind::Alnum);
        if to >= ctx.pos.col {
            return Placed::NoOp;
        }
        Placed::One(self.guess_at(
            Kind::Move(MoveSpan { from_col: ctx.pos.col, to_col: to, to_row: ctx.pos.row }),
            ctx.pos,
            ctx.now,
        ))
    }

    fn place_word_right(&self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() || self.has_frontier_ghost(ctx) {
            return Placed::Close;
        }
        let tail_end = self.editable_tail_end(ctx);
        let to = ctx.line.word_right(ctx.pos.col, tail_end);
        if to <= ctx.pos.col {
            return Placed::NoOp;
        }
        Placed::One(self.guess_at(
            Kind::Move(MoveSpan { from_col: ctx.pos.col, to_col: to, to_row: ctx.pos.row }),
            ctx.pos,
            ctx.now,
        ))
    }

    fn place_line_start(&self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() {
            return Placed::Close;
        }
        let Some(origin) = self.safe_line_start(ctx.frame, ctx.pos.row) else { return Placed::Close };
        if origin >= ctx.pos.col {
            return Placed::NoOp;
        }
        Placed::One(self.guess_at(
            Kind::Move(MoveSpan { from_col: ctx.pos.col, to_col: origin, to_row: ctx.pos.row }),
            ctx.pos,
            ctx.now,
        ))
    }

    fn place_line_end(&self, ctx: &EditCtx<'_>) -> Placed {
        if !self.burst_confirmed() || self.has_frontier_ghost(ctx) {
            return Placed::Close;
        }
        let tail_end = self.editable_tail_end(ctx);
        if tail_end <= ctx.pos.col {
            return Placed::NoOp;
        }
        Placed::One(self.guess_at(
            Kind::Move(MoveSpan { from_col: ctx.pos.col, to_col: tail_end, to_row: ctx.pos.row }),
            ctx.pos,
            ctx.now,
        ))
    }

    /// Column of the true start of editable text on `row`: authoritative from
    /// OSC 133 `B` if present, else `burst_origin` only if the cell immediately
    /// before it is blank (avoiding recalled history lines where text precedes
    /// `burst_origin`).
    pub(super) fn safe_line_start(&self, frame: &super::super::render::Frame, row: u16) -> Option<u16> {
        if let Some((col, r)) = self.prompt.origin()
            && r == row
        {
            return Some(col);
        }
        let (col, r) = self.burst_origin?;
        if r != row {
            return None;
        }
        if col == 0 || cell(frame, col - 1, row) == Some("") { Some(col) } else { None }
    }
}
