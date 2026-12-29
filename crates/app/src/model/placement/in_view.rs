//! What a person can see of a window's panes: a pane's cells count where they
//! are inside the window and all they are in, with nothing drawn over them.

use super::opening::has_opening;
use crate::model::blocks::{Block, NodeId, Place, Places, Sides};
use crate::model::layout::Rect;

/// The columns and rows in one piece a person can tell a terminal by.
const LEAST_CELLS: (f32, f32) = (2.0, 1.0);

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
        PaneInsides { around: Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, cell: (0.5, 1.0), gap: 0.0 };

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
        let (panes, spot) = places.open(Block::Panes).next()?;
        let (within, over) = visible_area(places, panes, spot.content)?;
        Some(PanesView { node: panes.id.clone(), area: spot.content, within, over })
    }

    /// Whether a person can see the pane in `rect`.
    pub fn shows(&self, rect: Rect, insides: &PaneInsides) -> bool {
        let cells = insides.cells_of(rect).shared(self.within);
        let least = (LEAST_CELLS.0 * insides.cell.0, LEAST_CELLS.1 * insides.cell.1);
        has_opening(cells, &self.over, least)
    }
}

impl super::Placement {
    /// Is there any uncovered room to show this block's indicators?
    pub(crate) fn shows_block(&self, block: Block) -> bool {
        let Some((place, spot)) = self.places.open(block).next() else { return false };
        let Some((within, over)) = visible_area(&self.places, place, spot.content) else { return false };
        has_opening(within, &over, (1., 1.))
    }
}

/// Clip to the window and ancestors, and collect occluders above the block.
fn visible_area(places: &Places, block: &Place, area: Rect) -> Option<(Rect, Vec<Rect>)> {
    let window = places.drawn.first()?.spot?.slot;
    // A float isn't in what it floats over, and may be larger.
    let holders = places.around(block).take_while(|holder| holder.layer == block.layer);
    let within =
        holders.filter_map(|holder| holder.spot).fold(area.shared(window), |within, spot| within.shared(spot.slot));
    let over = places.drawn.iter().filter(|place| place.hides(block)).filter_map(|place| place.open());
    Some((within, over.map(|spot| spot.content).collect()))
}
