//! A link's mark: drawn only while the pointer marks it.

use super::grid::Grid;
use super::ink::{Ink, inks, resolve};
use super::{Line, decorate};
use crate::model::link::Link;
use crate::model::pane::Pane;
use crate::ui::scene::Scene;
use yori_vt::Underline;

/// Underline the cells of `link` shown in `pane`: a single
/// line in each cell's text colour, as a program's own underline is drawn.
pub(super) fn underline_link(s: &mut Scene, pane: &Pane, grid: &Grid, link: &Link) {
    for span in &link.spans {
        let row = usize::from(span.row);
        let Some(cells) = pane.frame.rows.get(row).filter(|_| row >= grid.top && row < grid.top + grid.rows) else {
            continue;
        };
        let y = grid.inner.y + (row - grid.top) as f32 * grid.cell.1;
        let shown = usize::from(span.from).max(grid.left)..usize::from(span.to).min(grid.left + grid.cols);
        for col in shown {
            let ink = cells.cells.get(col).map_or(Ink::Fg, |c| inks(c).0);
            let x = grid.x_of(col as u16);
            let colour = resolve(&pane.frame.colors, ink, 1.0);
            let line = Line::Under(Underline::Single);
            decorate(s, line, x, x + grid.cell.0, y, y + grid.lift, grid.cell.1, grid.lines, colour);
        }
    }
}
