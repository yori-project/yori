//! The changes view's cards and hunk blocks: the soft cards the files,
//! the commit and the diff sit on, inside the pane, and each hunk a
//! rounded block of its own, its header a band across its top.

use super::sizes::Sizes;
use crate::model::changes::Row;
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::ui::scene::{Scene, over};

/// Between the pane's edges and its cards, and between the cards.
pub(super) const PAD: f32 = 14.0;
/// A card's corners.
pub(super) const CARD_RADIUS: f32 = 14.0;
/// A hunk block's corners.
const BLOCK_RADIUS: f32 = 10.0;
/// A hunk block's room under its last row.
pub(super) const BLOCK_FOOT: f32 = 6.0;
/// Between one hunk's block and the next.
pub(super) const BLOCK_GAP: f32 = 10.0;
/// Between a hunk's header band and its first row.
pub(super) const UNDER_HEADER: f32 = 4.0;

/// The soft card the files, the commit and the diff sit on.
pub(super) fn card_fill(ui: &UiColours) -> Rgba {
    over(ui.text.with_alpha(0.035), ui.pane)
}

/// A hunk's header band's height.
pub(super) fn header_height(z: &Sizes) -> f32 {
    z.line + 12.0
}

/// How tall a row of the diff is drawn.
fn row_height(row: &Row, z: &Sizes) -> f32 {
    match row {
        Row::Hunk { .. } => header_height(z) + UNDER_HEADER,
        Row::Note(_) | Row::Big(_) => 40.0,
        Row::Line(_) | Row::Pair(..) | Row::Fold { .. } => z.line,
    }
}

/// The hunk whose header is `rows[from]`: its block's height, its header
/// to its last row and the room under it.
pub(super) fn hunk_height(rows: &[Row], from: usize, z: &Sizes) -> f32 {
    let rest = rows[from + 1..].iter().take_while(|r| !matches!(r, Row::Hunk { .. }));
    row_height(&rows[from], z) + rest.map(|r| row_height(r, z)).sum::<f32>() + BLOCK_FOOT
}

/// A hunk's block at `rect`, in the pane's colour, its header band
/// across the top in the hunk colour.
pub(super) fn block(s: &mut Scene, ui: &UiColours, rect: Rect, header: f32) {
    s.rect(rect, ui.pane, BLOCK_RADIUS);
    s.rect(Rect::new(rect.x, rect.y, rect.w, header), ui.diff_hunk, BLOCK_RADIUS);
    s.rect(Rect::new(rect.x, rect.y + BLOCK_RADIUS, rect.w, header - BLOCK_RADIUS), ui.diff_hunk, 0.0);
}
