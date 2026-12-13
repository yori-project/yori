//! Local echo prediction: a typed character drawn in its pane before the
//! program's echo arrives, where that is safe, then confirmed by the echo or
//! dropped.
//!
//! Prediction is strictly a local overlay: nothing extra is sent on the wire
//! and the pane's `yori_vt::Screen` is never mutated. Guesses are grouped into
//! bursts ([`Burst`]):
//! - Under `InputMode::NoEcho` (canonical mode with echo off, e.g. passwords),
//!   nothing is ever predicted.
//! - Otherwise, a burst starts undrawn and is drawn as soon as one of its keys
//!   is confirmed by its echo, including keys already typed before that echo.
//!
//! Safety invariants:
//! - Any miss (wrong guess or `GIVE_UP` timeout) locks guessing until a
//!   non-predicted key is typed and the frame moves on (defeating `*`-echoing
//!   password prompts). An undrawn miss goes quietly without counting a rollback.
//! - When all guesses are settled, a new key continues a drawn burst only if
//!   the cursor is still where the last confirmed guess left it (defeating a
//!   program that moves the cursor to a password prompt after one echoed key).

use super::render::Frame;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

mod guess;
mod key;
mod overlay;
mod placement;

use guess::{Burst, Guess, Kind, Verdict};
pub use key::Key;
pub use overlay::{Cell, Overlay};

/// A guess not confirmed this long after its key is marked with a 1 px muted
/// underline, so on a fast link nothing is ever underlined.
pub const MARK_AFTER: Duration = Duration::from_millis(30);
/// A guess not confirmed this long after its key is dropped.
pub const GIVE_UP: Duration = Duration::from_secs(2);
/// Maximum queued guesses kept for one pane.
pub const MAX_GUESSES: usize = 256;
/// Network round trip from which `local_echo = "remote"` predicts.
pub const REMOTE_RTT: Duration = Duration::from_millis(15);
/// Observed keypress-to-echo latency from which `local_echo = "remote"`
/// predicts, even on a low-RTT LAN when the remote machine is under load.
pub const REMOTE_ECHO_LATENCY: Duration = Duration::from_millis(15);

/// One pane's guesses.
#[derive(Debug)]
pub struct Predictor {
    guesses: VecDeque<Guess>,
    /// The burst new guesses join (starts at 1).
    burst: Burst,
    /// Latest burst confirmed to draw (0 before any). A guess is drawn iff
    /// `guess.burst <= drawn_through`.
    drawn_through: Burst,
    /// After a miss, stay quiet until a non-predicted key AND a screen change.
    locked_until_advance: bool,
    /// A non-predicted key was typed while locked; unlock on next frame change.
    waiting_for_frame: bool,
    /// Where the last confirmed guess left the cursor, when `guesses` became empty.
    last_confirmed_cursor: Option<(u16, u16)>,
    /// Starting `(col, row)` of the active burst (Backspace over confirmed
    /// characters never erases left of this column on the burst's row).
    burst_origin: Option<(u16, u16)>,
    /// Last seen viewport width, for cursor wrap in [`Predictor::overlay`].
    last_cols: u16,
    /// Changes whenever what is drawn changes (invalidates shaped row cache).
    generation: u64,
    /// A key drew a guess since [`Predictor::take_drawn`] was last called.
    drawn: bool,
    /// Wrong guesses in a drawn burst, since the pane was created.
    pub rollbacks: u64,
    /// Guesses confirmed by their echo, since the pane was created.
    pub confirmed: u64,
}

impl Default for Predictor {
    fn default() -> Self {
        Predictor {
            guesses: VecDeque::new(),
            burst: Burst(1),
            drawn_through: Burst(0),
            locked_until_advance: false,
            waiting_for_frame: false,
            last_confirmed_cursor: None,
            burst_origin: None,
            last_cols: 80,
            generation: 0,
            drawn: false,
            rollbacks: 0,
            confirmed: 0,
        }
    }
}

impl Predictor {
    /// Whether any guesses are pending confirmation (or the predictor is locked
    /// waiting for the frame to advance after a non-predicted key).
    pub fn is_active(&self) -> bool {
        !self.guesses.is_empty() || (self.locked_until_advance && self.waiting_for_frame)
    }

    /// Whether any guess is currently drawn.
    pub fn shows(&self) -> bool {
        self.guesses.iter().any(|g| self.is_drawn(g))
    }

    /// Changes whenever what is drawn changes.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Whether a key drew a guess since this was last called.
    pub fn take_drawn(&mut self) -> bool {
        std::mem::take(&mut self.drawn)
    }

    /// Drop every guess and start a fresh burst (pane stopped driving, screen
    /// redrawn/resized, alt-screen switched, machine not answering, `NoEcho`).
    pub fn reset(&mut self) -> bool {
        self.advance_burst();
        self.locked_until_advance = false;
        self.waiting_for_frame = false;
        self.clear()
    }

    fn is_drawn(&self, g: &Guess) -> bool {
        g.burst <= self.drawn_through
    }

    fn advance_burst(&mut self) {
        self.burst = self.burst.next();
        self.last_confirmed_cursor = None;
        self.burst_origin = None;
    }

    fn clear(&mut self) -> bool {
        let shown = self.shows();
        self.guesses.clear();
        if shown {
            self.generation += 1;
        }
        shown
    }

    /// Handle a miss (wrong guess or timeout): count a rollback only if any
    /// guess was actually drawn, drop all guesses, and optionally lock until a
    /// non-predicted key + frame change (used when a different character echoed
    /// at the cell, such as `*` at a password prompt).
    fn miss(&mut self, lock: bool) -> bool {
        let shown = self.shows();
        if shown {
            self.rollbacks += 1;
        }
        self.advance_burst();
        if lock {
            self.locked_until_advance = true;
            self.waiting_for_frame = false;
        }
        self.clear()
    }

    /// Key `key` was sent to the program at `now`, with `frame` up to date and
    /// `may` saying whether prediction is allowed. Returns whether drawn state changed.
    pub fn typed(&mut self, key: Key, frame: &Frame, may: bool, now: Instant) -> bool {
        if !may {
            return self.reset();
        }
        self.last_cols = frame.size.0.max(1);
        if self.locked_until_advance {
            if matches!(key, Key::Other) {
                self.waiting_for_frame = true;
            }
            return false;
        }
        // After a key that guessed nothing, until the frame has moved on.
        if self.guesses.iter().any(|g| g.closing) {
            return false;
        }
        self.check_cursor_continuity(frame);
        let guess = self.make_guess(key, frame, now);
        self.keep(guess)
    }

    /// If all guesses are settled and the program moved the cursor away from
    /// where our last confirmed guess left it, start a new unconfirmed burst.
    fn check_cursor_continuity(&mut self, frame: &Frame) {
        if !self.guesses.is_empty() || self.burst > self.drawn_through {
            return;
        }
        if frame.cursor.position != self.last_confirmed_cursor {
            self.advance_burst();
        }
    }

    fn keep(&mut self, guess: Option<Guess>) -> bool {
        match guess {
            Some(g) if self.guesses.len() < MAX_GUESSES => {
                let shown = self.is_drawn(&g);
                self.guesses.push_back(g);
                if shown {
                    self.generation += 1;
                    self.drawn = true;
                }
                shown
            }
            _ => {
                // Non-predicted key: close prior guesses and start a new burst.
                self.advance_burst();
                for g in &mut self.guesses {
                    g.closing = true;
                }
                false
            }
        }
    }

    /// Check guesses against `frame` (`changed`: something in `frame` changed)
    /// at `now`. Returns whether what is drawn changed.
    pub fn check(&mut self, frame: &Frame, may: bool, changed: bool, now: Instant) -> bool {
        self.last_cols = frame.size.0.max(1);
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
        let Some(mut drew) = (match self.settle(frame, cursor) {
            Settle::Ok(drew) => Some(drew),
            Settle::Miss { lock } => return self.miss(lock),
        }) else {
            return false;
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

    /// Drop guesses not echoed within [`GIVE_UP`] at `now`.
    pub fn expire(&mut self, now: Instant) -> bool {
        let late = |g: &Guess| now.saturating_duration_since(g.at) >= GIVE_UP;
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

    /// Next time guesses change with time alone (mark or give-up). `None` when idle.
    pub fn next_due(&self, now: Instant) -> Option<Instant> {
        let give_up = self.guesses.iter().map(|g| g.at + GIVE_UP).min();
        let mark =
            self.guesses.iter().filter(|g| self.is_drawn(g)).map(|g| g.at + MARK_AFTER).filter(|t| *t > now).min();
        give_up.into_iter().chain(mark).min()
    }

    /// What is drawn over the frame now.
    pub fn overlay(&self) -> Overlay {
        let mut out = Overlay::default();
        let cols = self.last_cols.max(1);
        for g in self.guesses.iter().filter(|g| self.is_drawn(g)) {
            match g.kind {
                Kind::Char { ch, .. } => out.cells.push(Cell { col: g.col, row: g.row, text: Some(ch), at: g.at }),
                Kind::Erase(_) | Kind::EraseConfirmed(_) => {
                    out.cells.push(Cell { col: g.col, row: g.row, text: None, at: g.at });
                }
                Kind::Left | Kind::Right => {}
            }
            out.cursor = Some(g.next(cols));
        }
        out
    }

    /// The characters drawn as predicted, in order (`state`'s `panes[].predicted`).
    pub fn text(&self) -> Option<String> {
        let mut text = String::new();
        for g in self.guesses.iter().filter(|g| self.is_drawn(g)) {
            if let Kind::Char { ch, .. } = g.kind {
                text.push(ch);
            }
        }
        (!text.is_empty()).then_some(text)
    }
}

enum Settle {
    Ok(bool),
    Miss { lock: bool },
}

#[cfg(test)]
mod tests;
