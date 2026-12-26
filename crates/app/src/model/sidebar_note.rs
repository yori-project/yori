//! The sidebar's quiet note above its footer (the
//! `PathOnCard` board): shown while this machine's daemon says direct
//! paths are off, because its networks can't be read. Its words are
//! the pack's (`machines.networks_unreadable`); this says whether it shows
//! and how much room the rows leave it.

use super::workspace::Workspace;
use crate::language::Said;
use crate::language::messages::machines;
use yori_client::DirectPaths;

/// A line of the note's 12 px text.
pub const LINE: f32 = 17.0;
/// The note's padding inside its border, top and bottom together (10 and
/// 11, the board's).
pub const PAD_Y: f32 = 21.0;
/// Room from its left edge to its words (its 10 px padding, the 14 px
/// mark and the 8 px between) and after them (10 px).
pub const INSET_X: f32 = 32.0 + 10.0;
/// Between the note and the footer under it.
pub const GAP: f32 = 8.0;

/// The note's words, while it shows.
pub fn note(w: &Workspace) -> Option<Said> {
    match w.machines.direct_paths {
        DirectPaths::On => None,
        DirectPaths::OffNetworksUnreadable => Some(machines::networks_unreadable().into()),
    }
}

/// How far above the footer the rows stop for the note: none while it
/// doesn't show, else the lines the window last wrapped it to
/// ([`note_lines`](super::workspace::windows::WindowState::note_lines)).
pub fn room(w: &Workspace) -> f32 {
    if note(w).is_none() {
        return 0.0;
    }
    PAD_Y + w.win().note_lines as f32 * LINE + GAP
}
