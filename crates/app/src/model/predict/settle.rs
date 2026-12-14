//! Settling pending guesses against an updated [`Frame`], including confirming
//! bursts, dropping closing or consumed-undrawn guesses, and expiring stale ones.

use super::super::render::Frame;
use super::Predictor;
use super::guess::{self, Guess, Kind, Verdict};
use std::time::Instant;

enum Settle {
    Ok(bool),
    Miss { lock: bool },
}

impl Predictor {
    /// Check guesses against `frame` (`changed`: something in `frame` changed)
    /// at `now`. Returns whether what is drawn changed.
    pub fn check(&mut self, frame: &Frame, may: bool, changed: bool, now: Instant) -> bool {
        self.unlock_if_advanced(changed);
        if self.guesses.is_empty() {
            return false;
        }
        if !may {
            return self.reset();
        }
        let Some(cursor) = frame.cursor.position else { return false };
        if frame.held {
            return false;
        }
        let mut drew = match self.settle(frame, cursor) {
            Settle::Ok(drew) => drew,
            Settle::Miss { lock } => return self.miss(lock),
        };
        self.drop_consumed_undrawn(frame, changed);
        drew |= self.drop_closed(changed);
        drew |= self.expire(now);
        if drew {
            self.generation += 1;
        }
        drew
    }

    /// If terminal output visibly changed cells elsewhere on screen while an
    /// undrawn burst's front key still didn't echo at its cell (e.g. pressing
    /// `i` in vim prints `-- INSERT --` on the status bar), drop the undrawn
    /// burst quietly so subsequent typing starts cleanly at the real cursor.
    fn drop_consumed_undrawn(&mut self, frame: &Frame, changed: bool) {
        if changed
            && frame.changed_rows > 0
            && !self.shows()
            && !self.guesses.is_empty()
            && !self.guesses.iter().any(|g| g.closing)
        {
            self.advance_burst();
            self.guesses.clear();
        }
    }

    fn unlock_if_advanced(&mut self, changed: bool) {
        if self.locked_until_advance && self.waiting_for_frame && changed {
            self.locked_until_advance = false;
            self.waiting_for_frame = false;
        }
    }

    fn drop_closed(&mut self, changed: bool) -> bool {
        if !changed || !self.guesses.iter().any(|g| g.closing) {
            return false;
        }
        let drew = self.guesses.iter().any(|g| g.closing && self.is_drawn(g));
        self.guesses.retain(|g| !g.closing);
        drew
    }

    /// Settle guesses oldest-first against `frame` at `cursor`.
    fn settle(&mut self, frame: &Frame, cursor: (u16, u16)) -> Settle {
        let mut drew = false;
        let cols = frame.size.0.max(1);
        while let Some(g) = self.guesses.front().copied() {
            match g.verdict(frame, cursor) {
                Verdict::Confirmed => drew |= self.confirm_front(g, cols),
                Verdict::Pending if self.pending_overtaken(g, frame, cursor) => drew |= self.confirm_front(g, cols),
                Verdict::Pending => break,
                Verdict::Wrong | Verdict::WrongChar if g.closing => {
                    drew |= self.is_drawn(&g);
                    self.guesses.pop_front();
                }
                Verdict::WrongChar => return Settle::Miss { lock: true },
                Verdict::Wrong => return Settle::Miss { lock: false },
            }
        }
        Settle::Ok(drew)
    }

    /// A leading `Erase` (whose cell is blank) or `Move` (whose starting cursor
    /// has already been left) is confirmed when a later guess proves the remote
    /// coalesced past it: either a later edit already confirmed, or (for a
    /// `Move`) a later `Move` landed at the exact reported cursor.
    fn pending_overtaken(&self, g: Guess, frame: &Frame, cursor: (u16, u16)) -> bool {
        match g.kind {
            Kind::Erase(_)
                if guess::cell(frame, g.col, g.row) == Some("")
                    || cursor.1 < g.row
                    || (cursor.1 == g.row && cursor.0 <= g.col) =>
            {
                self.later_edit_confirmed(frame, cursor)
            }
            Kind::Move(mv) if cursor != (mv.from_col, g.row) => {
                self.later_edit_confirmed(frame, cursor) || self.later_move_landed(cursor)
            }
            _ => false,
        }
    }

    fn later_edit_confirmed(&self, frame: &Frame, cursor: (u16, u16)) -> bool {
        self.guesses.iter().skip(1).any(|later| {
            !matches!(later.kind, Kind::Erase(_) | Kind::Move(_)) && later.verdict(frame, cursor) == Verdict::Confirmed
        })
    }

    fn later_move_landed(&self, cursor: (u16, u16)) -> bool {
        self.guesses.iter().skip(1).any(|later| match later.kind {
            Kind::Move(mv) => cursor == (mv.to_col, mv.to_row),
            _ => false,
        })
    }

    fn confirm_front(&mut self, g: Guess, cols: u16) -> bool {
        let mut drew = self.is_drawn(&g);
        self.guesses.pop_front();
        if !g.closing && g.confirms_burst() {
            if g.burst > self.drawn_through {
                self.drawn_through = g.burst;
                drew |= self.shows();
            }
            self.confirmed += 1;
        }
        if !g.closing && self.guesses.is_empty() {
            self.last_confirmed_cursor = Some(g.next(cols));
        }
        drew
    }

    /// Drop guesses not echoed within [`GIVE_UP`](super::GIVE_UP) at `now`.
    pub fn expire(&mut self, now: Instant) -> bool {
        let late = |g: &Guess| now.saturating_duration_since(g.at) >= super::GIVE_UP;
        if self.guesses.iter().any(|g| late(g) && !matches!(g.kind, Kind::Erase(_)) && !g.closing) {
            return self.miss(false);
        }
        let before = self.guesses.len();
        let shown = self.guesses.iter().filter(|g| late(g)).any(|g| self.is_drawn(g));
        self.guesses.retain(|g| !late(g));
        let changed = self.guesses.len() != before && shown;
        if changed {
            self.generation += 1;
        }
        changed
    }
}
