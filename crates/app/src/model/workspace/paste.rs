//! Bytes for a pane's program, and a paste sent in pieces between turns of the
//! window's loop, never cut inside a character or a bracketed paste marker.

use super::super::layout::PaneId;
use super::super::pane::Pane;
use super::super::predict::Key;
use super::Workspace;
use super::effect::Effect;
use std::collections::VecDeque;

impl Workspace {
    /// Bytes for `pane`'s program (a paste, a mouse or focus report): sent
    /// only while it drives. `follow` brings its view back to the live
    /// screen, as a key does. Whether they were sent.
    pub fn send_to(&mut self, pane: PaneId, bytes: Vec<u8>, follow: bool) -> bool {
        let Some(p) = self.panes.get_mut(&pane) else { return false };
        if !(p.status.takes_keys() && p.is_driving()) || bytes.is_empty() {
            return false;
        }
        if follow {
            p.scroll_to_bottom();
        }
        // A refusal of one input only: these may well get through (a new
        // refusal says if not).
        if std::mem::take(&mut p.error_passes) {
            p.error = None;
        }
        self.effects.push(Effect::Input { pane, bytes });
        true
    }

    /// Start a paste for `pane`'s program, already encoded (brackets and
    /// all): it goes in pieces of at most [`PASTE_PIECE`] bytes, in order,
    /// [`PASTE_PIECES_A_TURN`] each time [`Workspace::pump_paste`] is
    /// called, so no one input is bigger than the daemon passes on whole
    /// and the queues to it never fill. Whether it started: not while the
    /// pane doesn't drive (unless nobody does and this app may: it takes
    /// it, as a key does, D26), nor while another paste is still being sent.
    pub fn paste_to(&mut self, pane: PaneId, bytes: Vec<u8>) -> bool {
        if self.pasting.is_some() || !self.takes_typing(pane) {
            return false;
        }
        let taking = !self.panes.get(&pane).is_some_and(|p| p.is_driving());
        let bracketed =
            bytes.starts_with(PASTE_START) && bytes.len() >= 2 * PASTE_END.len() && bytes.ends_with(PASTE_END);
        let pieces: VecDeque<Vec<u8>> = paste_pieces(&bytes, PASTE_PIECE).into();
        if pieces.is_empty() {
            return false;
        }
        if let Some(p) = self.panes.get_mut(&pane) {
            // A paste guesses nothing: the guesses before it close.
            p.predict.typed(Key::Other, &p.frame, true, std::time::Instant::now());
        }
        self.pasting = Some(Pasting { pane, pieces, bracketed, started: false, taking });
        self.pump_paste();
        true
    }

    /// Whether a paste is still being sent.
    pub fn is_pasting(&self) -> bool {
        self.pasting.is_some()
    }

    /// Send the paste's next pieces. A paste whose pane stopped driving is
    /// dropped (the daemon would drop its pieces anyway); one whose pane
    /// still drives but whose piece was refused is ended at once
    /// ([`Workspace::on_pane_event`]).
    pub fn pump_paste(&mut self) {
        let Some(paste) = self.pasting.as_mut() else { return };
        let (pane, taking) = (paste.pane, paste.taking);
        let goes_on = |p: &Pane| p.status.takes_keys() && p.presence.takes_typing(taking);
        if !self.panes.get(&pane).is_some_and(goes_on) {
            self.pasting = None;
            return;
        }
        for _ in 0..PASTE_PIECES_A_TURN {
            let Some(paste) = self.pasting.as_mut() else { return };
            let Some(piece) = paste.pieces.pop_front() else { break };
            let first = !paste.started;
            paste.started = true;
            if let Some(p) = self.panes.get_mut(&pane)
                && first
            {
                p.scroll_to_bottom();
            }
            self.effects.push(Effect::Input { pane, bytes: piece });
        }
        if self.pasting.as_ref().is_some_and(|p| p.pieces.is_empty()) {
            self.pasting = None;
            // Answers held while it went out, after its end.
            self.send_replies(pane);
        }
    }

    /// The paste in progress was cut off (a piece refused): drop the rest,
    /// and if it was bracketed and its start went out, end it while this
    /// pane still drives, so the program isn't left in paste mode.
    pub(super) fn cut_paste(&mut self) {
        let Some(paste) = self.pasting.take() else { return };
        let drives = self.panes.get(&paste.pane).is_some_and(|p| p.status.takes_keys() && p.is_driving());
        if paste.bracketed && paste.started && drives {
            self.effects.push(Effect::Input { pane: paste.pane, bytes: PASTE_END.to_vec() });
        }
        self.send_replies(paste.pane);
    }
}

/// What "+ Add machine" says until the Connect a machine screen.
/// The most bytes one piece of a paste carries: far below the daemon's
/// own frame limits, so a paste of any size reaches the program whole.
pub const PASTE_PIECE: usize = 64 << 10;

/// How many pieces of a paste go each turn of the window's loop: the
/// queues to the daemon drain between turns, so they never fill.
pub const PASTE_PIECES_A_TURN: usize = 4;

/// A paste being sent: its pane, what's left of it, whether it's
/// bracketed, and whether its first piece went out.
pub(super) struct Pasting {
    pub(super) pane: PaneId,
    pieces: VecDeque<Vec<u8>>,
    bracketed: bool,
    started: bool,
    /// Started while nobody drove: its first piece takes it (D26), so it
    /// goes on while nobody is said to drive yet.
    taking: bool,
}

/// The bracketed paste markers, never cut by a piece's end.
pub(super) const PASTE_START: &[u8] = b"\x1b[200~";
pub(super) const PASTE_END: &[u8] = b"\x1b[201~";

/// `bytes` in pieces of at most `max` (at least 16), in order, each cut
/// between UTF-8 characters and outside the bracketed paste markers, so
/// the start marker goes with the first piece and the end marker with
/// the last.
pub fn paste_pieces(bytes: &[u8], max: usize) -> Vec<Vec<u8>> {
    let max = max.max(16);
    let (head, tail) = (
        if bytes.starts_with(PASTE_START) { PASTE_START.len() } else { 0 },
        if bytes.len() >= 2 * PASTE_END.len() && bytes.ends_with(PASTE_END) { PASTE_END.len() } else { 0 },
    );
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let mut end = (at + max).min(bytes.len());
        if end < bytes.len() {
            // Not inside the end marker, nor the start one, nor a character.
            end = end.min(bytes.len() - tail).max(head.min(at + max));
            while end > at + 1 && end < bytes.len() && (bytes[end] & 0b1100_0000) == 0b1000_0000 {
                end -= 1;
            }
        }
        if end <= at {
            end = (at + max).min(bytes.len());
        }
        pieces.push(bytes[at..end].to_vec());
        at = end;
    }
    pieces
}
