//! Local echo prediction: a typed
//! character drawn in its pane before the program's echo of it arrives,
//! where that's safe, then confirmed by the echo or dropped.
//!
//! It is only a drawing aid of this pane's: nothing here is sent anywhere,
//! the keys go to the program exactly as they would without it, and the
//! pane's screen (the daemon's copy, as fed) is never changed. A
//! [`Predictor`] keeps the guesses made from the keys typed, in order, each
//! where the program would echo it; each time the pane's [`Frame`] changes
//! they are checked against it ([`Predictor::check`]): one the frame shows
//! is confirmed, one it can't show any more is wrong, and a wrong one drops
//! every guess (a rollback: the pane then shows only what the program
//! drew).
//!
//! The rules (made exact): only printable characters, Backspace over
//! a predicted one, and the cursor moving right are guessed; any other key
//! (Enter, Tab, a control key, an arrow other than right, a paste) guesses
//! nothing. A character is guessed only at the end of what its row shows
//! (every cell from the cursor on blank, and not the row's last cell), so
//! a line editor inserting mid-line or wrapping is never guessed at; the
//! cursor moving right only over text. Guesses are drawn only once the
//! last [`ECHOES`] keys were each echoed exactly where they were typed;
//! any other key, a wrong guess or one not echoed within [`GIVE_UP`] start
//! that count again. Whether the pane may predict at all (driving, the
//! `local_echo` setting, the machine's round trip, not the alternate
//! screen, no mouse, no password, …) is the workspace's
//! (`Workspace::may_predict`).

use super::render::Frame;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

mod guess;
mod key;
mod overlay;

use guess::{Guess, Kind, Verdict, cell};
pub use key::Key;
pub use overlay::{Cell, Overlay};

/// How many keys in a row must have been echoed exactly where they were
/// typed before guesses are drawn.
pub const ECHOES: u8 = 4;
/// A guess not confirmed this long after its key is marked: a 1 px
/// underline in the theme's muted colour (as the owner answered), so on a fast
/// link nothing is ever marked.
pub const MARK_AFTER: Duration = Duration::from_millis(30);
/// A guess not confirmed this long after its key is wrong: every guess is
/// dropped (the program didn't echo it, or not where it was guessed).
pub const GIVE_UP: Duration = Duration::from_secs(2);
/// The most guesses a pane keeps; keys past it guess nothing.
pub const MAX_GUESSES: usize = 256;
/// The round trip from which `local_echo = "remote"` predicts on another
/// machine's terminals.
pub const REMOTE_RTT: Duration = Duration::from_millis(30);

/// One pane's guesses.
#[derive(Debug, Default)]
pub struct Predictor {
    guesses: VecDeque<Guess>,
    /// Keys in a row echoed exactly where they were typed (at most [`ECHOES`]).
    echoed: u8,
    /// Changes whenever what's drawn does (a cache of the predicted rows
    /// compares it).
    generation: u64,
    /// A guess was drawn since [`Predictor::take_drawn`] was last asked.
    drawn: bool,
    /// Every wrong guess (each drops every guess), since the pane was made.
    pub rollbacks: u64,
    /// Every guess its echo confirmed, since the pane was made.
    pub confirmed: u64,
}

impl Predictor {
    /// Whether it has any guesses: the pane checks them as output comes.
    pub fn is_active(&self) -> bool {
        !self.guesses.is_empty()
    }

    /// Whether any guess is drawn.
    pub fn shows(&self) -> bool {
        self.guesses.iter().any(|g| g.shown)
    }

    /// Changes whenever what's drawn does.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Whether a key drew a guess since this was last asked (the window
    /// draws it in the next frame, not waiting for its echo).
    pub fn take_drawn(&mut self) -> bool {
        std::mem::take(&mut self.drawn)
    }

    /// Drop every guess and count again from nothing: the pane can't
    /// predict now (it stopped driving, its screen was redrawn or resized,
    /// its machine isn't answering). Whether anything drawn changed.
    pub fn reset(&mut self) -> bool {
        self.echoed = 0;
        self.clear()
    }

    fn clear(&mut self) -> bool {
        let shown = self.shows();
        self.guesses.clear();
        if shown {
            self.generation += 1;
        }
        shown
    }

    /// A wrong guess: every guess goes, and the count starts again.
    fn rollback(&mut self) -> bool {
        self.rollbacks += 1;
        self.reset()
    }

    /// Where the next guess goes: after the last one, else at `frame`'s cursor.
    fn place(&self, frame: &Frame) -> Option<(u16, u16)> {
        match self.guesses.back() {
            Some(g) => Some(g.next()),
            None if frame.cursor.on_wide_tail => None,
            None => frame.cursor.position,
        }
    }

    /// The key `key` was sent to the program at `now`, with the pane
    /// showing `frame` (brought up to date first). `may` says whether the
    /// pane may predict now (`Workspace::may_predict`). Whether anything
    /// drawn changed.
    pub fn typed(&mut self, key: Key, frame: &Frame, may: bool, now: Instant) -> bool {
        if !may {
            return self.reset();
        }
        // After a key that guessed nothing, until the frame has moved on.
        if self.guesses.iter().any(|g| g.closing) {
            self.echoed = 0;
            return false;
        }
        let guess = self.guess(key, frame, now);
        self.keep(guess)
    }

    /// What `key`, typed at `now` with the pane showing `frame`, guesses,
    /// if anything: a Backspace over a drawn guess takes that one back.
    fn guess(&mut self, key: Key, frame: &Frame, now: Instant) -> Option<Guess> {
        let show = self.echoed >= ECHOES;
        let guess_at =
            |kind: Kind, (col, row): (u16, u16)| Guess { kind, col, row, at: now, shown: show, closing: false };
        match key {
            Key::Char(c) => self
                .place(frame)
                .filter(|&place| self.may_type(c, frame, place))
                .map(|place| guess_at(Kind::Char(c), place)),
            Key::Backspace => match self.guesses.back().copied() {
                Some(g @ Guess { kind: Kind::Char(c), shown: true, .. }) => {
                    self.guesses.pop_back();
                    Some(Guess { kind: Kind::Erase(c), at: now, ..g })
                }
                _ => None,
            },
            Key::Right => self
                .place(frame)
                .filter(|&place| self.may_move_over(frame, place))
                .map(|place| guess_at(Kind::Right, place)),
            Key::Other => None,
        }
    }

    /// Whether `c` may be guessed at `(col, row)` of `frame`: at the end of
    /// what its row shows, and not its last cell.
    fn may_type(&self, c: char, frame: &Frame, place: (u16, u16)) -> bool {
        let (col, row) = place;
        let cols = frame.size.0;
        col + 1 < cols
            // Typing the character a Backspace just took back,
            // where it was: the two echoes can't be told apart.
            && !self.guesses.back().is_some_and(|g| g.kind == Kind::Erase(c))
            && (col..cols).all(|x| cell(frame, x, row) == Some("") || self.guessed_at(x, row))
    }

    /// Whether the cursor moving right over `(col, row)` of `frame` may be
    /// guessed: only over text, and not onto the row's last cell.
    fn may_move_over(&self, frame: &Frame, place: (u16, u16)) -> bool {
        let (col, row) = place;
        let cols = frame.size.0;
        col + 1 < cols && !self.guessed_at(col, row) && cell(frame, col, row).is_some_and(|t| !t.is_empty())
    }

    /// Keep `guess`, if there is room for it: whether it is drawn. A key
    /// that guesses nothing closes the guesses before it.
    fn keep(&mut self, guess: Option<Guess>) -> bool {
        match guess {
            Some(g) if self.guesses.len() < MAX_GUESSES => {
                let shown = g.shown;
                self.guesses.push_back(g);
                if shown {
                    self.generation += 1;
                    self.drawn = true;
                }
                shown
            }
            _ => {
                // It guesses nothing; the guesses before it close.
                self.echoed = 0;
                for g in &mut self.guesses {
                    g.closing = true;
                }
                false
            }
        }
    }

    /// Whether a guess already covers cell `(col, row)`.
    fn guessed_at(&self, col: u16, row: u16) -> bool {
        self.guesses.iter().any(|g| g.row == row && g.col == col && matches!(g.kind, Kind::Char(_) | Kind::Erase(_)))
    }

    /// Check the guesses against `frame`, which has just been brought up to
    /// date (`changed`: something in it changed), at `now`. `may` says
    /// whether the pane may predict now. Whether anything drawn changed.
    pub fn check(&mut self, frame: &Frame, may: bool, changed: bool, now: Instant) -> bool {
        if self.guesses.is_empty() {
            return false;
        }
        if !may {
            return self.reset();
        }
        // Scrolled back, or held: nothing to check against yet.
        let Some(cursor) = frame.cursor.position else { return false };
        if frame.held {
            return false;
        }
        let Some(mut drew) = self.settle(frame, cursor) else { return self.rollback() };
        // The frame moved on after a key that guessed nothing: what wasn't
        // confirmed goes, quietly (the count is already starting again).
        if changed && self.guesses.iter().any(|g| g.closing) {
            drew |= self.guesses.iter().any(|g| g.closing && g.shown);
            self.guesses.retain(|g| !g.closing);
        }
        drew |= self.expire(now);
        if drew {
            self.generation += 1;
        }
        drew
    }

    /// Take the guesses `frame` (its cursor at `cursor`) settles, oldest
    /// first, until one it doesn't: whether a drawn one went. `None` for a
    /// wrong guess.
    fn settle(&mut self, frame: &Frame, cursor: (u16, u16)) -> Option<bool> {
        let mut drew = false;
        while let Some(g) = self.guesses.front().copied() {
            match g.verdict(frame, cursor) {
                Verdict::Confirmed => {
                    self.guesses.pop_front();
                    // A Backspace's blank cell isn't an echo of a key.
                    if !g.closing && !matches!(g.kind, Kind::Erase(_)) {
                        self.echoed = (self.echoed + 1).min(ECHOES);
                        self.confirmed += 1;
                    }
                    drew |= g.shown;
                }
                Verdict::Pending => break,
                Verdict::Wrong if g.closing => {
                    self.guesses.pop_front();
                    drew |= g.shown;
                }
                Verdict::Wrong => return None,
            }
        }
        Some(drew)
    }

    /// Give up on guesses not echoed within [`GIVE_UP`] at `now`: a
    /// character or a move right is wrong (every guess goes); a Backspace's
    /// blank cell, with nothing typed after it, just goes. Whether anything
    /// drawn changed.
    pub fn expire(&mut self, now: Instant) -> bool {
        let late = |g: &Guess| now.saturating_duration_since(g.at) >= GIVE_UP;
        if self.guesses.iter().any(|g| late(g) && !matches!(g.kind, Kind::Erase(_)) && !g.closing) {
            return self.rollback();
        }
        let before = self.guesses.len();
        let shown = self.guesses.iter().filter(|g| late(g)).any(|g| g.shown);
        self.guesses.retain(|g| !late(g));
        let changed = self.guesses.len() != before && shown;
        if changed {
            self.generation += 1;
        }
        changed
    }

    /// When something about the guesses next changes with time alone, after
    /// `now`: the first one given up on, or the next drawn one marked.
    /// Nothing while there are no guesses, so an idle pane wakes nothing.
    pub fn next_due(&self, now: Instant) -> Option<Instant> {
        let give_up = self.guesses.iter().map(|g| g.at + GIVE_UP).min();
        let mark = self.guesses.iter().filter(|g| g.shown).map(|g| g.at + MARK_AFTER).filter(|t| *t > now).min();
        give_up.into_iter().chain(mark).min()
    }

    /// What's drawn over the frame now.
    pub fn overlay(&self) -> Overlay {
        let mut out = Overlay::default();
        for g in self.guesses.iter().filter(|g| g.shown) {
            match g.kind {
                Kind::Char(c) => out.cells.push(Cell { col: g.col, row: g.row, text: Some(c), at: g.at }),
                Kind::Erase(_) => out.cells.push(Cell { col: g.col, row: g.row, text: None, at: g.at }),
                Kind::Right => {}
            }
            out.cursor = Some(g.next());
        }
        out
    }

    /// The characters drawn as predicted, in order (`state`'s
    /// `panes[].predicted`), or `None` when none are.
    pub fn text(&self) -> Option<String> {
        let mut text = String::new();
        for g in self.guesses.iter().filter(|g| g.shown) {
            if let Kind::Char(c) = g.kind {
                text.push(c);
            }
        }
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests;
