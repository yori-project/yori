//! What a person can see of a window's panes: a pane's cells count where they
//! are inside the window and all they are in, with nothing drawn over them.

use crate::model::blocks::{Block, NodeId, Places, Sides};
use crate::model::layout::Rect;

/// The columns and rows in one piece a person can tell a terminal by.
const LEAST_CELLS: (f32, f32) = (4.0, 1.0);

/// What a pane has round its cells, and how large each is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneInsides {
    /// Its border, its bar and its padding.
    pub around: Sides,
    /// A cell's width and height.
    pub cell: (f32, f32),
    /// Between two panes.
    pub gap: f32,
}

impl PaneInsides {
    /// Until the window is measured: any pane with some size shows.
    pub const UNMEASURED: PaneInsides =
        PaneInsides { around: Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, cell: (0.25, 1.0), gap: 0.0 };

    /// Where the cells of the pane in `rect` are.
    pub fn cells_of(&self, rect: Rect) -> Rect {
        rect.inset(self.around.top, self.around.right, self.around.bottom, self.around.left)
    }
}

/// Where a window's panes are drawn, and what is drawn over them.
#[derive(Debug, Clone, PartialEq)]
pub struct PanesView {
    /// The node that draws them.
    pub(super) node: NodeId,
    /// Where they are drawn.
    pub(super) area: Rect,
    /// The part of that which is in the window and in all its node is in.
    pub(super) within: Rect,
    /// What is drawn over them, whatever the look.
    over: Vec<Rect>,
}

impl PanesView {
    /// Where `places` has the panes: nowhere while they are folded, closed or
    /// behind another in a stack.
    pub(super) fn of(places: &Places) -> Option<PanesView> {
        let window = places.drawn.first()?.spot?.slot;
        let (panes, spot) = places.open(Block::Panes).next()?;
        // A float isn't in what it floats over, and may be larger.
        let holders = places.around(panes).take_while(|holder| holder.layer == panes.layer);
        let within = holders
            .filter_map(|holder| holder.spot)
            .fold(spot.content.shared(window), |within, spot| within.shared(spot.slot));
        let over = places.drawn.iter().filter(|place| place.hides(panes)).filter_map(|place| place.open());
        let over = over.map(|spot| spot.content).collect();
        Some(PanesView { node: panes.id.clone(), area: spot.content, within, over })
    }

    /// Whether a person can see the pane in `rect`.
    pub fn shows(&self, rect: Rect, insides: &PaneInsides) -> bool {
        let cells = insides.cells_of(rect).shared(self.within);
        let least = (LEAST_CELLS.0 * insides.cell.0, LEAST_CELLS.1 * insides.cell.1);
        has_opening(cells, &self.over, least)
    }
}

/// Whether `over` leaves a piece of `area` free that is `w` by `h`. The
/// highest such piece starts at the area's top or at the foot of what is over
/// it, so only those are tried.
fn has_opening(area: Rect, over: &[Rect], (w, h): (f32, f32)) -> bool {
    let mut over: Vec<Rect> = over.iter().map(|r| r.shared(area)).filter(|r| r.w > 0.0 && r.h > 0.0).collect();
    over.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut tops = std::iter::once(area.y).chain(over.iter().map(Rect::bottom));
    tops.any(|top| {
        let foot = top + h;
        let mut free_from = area.x;
        for r in over.iter().filter(|r| r.y < foot && r.bottom() > top) {
            if r.x - free_from >= w {
                return foot <= area.bottom();
            }
            free_from = free_from.max(r.right());
        }
        foot <= area.bottom() && area.right() - free_from >= w
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(10.0, 10.0, 100.0, 80.0);

    fn free(over: &[Rect]) -> bool {
        has_opening(AREA, over, (30.0, 20.0))
    }

    #[test]
    fn a_piece_large_enough_is_found_wherever_it_is() {
        assert!(free(&[]));
        assert!(!has_opening(AREA, &[], (101.0, 1.0)) && !has_opening(AREA, &[], (1.0, 81.0)));
        let whole = Rect::new(0.0, 0.0, 200.0, 200.0);
        assert!(!free(&[whole]));
        for hole in
            [Rect::new(10.0, 10.0, 30.0, 20.0), Rect::new(80.0, 70.0, 30.0, 20.0), Rect::new(40.0, 40.0, 30.0, 20.0)]
        {
            let round = |hole: Rect| {
                [
                    Rect { h: hole.y, ..whole },
                    Rect { y: hole.bottom(), ..whole },
                    Rect { w: hole.x, ..whole },
                    Rect { x: hole.right(), ..whole },
                ]
            };
            assert!(free(&round(hole)), "{hole:?}");
            assert!(!free(&round(Rect { w: 29.0, ..hole })) && !free(&round(Rect { h: 19.0, ..hole })), "{hole:?}");
        }
    }

    #[test]
    fn slivers_between_what_is_over_it_are_no_piece() {
        let bars: Vec<Rect> = (0..5).map(|n| Rect::new(10.0 + 20.0 * n as f32, 0.0, 15.0, 200.0)).collect();
        assert!(!free(&bars));
        assert!(free(&bars[..3]));
    }
}
