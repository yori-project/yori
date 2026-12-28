//! Where each block went.

use super::{Block, Holds, Node, NodeId};
use crate::model::layout::Rect;

/// Where a node is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Its part of the window, margins included: the slots of a node's own
    /// nodes tile it, but for one that covers another and for the parts a
    /// column keeps to itself. What the pointer asks for.
    pub slot: Rect,
    /// Where it draws.
    pub content: Rect,
}

/// A node of the tree in one window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The node.
    pub id: NodeId,
    /// What it draws, unless it is a row or a column.
    pub block: Option<Block>,
    /// Its kind's name in automation's `state`.
    pub kind: &'static str,
    /// Where it is: none inside a folded column.
    pub spot: Option<Spot>,
    /// It is folded, or in a column that is.
    pub folded: bool,
}

/// A window's nodes as placed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Places {
    /// In the order drawn, each row and column before what is in it.
    pub drawn: Vec<Place>,
    /// Those that closed, having no room.
    pub closed: Vec<NodeId>,
}

impl Place {
    pub(super) fn of(node: &Node, spot: Option<Spot>, folded: bool) -> Place {
        let block = match node.holds {
            Holds::Block(block) => Some(block),
            Holds::Row(_) | Holds::Column(_) => None,
        };
        Place { id: node.id, block, kind: node.kind(), spot, folded }
    }
}

impl Places {
    /// The node `id`, if it is shown.
    pub fn get(&self, id: NodeId) -> Option<&Place> {
        self.drawn.iter().find(|place| place.id == id)
    }

    /// Where the node `id` is, if it is placed.
    pub fn spot(&self, id: NodeId) -> Option<Spot> {
        self.get(id)?.spot
    }

    /// Whether `(x, y)` is over column `id`, at one of the window's sides. A
    /// held pointer can be outside the window: over it, under it and past the
    /// column's own side are still the column's.
    pub fn over(&self, id: NodeId, (x, y): (f32, f32)) -> bool {
        let Some(slot) = self.spot(id).map(|spot| spot.slot) else { return false };
        let whole = self.drawn.first().and_then(|root| root.spot).map_or(slot, |root| root.slot);
        let across = if self.at_right(id) { x >= slot.x } else { x < slot.right() };
        let nearest = y.min(whole.bottom().next_down()).max(whole.y);
        across && (slot.y..slot.bottom()).contains(&nearest)
    }

    /// The side of column `id` that is dragged to widen it: the one that
    /// isn't the window's own.
    pub fn edge(&self, id: NodeId) -> Option<f32> {
        let slot = self.spot(id)?.slot;
        Some(if self.at_right(id) { slot.x } else { slot.right() })
    }

    /// How wide column `id` is with its edge at `x`.
    pub fn width_at(&self, id: NodeId, x: f32) -> Option<f32> {
        let slot = self.spot(id)?.slot;
        Some(if self.at_right(id) { slot.right() - x } else { x - slot.x })
    }

    /// Whether column `id` is at the window's right.
    pub fn at_right(&self, id: NodeId) -> bool {
        self.spot(id).is_some_and(|spot| spot.slot.x > 0.0)
    }
}
