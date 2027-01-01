//! What a tree's nodes ask for in one window, over what the tree says.

use super::{Block, NodeId, Spot};
use crate::model::layout::Rect;
use std::collections::HashMap;

/// What a node asks for in one window now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// It isn't shown.
    Closed,
    /// To be as long as its tree says.
    Usual,
    /// To be folded, whatever room there is.
    Folded,
    /// To be this long, between its least and its most.
    Chosen(f32),
    /// As [`Ask::Chosen`], and at its least where it has no room.
    Held(f32),
    /// All that its siblings' least leaves.
    Expanded,
    /// Its content is this long.
    Content(f32),
}

/// The room a column keeps for parts of its own, which no node of it has.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OwnParts {
    /// Over its first node, from its slot's top.
    pub top: f32,
    /// Under its last node, to its slot's bottom.
    pub bottom: f32,
}

/// What the nodes of a tree ask for in one window. One that asks for
/// nothing is as its tree says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Asks {
    of: HashMap<NodeId, Ask>,
    own: HashMap<NodeId, OwnParts>,
    turned: HashMap<NodeId, NodeId>,
    keep_clear: Option<Rect>,
}

impl Asks {
    /// `node` asks for `ask`.
    pub fn with(mut self, node: impl Into<NodeId>, ask: Ask) -> Asks {
        self.ask(node.into(), ask);
        self
    }

    /// `node` asks for `ask`, whatever it asked for before.
    pub fn ask(&mut self, node: NodeId, ask: Ask) {
        self.of.insert(node, ask);
    }

    /// `column` keeps room for `parts` of its own.
    pub fn keep(&mut self, column: NodeId, parts: OwnParts) {
        self.own.insert(column, parts);
    }

    /// A block that meets the window's buttons starts below them.
    /// The tab strip and stack switchers make room beside them.
    pub fn keep_clear_of(&mut self, buttons: Rect) {
        self.keep_clear = Some(buttons);
    }

    /// `stack` shows its `node`.
    pub fn turn(&mut self, stack: NodeId, node: NodeId) {
        self.turned.insert(stack, node);
    }

    /// What `node` asks for, if anything.
    pub fn of(&self, node: &NodeId) -> Option<Ask> {
        self.of.get(node).copied()
    }

    pub(super) fn own_parts(&self, column: &NodeId) -> Option<OwnParts> {
        self.own.get(column).copied()
    }

    /// Where a `block` at `spot` draws, clear of the window's own buttons.
    pub(super) fn cleared(&self, block: Block, Spot { content, .. }: Spot) -> Rect {
        // A short sibling can leave the next block partly under the buttons.
        let under = |buttons: &Rect| {
            let overlap = content.shared(*buttons);
            overlap.w > 0.0 && overlap.h > 0.0
        };
        match self.keep_clear.filter(under) {
            Some(_) if block == Block::Tabs => self.beside_buttons(content),
            Some(buttons) => Rect { y: buttons.bottom(), h: (content.bottom() - buttons.bottom()).max(0.0), ..content },
            _ => content,
        }
    }

    pub(super) fn beside_buttons(&self, band: Rect) -> Rect {
        let Some(buttons) = self.keep_clear else { return band };
        if band.y >= buttons.bottom() || band.x >= buttons.right() {
            return band;
        }
        Rect { x: buttons.right(), w: (band.right() - buttons.right()).max(0.), ..band }
    }

    pub(super) fn turned(&self, stack: &NodeId) -> Option<&NodeId> {
        self.turned.get(stack)
    }
}
