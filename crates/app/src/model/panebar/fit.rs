//! What fits in a narrow pane's bar: a title wider than the room left for
//! it shortens first, down to [`TITLE_LEAST_SHARE`] of the bar, and only
//! then do pieces drop whole in [`DROP_ORDER`].

use super::{DROP_ORDER, Piece, TITLE_LEAST_SHARE};

/// How wide each piece of a bar is, as the UI measured it: the gaps
/// between pieces included in each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Widths {
    /// What never drops: the padding, the icon, the state dot, close, and
    /// who drives.
    pub fixed: f32,
    /// The title, whole.
    pub title: f32,
    /// The note, whole (0 for none).
    pub note: f32,
    /// Each piece that can drop, and its width (0, or left out, for one not there).
    pub pieces: Vec<(Piece, f32)>,
}

/// What fits in a bar of `room` pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The pieces shown.
    pub shown: Vec<Piece>,
    /// The pieces left out, in the order they dropped (only those there to drop).
    pub dropped: Vec<Piece>,
    /// The room left for the title and the note, which shorten in it:
    /// the title first, to [`TITLE_LEAST`](super::TITLE_LEAST) characters, then the note.
    pub text: f32,
}

/// Fit the bar's pieces into `room`: a title wider than the room left for
/// it shortens first, down to [`TITLE_LEAST_SHARE`] of `room` (never
/// wider than the title itself), and only once it would be pushed below
/// that share do pieces drop whole in [`DROP_ORDER`]. Whatever remains is
/// `text`, in which the title and the note shorten.
pub fn fit(widths: &Widths, room: f32) -> Fit {
    let width_of = |p: Piece| widths.pieces.iter().find(|(q, _)| *q == p).map(|(_, w)| *w).unwrap_or(0.0);
    let mut shown: Vec<Piece> = widths.pieces.iter().filter(|(_, w)| *w > 0.0).map(|(p, _)| *p).collect();
    let mut dropped = Vec::new();
    let used = |shown: &[Piece]| widths.fixed + shown.iter().map(|p| width_of(*p)).sum::<f32>();
    let title_floor = widths.title.min(room.max(0.0) * TITLE_LEAST_SHARE);
    for piece in DROP_ORDER {
        if used(&shown) + title_floor + widths.note <= room {
            break;
        }
        if let Some(i) = shown.iter().position(|p| *p == piece) {
            shown.remove(i);
            dropped.push(piece);
        }
    }
    Fit { text: (room - used(&shown)).max(0.0), shown, dropped }
}
