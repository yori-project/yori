//! Placing a tree's nodes in a window: first how long each is along its
//! parent (`lengths`), then where each starts (`along`).

mod along;
mod lengths;
#[cfg(test)]
mod tests;

use super::{Ask, Asks, Float, Holds, Length, Near, Node, OwnParts, Place, Places, Sides, Spot, Stack};
use crate::model::layout::Rect;
use along::{Axis, Room, Span};
use lengths::{Given, lengths};

/// Place `tree` in a window of `size`. What is in a column whose nodes are as
/// long as their content ([`Length::Content`]) is placed once `asks` says how
/// long that is, and has no place until then. A hidden tree has no places.
pub fn arrange(tree: &Node, size: (f32, f32), asks: &Asks) -> Places {
    #[cfg(test)]
    crate::model::counted::count(|costs| &mut costs.arranged);
    let whole = Rect::new(0.0, 0.0, size.0.max(0.0), size.1.max(0.0));
    let mut arranging = Arranging { asks, places: Places::default(), layer: 0, layers: 0 };
    if asks.of(&tree.id) != Some(Ask::Closed) {
        arranging.place(tree, Spot { slot: whole, within: whole, content: inset(whole, tree.inset) }, None);
    }
    arranging.places
}

/// A window being arranged.
struct Arranging<'a> {
    asks: &'a Asks,
    places: Places,
    /// What the node being placed is drawn over: 0 for nothing but the
    /// window, and one more for each float.
    layer: u16,
    layers: u16,
}

impl Arranging<'_> {
    fn draw(&mut self, node: &Node, spot: Option<Spot>, parent: Option<usize>) -> usize {
        let at = self.places.drawn.len();
        self.places.drawn.push(Place { at, parent, layer: self.layer, ..Place::of(node, spot) });
        at
    }

    fn place(&mut self, node: &Node, spot: Spot, parent: Option<usize>) -> usize {
        let spot = Spot { content: node.block().map_or(spot.content, |block| self.asks.cleared(block, spot)), ..spot };
        let at = self.draw(node, Some(spot), parent);
        if let Holds::Stack(stack) = &node.holds {
            self.place_stacked(stack, node, at, spot);
        } else if !self.waits(node) {
            self.place_nodes(node, spot, at);
        }
        for float in &node.floats {
            self.place_float(float, spot.content, at);
        }
        at
    }

    /// Whether how long `parent`'s nodes are waits for a content not known yet.
    fn waits(&self, parent: &Node) -> bool {
        let unknown = |node: &Node| matches!(node.size, Length::Content { .. }) && self.asks.of(&node.id).is_none();
        parent.nodes().iter().any(unknown)
    }

    /// `node`, folded, and what is in it, which has no place then.
    fn place_folded(&mut self, node: &Node, spot: Option<Spot>, parent: usize) {
        let at = self.draw(node, spot, Some(parent));
        self.places.drawn[at].folded = true;
        for inner in node.nodes().iter().filter(|inner| self.asks.of(&inner.id) != Some(Ask::Closed)) {
            self.place_folded(inner, None, at);
        }
    }

    /// `node` and what is in it, which a stack doesn't show now.
    fn leave_out(&mut self, node: &Node, parent: usize) {
        let at = self.draw(node, None, Some(parent));
        for inner in node.nodes() {
            self.leave_out(inner, at);
        }
    }

    /// The nodes of the row or column `parent`, which is at `spot`.
    fn place_nodes(&mut self, parent: &Node, spot: Spot, at: usize) {
        let axis = if matches!(parent.holds, Holds::Row(_)) { Axis::Across } else { Axis::Down };
        let asks = self.asks;
        let room = Room::of(spot, axis, asks.own_parts(&parent.id));
        let asking: Vec<&Node> = parent.nodes().iter().filter(|n| asks.of(&n.id) != Some(Ask::Closed)).collect();
        let given = lengths(&asking, room.content.len.max(0.0), asks);
        for (node, _) in asking.iter().zip(&given).filter(|(_, given)| **given == Given::Closed) {
            self.places.closed.push(node.id.clone());
            let shown = node.walk().filter(|inner| asks.of(&inner.id) != Some(Ask::Closed));
            self.places.closed_blocks.extend(shown.filter_map(Node::block));
        }
        let placed: Vec<(&Node, Given)> =
            asking.into_iter().zip(given).filter(|(_, given)| *given != Given::Closed).collect();
        let starts = along::starts(&placed, &room);
        let slots = along::slots(&placed, &starts, &room);
        for (i, (node, given)) in placed.iter().enumerate() {
            // One held open is its least in a parent shorter than that too, and
            // runs out of it.
            let runs_out = matches!(asks.of(&node.id), Some(Ask::Held(_)));
            let slot = if runs_out { slots[i] } else { slots[i].within(axis.span(spot.slot)) };
            let slot = axis.rect(slot, spot.slot);
            let within = axis.rect(Span { start: starts[i], len: given.len() }, spot.content);
            match given {
                Given::Folded(folded) => {
                    self.place_folded(node, Some(Spot { slot, within, content: inset(within, folded.inset) }), at)
                }
                _ => {
                    let child = self.place(node, Spot { slot, within, content: inset(within, node.inset) }, Some(at));
                    self.places.drawn[child].covering = given.covers();
                }
            }
        }
    }

    /// The one node of `stack` that is shown, under or over its switcher.
    fn place_stacked(&mut self, stack: &Stack, parent: &Node, at: usize, spot: Spot) {
        let open: Vec<&Node> = stack.nodes.iter().filter(|n| self.asks.of(&n.id) != Some(Ask::Closed)).collect();
        let shown = self.asks.turned(&parent.id).or(stack.first.as_ref());
        let shown = open.iter().find(|n| Some(&n.id) == shown).or(open.first()).map(|n| n.id.clone());
        let (switcher, under) = stack.switcher.split(spot.content);
        self.places.drawn[at].switcher = switcher.map(|band| self.asks.beside_buttons(band));
        for node in open {
            if Some(&node.id) == shown.as_ref() {
                let slot = if switcher.is_some() { under } else { spot.slot };
                self.place(node, Spot { slot, within: under, content: inset(under, node.inset) }, Some(at));
            } else {
                self.leave_out(node, at);
            }
        }
    }

    /// `float` in `over`, the content of the node it floats over.
    fn place_float(&mut self, float: &Float, over: Rect, parent: usize) {
        if self.asks.of(&float.node.id) == Some(Ask::Closed) {
            return;
        }
        let below = self.layer;
        self.layers += 1;
        self.layer = self.layers;
        let (w, h) = (float.width.of(over.w), float.height.of(over.h));
        let slot = Rect::new(
            near(float.at.0, float.from.0, over.x, over.w, w),
            near(float.at.1, float.from.1, over.y, over.h, h),
            w,
            h,
        );
        self.place(&float.node, Spot { slot, within: slot, content: inset(slot, float.node.inset) }, Some(parent));
        self.layer = below;
    }
}

/// Where something `len` long starts in the `room` from `start`: `from` in
/// from the side it is near, and never out of the room.
fn near(side: Near, from: f32, start: f32, room: f32, len: f32) -> f32 {
    let over = room - len;
    let at = match side {
        Near::Start => from,
        Near::Middle => over / 2.0 + from,
        Near::End => over - from,
    };
    start + at.min(over).max(0.0)
}

fn inset(r: Rect, by: Sides) -> Rect {
    r.inset(by.top, by.right, by.bottom, by.left)
}
