//! Local echo prediction: a typed character or editing action drawn in its
//! pane before the program's echo arrives, where that is safe, then confirmed
//! by the echo or dropped.
//!
//! Prediction is strictly a local overlay: nothing extra is sent on the wire
//! and the pane's `yori_vt::Screen` is never mutated. Guesses are grouped into
//! bursts ([`Burst`]):
//! - Under `InputMode::NoEcho` (canonical mode with echo off, e.g. passwords),
//!   nothing is ever predicted.
//! - At an OSC 133 `B` shell prompt on the primary screen, a new burst draws
//!   from the very first character (0 RTT wait) and disarms immediately on
//!   `Enter`, `Esc`, `Ctrl-C`, or any non-predicted key (before the remote
//!   program can prompt for a password).
//! - Everywhere else (bare shells, coding-agent TUIs, `vim` insert mode), a
//!   burst starts undrawn and draws as soon as one key is confirmed by its
//!   echo, including keys already typed before that echo.
//!
//! Safety invariants:
//! - Any character mismatch (`WrongChar`, e.g. `*` at a password prompt) locks
//!   guessing until a non-predicted key is typed and the frame moves on.
//! - When all guesses are settled, a new key continues a drawn burst only if
//!   the cursor is still where the last confirmed guess left it.

use super::render::Frame;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

mod guess;
mod key;
mod line;
mod motion;
mod overlay;
mod placement;
mod prompt;
mod settle;

use guess::{Burst, Guess, Kind};
pub use key::{Key, WordKind};
use line::VirtualLine;
pub use overlay::{Cell, Overlay};
use placement::Placed;
pub use prompt::PromptTracker;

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
    /// Streaming OSC 133 prompt tracker from raw PTY output.
    prompt: PromptTracker,
    /// Coding agent reported `Idle` or `Done` (sitting at its input prompt).
    agent_prompt: bool,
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
    /// Furthest `(col, row)` reached by real typed/edited text in the active
    /// burst. Text on screen at or past this frontier is treated as shell
    /// autosuggestion ghost text rather than real mid-line text.
    typed_end: Option<(u16, u16)>,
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
            prompt: PromptTracker::default(),
            agent_prompt: false,
            burst: Burst(1),
            drawn_through: Burst(0),
            locked_until_advance: false,
            waiting_for_frame: false,
            last_confirmed_cursor: None,
            burst_origin: None,
            typed_end: None,
            generation: 0,
            drawn: false,
            rollbacks: 0,
            confirmed: 0,
        }
    }
}

impl Predictor {
    /// Scan raw PTY output bytes for OSC 133 semantic prompt marks.
    pub fn feed_output(&mut self, bytes: &[u8]) {
        self.prompt.feed(bytes);
    }

    /// Whether the shell is currently parked at an OSC 133 `B` prompt.
    pub fn at_shell_prompt(&self) -> bool {
        self.prompt.is_ready()
    }

    /// Update whether a coding agent in this pane is currently idle at its prompt.
    pub fn set_agent_prompt(&mut self, ready: bool) {
        self.agent_prompt = ready;
    }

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
        self.prompt.reset();
        self.agent_prompt = false;
        self.locked_until_advance = false;
        self.waiting_for_frame = false;
        self.clear()
    }

    pub(super) fn burst_confirmed(&self) -> bool {
        self.burst <= self.drawn_through
    }

    fn is_drawn(&self, g: &Guess) -> bool {
        g.burst <= self.drawn_through
    }

    fn advance_burst(&mut self) {
        self.burst = self.burst.next();
        self.last_confirmed_cursor = None;
        self.burst_origin = None;
        self.typed_end = None;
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
    /// guess was actually drawn, drop all guesses, disarm prompt prediction if
    /// a drawn guess missed, and optionally lock until a non-predicted key + frame change.
    fn miss(&mut self, lock: bool) -> bool {
        let shown = self.shows();
        if shown {
            self.rollbacks += 1;
            self.prompt.disarm();
            self.agent_prompt = false;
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
        self.sync_prompt(frame);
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
        self.promote_if_ready(key, frame);
        let placed = self.place_key(key, frame, now);
        self.apply_placed(placed, frame.size.0)
    }

    fn promote_if_ready(&mut self, key: Key, frame: &Frame) {
        if self.burst_confirmed() {
            return;
        }
        let shell_ready = !matches!(key, Key::Other) && self.prompt.is_ready() && !frame.alt_screen;
        let agent_ready = self.agent_prompt && matches!(key, Key::Char(c) if c.is_alphanumeric() || c == ' ');
        if shell_ready || agent_ready {
            self.drawn_through = self.burst;
        }
    }

    fn sync_prompt(&mut self, frame: &Frame) {
        self.prompt.capture_origin(frame.cursor.position, frame.alt_screen);
        if let (Some((_, prow)), Some((_, crow))) = (self.prompt.origin(), frame.cursor.position)
            && self.guesses.is_empty()
            && (crow < prow || crow > prow.saturating_add(placement::MAX_WRAP_ROWS))
        {
            self.prompt.disarm();
        }
    }

    /// If all guesses are settled and the program moved the cursor away from
    /// where our last confirmed guess left it, start a new unconfirmed burst.
    fn check_cursor_continuity(&mut self, frame: &Frame) {
        if !self.guesses.is_empty() || !self.burst_confirmed() {
            return;
        }
        if frame.cursor.position != self.last_confirmed_cursor && !self.at_pending_wrap(frame) {
            self.advance_burst();
        }
    }

    /// True when the terminal is in VT100 pending-wrap at `(cols - 1, row)`
    /// right after our last confirmed guess wrapped to `(0, row + 1)`.
    pub(super) fn at_pending_wrap(&self, frame: &Frame) -> bool {
        let Some((c, r)) = frame.cursor.position else { return false };
        frame.size.0 > 0 && c + 1 == frame.size.0 && self.last_confirmed_cursor == Some((0, r + 1))
    }

    fn apply_placed(&mut self, placed: Placed, cols: u16) -> bool {
        match placed {
            Placed::One(g) => self.push_guesses(std::iter::once(g), cols),
            Placed::Many(list) => self.push_guesses(list, cols),
            Placed::NoOp => false,
            Placed::Close => {
                // Non-predicted key: close prior guesses, disarm prompt, start a new burst.
                self.advance_burst();
                self.prompt.disarm();
                self.agent_prompt = false;
                for g in &mut self.guesses {
                    g.closing = true;
                }
                false
            }
        }
    }

    fn push_guesses(&mut self, iter: impl IntoIterator<Item = Guess>, cols: u16) -> bool {
        let mut shown = false;
        for g in iter {
            if self.guesses.len() >= MAX_GUESSES {
                break;
            }
            shown |= self.is_drawn(&g);
            self.update_typed_end(&g, cols);
            self.guesses.push_back(g);
        }
        if shown {
            self.generation += 1;
            self.drawn = true;
        }
        shown
    }

    fn update_typed_end(&mut self, g: &Guess, cols: u16) {
        match g.kind {
            Kind::Char(_) => {
                let next = g.next(cols);
                if self.typed_end.is_none_or(|(ec, er)| (next.1, next.0) > (er, ec)) {
                    self.typed_end = Some(next);
                }
            }
            Kind::Insert { shift_end, .. } => {
                let next = (shift_end.saturating_add(1), g.row);
                if self.typed_end.is_none_or(|(ec, er)| (next.1, next.0) > (er, ec)) {
                    self.typed_end = Some(next);
                }
            }
            Kind::Erase(_) => self.typed_end = Some((g.col, g.row)),
            Kind::DeleteRange(span) => {
                let new_col = if span.wrapped_from_next_row {
                    span.start
                } else {
                    span.tail_end.saturating_sub(span.end.saturating_sub(span.start))
                };
                if span.wrapped_from_next_row || self.typed_end.is_none_or(|(_, er)| er == g.row) {
                    self.typed_end = Some((new_col, g.row));
                }
            }
            Kind::Move(_) => {}
        }
    }

    /// Next time guesses change with time alone (mark or give-up). `None` when idle.
    pub fn next_due(&self, now: Instant) -> Option<Instant> {
        let give_up = self.guesses.iter().map(|g| g.at + GIVE_UP).min();
        let mark =
            self.guesses.iter().filter(|g| self.is_drawn(g)).map(|g| g.at + MARK_AFTER).filter(|t| *t > now).min();
        give_up.into_iter().chain(mark).min()
    }

    /// What is drawn over `frame` now (deduplicated per cell via [`VirtualLine`]).
    pub fn overlay(&self, frame: &Frame) -> Overlay {
        let mut out = Overlay::default();
        let cols = frame.size.0.max(1);
        let mut rows: Vec<u16> = Vec::new();
        for g in self.guesses.iter().filter(|g| self.is_drawn(g)) {
            if !matches!(g.kind, Kind::Move(_)) && !rows.contains(&g.row) {
                rows.push(g.row);
            }
            out.cursor = Some(g.next(cols));
        }
        for row in rows {
            if let Some(line) = VirtualLine::of(frame, row, self.guesses.iter().filter(|g| self.is_drawn(g))) {
                line.emit_overlay(&mut out.cells);
            }
        }
        out
    }

    /// The characters drawn as predicted, in order (`state`'s `panes[].predicted`).
    pub fn text(&self) -> Option<String> {
        let mut text = String::new();
        for g in self.guesses.iter().filter(|g| self.is_drawn(g)) {
            match g.kind {
                Kind::Char(ch) | Kind::Insert { ch, .. } => text.push(ch),
                _ => {}
            }
        }
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests;
