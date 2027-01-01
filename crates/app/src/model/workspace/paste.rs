//! Bytes for a pane's program, and a paste sent in pieces between turns of the
//! window's loop, never cut inside a character or a bracketed paste marker.

use super::super::layout::PaneId;
use super::super::pane::Pane;
use super::super::predict::Key;
use super::Workspace;
use std::collections::VecDeque;

impl Workspace {
    /// Start a paste for `pane`'s program, already encoded (brackets and
    /// all): it goes in pieces of at most [`PASTE_PIECE`] bytes, in order,
    /// [`PASTE_PIECES_A_TURN`] each time [`Workspace::pump_paste`] is
    /// called, so no one input is bigger than the daemon passes on whole
    /// and the queues to it never fill. Whether it started: not while the
    /// pane doesn't drive (unless nobody does and this app may: it takes
    /// it, as a key does, D26), nor while it isn't on screen or another paste
    /// is still being sent.
    pub fn paste_to(&mut self, pane: PaneId, bytes: Vec<u8>) -> bool {
        if self.pasting.is_some() || !self.takes_typing(pane) || self.shown_pane(pane).is_none() {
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
        let terminal = self.panes[&pane].id;
        self.pasting = Some(Pasting { pane, terminal, pieces, bracketed, started: false, taking });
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
    /// ([`Workspace::on_pane_event`]), and so is one whose pane is no longer
    /// on screen.
    pub fn pump_paste(&mut self) {
        let Some(paste) = &self.pasting else { return };
        let pane = paste.pane;
        if !self.panes.get(&paste.terminal).is_some_and(|p| paste.can_continue(p)) {
            self.pasting = None;
            return;
        }
        let Some(to) = self.shown_pane(pane) else {
            self.end_paste();
            return;
        };
        self.start_paste_in(pane);
        for _ in 0..PASTE_PIECES_A_TURN {
            let Some(piece) = self.pasting.as_mut().and_then(|paste| paste.pieces.pop_front()) else { break };
            self.type_into(&to, piece);
        }
        if self.pasting.as_ref().is_some_and(|p| p.pieces.is_empty()) {
            self.pasting = None;
            // Answers held while it went out, after its end.
            self.send_replies(pane);
        }
    }

    /// The paste's first piece goes out now, if none has: its pane shows the
    /// live screen, as for a key.
    fn start_paste_in(&mut self, pane: PaneId) {
        let Some(paste) = self.pasting.as_mut() else { return };
        if !std::mem::replace(&mut paste.started, true)
            && let Some(p) = self.panes.get_mut(&pane)
        {
            p.scroll_to_bottom();
        }
    }

    /// The paste in progress was cut off (a piece refused): drop the rest,
    /// and if it was bracketed and its start went out, end it while this
    /// pane still drives, so the program isn't left in paste mode.
    pub(super) fn cut_paste(&mut self) {
        let Some(pane) = self.pasting.as_ref().map(|paste| paste.pane) else { return };
        if self.panes.get(&pane).is_some_and(|p| p.status.takes_keys() && p.is_driving()) {
            self.end_paste();
        } else {
            self.pasting = None;
        }
    }

    /// Retire the paste before its view disappears, even when another
    /// view keeps the attachment alive.
    pub(super) fn finish_paste_from(&mut self, pane: PaneId) {
        let Some(paste) = self.pasting.as_ref().filter(|paste| paste.pane == pane) else { return };
        if self.panes.get(&paste.terminal).is_some_and(|p| paste.can_continue(p)) {
            self.end_paste();
        } else {
            self.pasting = None;
        }
    }

    /// Drop what is left of the paste, whose pane still takes it: its program
    /// is told it is over if it was told it began.
    fn end_paste(&mut self) {
        let Some(paste) = self.pasting.take() else { return };
        if paste.bracketed && paste.started {
            self.end_paste_in(paste.terminal);
        }
        self.send_replies(paste.terminal);
    }
}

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
    terminal: PaneId,
    pieces: VecDeque<Vec<u8>>,
    bracketed: bool,
    started: bool,
    /// Started while nobody drove: its first piece takes it (D26), so it
    /// goes on while nobody is said to drive yet.
    taking: bool,
}

impl Pasting {
    fn can_continue(&self, pane: &Pane) -> bool {
        pane.status.takes_keys() && pane.presence.takes_typing(self.taking)
    }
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
