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

    /// Whether `(x, y)` is in the slot of node `id`. A point outside the
    /// window, where a held pointer can be, counts as the nearest in it.
    pub fn over(&self, id: NodeId, (x, y): (f32, f32)) -> bool {
        let Some(whole) = self.drawn.first().and_then(|root| root.spot) else { return false };
        let nearest = |at: f32, start: f32, end: f32| at.min(end.next_down()).max(start);
        let x = nearest(x, whole.slot.x, whole.slot.right());
        let y = nearest(y, whole.slot.y, whole.slot.bottom());
        self.spot(id).is_some_and(|spot| spot.slot.contains(x, y))
    }
}
