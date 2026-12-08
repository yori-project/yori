//! What a pane draws over its frame from its guesses: the predicted cells
//! and the cursor after them.

use std::time::Instant;

/// A cell drawn as predicted: where, what (`None`: blank again, a
/// Backspace over a guess), and when its key was typed (its mark shows
/// from [`MARK_AFTER`](super::MARK_AFTER) after).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Its column.
    pub col: u16,
    /// Its row in the viewport.
    pub row: u16,
    /// What's drawn there.
    pub text: Option<char>,
    /// When its key was typed.
    pub at: Instant,
}

/// What a pane draws over its frame: the predicted cells, latest last, and
/// the cursor after them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overlay {
    /// The cells, in the order typed (a later one at the same place wins).
    pub cells: Vec<Cell>,
    /// Where the cursor is drawn, after the last guess.
    pub cursor: Option<(u16, u16)>,
}
