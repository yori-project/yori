//! What a person can see of a window's panes: a pane's cells count where they
//! are inside the window and all they are in, with nothing drawn over them.

use super::opening::has_opening;
use crate::model::blocks::{Block, NodeId, Place, Places, Sides, Spot};
use crate::model::layout::{PaneId, Rect};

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

    /// Inside the pane's border, with space for the rule below the bar.
    pub(crate) fn bar_bounds(rect: Rect, height: f32) -> Rect {
        let inside = rect.inset(1., 1., 1., 1.);
        Rect { h: height.clamp(0., (inside.h - 1.).max(0.)), ..inside }
    }

    /// Where the cells of the pane in `rect` are.
    pub fn cells_of(&self, rect: Rect) -> Rect {
        rect.inset(self.around.top, self.around.right, self.around.bottom, self.around.left)
    }
}

/// Where panes are drawn, and what is drawn over them.
#[derive(Debug, Clone, PartialEq)]
pub struct PanesView {
    /// The node that draws them.
    pub(super) node: NodeId,
    pub(crate) insides: PaneInsides,
    /// Which float it is in: 0 for none. Each is drawn over those before.
    pub(super) layer: u16,
    /// Where they are drawn.
    pub(super) area: Rect,
    /// The part of that which is in the window and in all its node is in.
    pub(super) within: Rect,
    /// What is drawn over them, whatever the look.
    over: Vec<Rect>,
}

/// Every place of a window that draws panes now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Views {
    /// Of the tab shown, while they are drawn.
    pub tab: Option<PanesView>,
    /// All other visible groups, in tree order.
    pub others: Vec<(super::TabView, PanesView)>,
    /// Of the `terminal` blocks, each with the pane it shows.
    pub blocks: Vec<(PaneId, PanesView)>,
}

impl PanesView {
    /// Where `places` has the panes: nowhere while they are folded, closed or
    /// behind another in a stack.
    fn of(places: &Places, given: &super::Given, (panes, spot): (&Place, Spot)) -> Option<PanesView> {
        let insides = given.by_node.get(&panes.id).copied().unwrap_or(given.insides);
        Self::in_block(places, panes, spot, insides)
    }

    /// A block's own view, even before it has a terminal or a tab.
    pub(crate) fn in_block(places: &Places, panes: &Place, spot: Spot, insides: PaneInsides) -> Option<PanesView> {
        let (within, over) = visible_area(places, panes, spot.content)?;
        Some(PanesView { insides, node: panes.id.clone(), layer: panes.layer, area: spot.content, within, over })
    }

    /// The block that draws these panes.
    pub fn node(&self) -> &NodeId {
        &self.node
    }

    pub(crate) fn layer(&self) -> u16 {
        self.layer
    }

    /// Where they are drawn.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Whether a person can see the pane in `rect`.
    pub(crate) fn shows(&self, rect: Rect) -> bool {
        self.shows_with(rect, &self.insides)
    }

    /// A float may cover the whole bar while leaving the terminal visible.
    pub(crate) fn shows_bar(&self, rect: Rect) -> bool {
        if !self.shows(rect) {
            return false;
        }
        if self.insides == PaneInsides::UNMEASURED {
            return true;
        }
        let around = self.insides.around;
        // The top inset includes the rule as well as the bar itself.
        let bar = PaneInsides::bar_bounds(rect, around.top - around.bottom - 1.);
        bar.h > 0. && has_opening(bar.shared(self.within), &self.over, (1., 1.))
    }

    pub(super) fn shows_with(&self, rect: Rect, insides: &PaneInsides) -> bool {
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
impl Views {
    /// Where `places` draws panes, `given` being the pane of each `terminal`
    /// block that has one.
    pub(super) fn of(places: &Places, given: &super::Given) -> Views {
        let in_block = |(node, pane): &(NodeId, PaneId)| {
            let place = places.get(node)?;
            Some((*pane, PanesView::of(places, given, (place, place.open()?))?))
        };
        Views {
            tab: places
                .open(Block::Panes)
                .find(|(p, _)| given.active_node.as_ref().is_none_or(|n| n == &p.id))
                .and_then(|panes| PanesView::of(places, given, panes)),
            others: given
                .others
                .iter()
                .filter_map(|tab| {
                    let place = places.get(&tab.node)?;
                    Some((tab.clone(), PanesView::of(places, given, (place, place.open()?))?))
                })
                .collect(),
            blocks: given.in_blocks.iter().filter_map(in_block).collect(),
        }
    }

    /// The active group first, so a second copy gets no keyboard.
    pub(crate) fn groups(&self) -> impl Iterator<Item = &PanesView> {
        self.tab.iter().chain(self.others.iter().map(|(_, view)| view))
    }

    /// Which layer `pane` is drawn in.
    pub fn layer_of(&self, pane: PaneId) -> u16 {
        self.that_draws(pane).map_or(0, |view| view.layer)
    }

    /// The one that draws `pane`, which is of the tab shown or of a block.
    pub(super) fn that_draws(&self, pane: PaneId) -> Option<&PanesView> {
        self.blocks.iter().find(|(shown, _)| *shown == pane).map(|(_, view)| view).or(self.tab.as_ref())
    }
}
