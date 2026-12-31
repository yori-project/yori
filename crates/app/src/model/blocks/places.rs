//! Where each block went.

use super::{Block, Draws, LayoutPiece, Node, NodeId, Side, WithoutRoom};
use crate::model::layout::Rect;
use crate::model::sidebar::CARD_PADDING;

/// Where a node is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Its part of the window, margins included: the slots of a node's own
    /// nodes tile it, but for one that covers another and for the parts a
    /// column keeps to itself. What the pointer asks for.
    pub slot: Rect,
    /// The solver allocation before padding, excluding the margins in the slot.
    pub within: Rect,
    /// Where it draws.
    pub content: Rect,
}

/// A node of the tree in one window.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The node.
    pub id: NodeId,
    /// Where in [`Places::drawn`] this is.
    pub at: usize,
    /// What it draws, unless it holds other nodes.
    pub block: Option<Block>,
    /// Its kind's name in automation's `state`.
    pub kind: &'static str,
    /// Where it is: none inside a folded column, or while a stack shows
    /// another.
    pub spot: Option<Spot>,
    /// It is folded, or in a column that is.
    pub folded: bool,
    /// The solver placed it over its siblings without taking any of their room.
    pub(crate) covering: bool,
    /// What it is in, or floats over, in [`Places::drawn`].
    pub parent: Option<usize>,
    /// Which float it is, or is in: 0 for none. Each is drawn over those
    /// before.
    pub layer: u16,
    /// A stack's row of names.
    pub switcher: Option<Rect>,
    /// It folds where it has no room.
    pub folds: bool,
    /// What it draws of its own.
    pub draws: Draws,
}

/// A window's nodes as placed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Places {
    /// In the order they stand in the tree, each before what is in it.
    pub drawn: Vec<Place>,
    /// Those that closed, having no room.
    pub closed: Vec<NodeId>,
    /// The blocks that were in them.
    pub closed_blocks: Vec<Block>,
}

impl Place {
    /// A dedicated list fixes whether folders appear under a machine.
    pub(crate) fn fixed_folders(&self) -> bool {
        self.block == Some(Block::Files) || self.draws.without_folders || !self.draws.includes(LayoutPiece::Folders)
    }

    pub(super) fn of(node: &Node, spot: Option<Spot>) -> Place {
        Place {
            id: node.id.clone(),
            at: 0,
            block: node.block(),
            kind: node.kind(),
            spot,
            folded: false,
            covering: false,
            parent: None,
            layer: 0,
            switcher: None,
            folds: node.without_room == WithoutRoom::Fold,
            draws: node.draws.clone(),
        }
    }

    /// Where it is, while it is shown and not folded.
    pub fn open(&self) -> Option<Spot> {
        self.spot.filter(|_| !self.folded)
    }

    /// Whether what it draws goes over `other`, which it isn't in: a later
    /// float's does, and so does a panel's beside it that covers its
    /// neighbour.
    pub fn hides(&self, other: &Place) -> bool {
        let is_panel = matches!(self.block, Some(Block::Chat | Block::Shells | Block::Extension));
        let is_drawn = self.draws.covers || self.draws.card || self.block.is_some_and(|block| block != Block::Empty);
        is_drawn && (self.layer > other.layer || (self.layer == other.layer && is_panel && self.id != other.id))
    }

    /// The side of it that is dragged to size it.
    pub fn edge(&self) -> Option<(Side, Rect)> {
        self.draws.edge.zip(self.spot.map(|spot| spot.slot))
    }

    /// Whether a point is past the side it is dragged by.
    fn is_dragged_past(&self, (x, y): (f32, f32)) -> bool {
        self.edge().is_some_and(|(side, slot)| match side {
            Side::Left => x < slot.x,
            Side::Right => x >= slot.right(),
            Side::Top => y < slot.y,
            Side::Bottom => y >= slot.bottom(),
        })
    }

    /// How long it is with its dragged side at `(x, y)`.
    pub fn length_at(&self, (x, y): (f32, f32)) -> Option<f32> {
        let (side, slot) = self.edge()?;
        Some(match side {
            Side::Left => slot.right() - x,
            Side::Right => x - slot.x,
            Side::Top => slot.bottom() - y,
            Side::Bottom => y - slot.y,
        })
    }
}

impl Places {
    /// A dedicated Files list can show folders with the machine toggle off.
    pub(crate) fn shows_files(&self) -> bool {
        self.open(Block::Files).any(|(place, _)| place.draws.includes(LayoutPiece::Folders))
    }

    /// The node `id`, if it is shown.
    pub fn get(&self, id: impl AsRef<str>) -> Option<&Place> {
        self.drawn.iter().find(|place| place.id.as_str() == id.as_ref())
    }

    /// Where the node `id` is, if it is placed.
    pub fn spot(&self, id: impl AsRef<str>) -> Option<Spot> {
        self.get(id)?.spot
    }

    /// Every `block` shown and not folded, in reading order.
    pub fn open(&self, block: Block) -> impl Iterator<Item = (&Place, Spot)> {
        self.drawn
            .iter()
            .filter(move |place| place.block == Some(block))
            .filter_map(|place| Some((place, place.open()?)))
    }

    /// Where the first `block` shown and not folded is.
    pub fn first(&self, block: Block) -> Option<Spot> {
        self.open(block).next().map(|(_, spot)| spot)
    }

    /// The node that `sidebar.toggle` folds: the first with the button that
    /// does, else the first that folds.
    pub fn sidebar(&self) -> Option<&Place> {
        let has_button = |place: &&Place| place.draws.head.contains(&LayoutPiece::Collapse);
        self.drawn.iter().find(has_button).or_else(|| self.drawn.iter().find(|place| place.folds))
    }

    /// What is topmost at a point: a block, or a node that is folded, or a
    /// column's own part. A held pointer can be outside the window: what is
    /// nearest there has it, but not past the side it is dragged by.
    pub fn at(&self, (x, y): (f32, f32)) -> Option<&Place> {
        let whole = self.drawn.first()?.spot?.slot;
        let nearest = (x.min(whole.right().next_down()).max(whole.x), y.min(whole.bottom().next_down()).max(whole.y));
        let mut topmost: Option<&Place> = None;
        for place in &self.drawn {
            let under = place.spot.is_some_and(|spot| spot.slot.contains(nearest.0, nearest.1));
            if under && topmost.is_none_or(|over| place.layer >= over.layer) {
                topmost = Some(place);
            }
        }
        topmost.filter(|place| !self.around(place).any(|outer| outer.is_dragged_past((x, y))))
    }

    /// `place`, and what it is in, from the inside out.
    pub fn around<'a>(&'a self, place: &'a Place) -> impl Iterator<Item = &'a Place> {
        std::iter::successors(Some(place), |inner| self.drawn.get(inner.parent?))
    }

    /// What is in `outer`, or over it, in reading order.
    fn under(&self, outer: &Place) -> impl Iterator<Item = &Place> {
        let inner = self.drawn.iter().skip(outer.at + 1);
        let outer = outer.at;
        inner.take_while(move |place| place.parent.is_some_and(|parent| parent >= outer))
    }

    /// The blocks in `outer`, or over it, in reading order.
    pub(crate) fn blocks_in<'a>(&'a self, outer: &'a Place) -> Vec<(Block, &'a Draws)> {
        std::iter::once(outer).chain(self.under(outer)).filter_map(|p| Some((p.block?, &p.draws))).collect()
    }

    /// The nodes `outer` holds itself, without its floats.
    pub fn nodes_of(&self, outer: &Place) -> impl Iterator<Item = &Place> {
        let (parent, layer) = (outer.at, outer.layer);
        self.under(outer).filter(move |place| place.parent == Some(parent) && place.layer == layer)
    }

    /// Whether `place` is drawn on the card of what it is in, and has none of
    /// its own.
    pub fn is_on_card(&self, place: &Place) -> bool {
        self.around(place).nth(1).is_some_and(|outer| outer.draws.card)
    }

    /// Where the rows of the list `place`, at `spot`, are drawn, as wide as
    /// its slot: in from the card's ends, where the card is its own.
    pub fn list_view(&self, place: &Place, spot: Spot) -> Rect {
        let padding = if self.is_on_card(place) { 0.0 } else { CARD_PADDING };
        let inner = spot.content.inset(padding, 0.0, padding, 0.0);
        Rect { y: inner.y, h: inner.h, ..spot.slot }
    }

    /// Whether `at` is over column `id`.
    pub fn over(&self, id: &str, at: (f32, f32)) -> bool {
        self.at(at).is_some_and(|place| self.around(place).any(|place| place.id.as_str() == id))
    }

    /// The side of column `id` that is dragged to widen it.
    pub fn edge(&self, id: &str) -> Option<f32> {
        let slot = self.spot(id)?.slot;
        Some(if self.at_right(id) { slot.x } else { slot.right() })
    }

    /// How wide column `id` is with its edge at `x`.
    pub fn width_at(&self, id: &str, x: f32) -> Option<f32> {
        self.get(id)?.length_at((x, 0.0))
    }

    /// Whether column `id` is dragged by its left side.
    pub fn at_right(&self, id: &str) -> bool {
        self.get(id).is_some_and(|place| place.draws.edge == Some(Side::Left))
    }
}
