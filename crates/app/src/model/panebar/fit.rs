//! What fits in a narrow pane's bar: the pieces that drop whole, in their
//! order, and the room left for the title and the note.

use super::{DROP_ORDER, Piece};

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

/// Drop pieces whole, in [`DROP_ORDER`], until the rest fit in `room`
/// with the title whole; then the title and the note shorten.
pub fn fit(widths: &Widths, room: f32) -> Fit {
    let width_of = |p: Piece| widths.pieces.iter().find(|(q, _)| *q == p).map(|(_, w)| *w).unwrap_or(0.0);
    let mut shown: Vec<Piece> = widths.pieces.iter().filter(|(_, w)| *w > 0.0).map(|(p, _)| *p).collect();
    let mut dropped = Vec::new();
    let used = |shown: &[Piece]| widths.fixed + shown.iter().map(|p| width_of(*p)).sum::<f32>();
    for piece in DROP_ORDER {
        if used(&shown) + widths.title + widths.note <= room {
            break;
        }
        if let Some(i) = shown.iter().position(|p| *p == piece) {
            shown.remove(i);
            dropped.push(piece);
        }
    }
    Fit { text: (room - used(&shown)).max(0.0), shown, dropped }
}
