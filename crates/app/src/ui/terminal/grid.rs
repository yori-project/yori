//! Where a pane's cells are drawn.

use crate::model::layout::Rect;
use crate::model::pane::SeenPane;
use crate::ui::scene::Look;
use crate::ui::text::{Fonts, Lines};

/// Where a pane's cells are drawn: its terminal's area, the cells of it
/// shown (from the crop's corner), and the lines' place in a cell.
#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub(super) inner: Rect,
    pub(super) cell: (f32, f32),
    /// The first column and row shown (the crop's corner).
    pub(super) left: usize,
    pub(super) top: usize,
    /// How many columns and rows are shown.
    pub(super) cols: usize,
    pub(super) rows: usize,
    /// The baseline, down from a row's top.
    pub(super) lift: f32,
    pub(super) lines: Lines,
}

impl Grid {
    pub(super) fn new(pane: &SeenPane, inner: Rect, look: &Look, fonts: &Fonts) -> Grid {
        let (cell_w, cell_h) = look.cell;
        let mono = fonts.mono(false, false);
        let (ascent, descent) = fonts.font_metrics(mono, look.mono_size);
        let (left, top) = pane.crop();
        Grid {
            inner,
            cell: look.cell,
            left: usize::from(left),
            top: usize::from(top),
            cols: ((inner.w / cell_w).floor().max(0.0) as usize).min(usize::from(pane.cells.cols)),
            rows: ((inner.h / cell_h).floor().max(0.0) as usize).min(usize::from(pane.cells.rows)),
            lift: ((cell_h - (ascent + descent)) / 2.0 + ascent).round(),
            lines: fonts.lines(mono, look.mono_size),
        }
    }

    /// Where column `col` of the screen starts.
    pub(super) fn x_of(&self, col: u16) -> f32 {
        self.inner.x + (col as usize - self.left) as f32 * self.cell.0
    }
}
