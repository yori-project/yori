//! A drag starts with both solved allocations. The slot only locates the handle.
use super::parent;
use super::{Holds, Node, NodeId, Side, Workspace};
use crate::model::blocks::{Length, Places, Spot};
use crate::model::layouts::editor::{Edit, MAX_SIZE, Property, Resize, ResizePreview};

#[derive(Clone)]
pub(super) struct Divider {
    pub side: Side,
    first: Allocation,
    second: Allocation,
}

#[derive(Clone)]
struct Allocation {
    id: NodeId,
    given: f32,
    gap: f32,
    least: f32,
    most: f32,
    rest: bool,
    below: Option<f32>,
}

impl Divider {
    pub fn at(w: &Workspace, places: &Places, node: &Node, side: Side) -> Option<Self> {
        let (_, other) = visible(w, places, node).into_iter().find(|(edge, _)| *edge == side)?;
        let selected = Allocation::new(w, node, places.get(&node.id)?.open()?, side);
        let neighbour = Allocation::new(w, other, places.get(&other.id)?.open()?, side);
        let (first, second) = if before(side) { (neighbour, selected) } else { (selected, neighbour) };
        Some(Self { side, first, second })
    }

    pub fn drag(&self, w: &Workspace, motion: (f32, f32)) -> Option<(ResizePreview, Edit)> {
        let requested = self.clamped_delta(motion)?;
        let (delta, edit) = self.resize(requested);
        let pixels = self.preview_pixels(w, delta)?;
        Some((ResizePreview { side: self.side, delta, pixels }, edit))
    }

    fn clamped_delta(&self, (dx, dy): (f32, f32)) -> Option<f32> {
        let (a, b) = (&self.first, &self.second);
        let low = (a.least - a.given).max(b.given - b.most);
        let high = (a.most - a.given).min(b.given - b.least);
        if low > high {
            return None;
        }
        let d = if across(self.side) { dx } else { dy };
        Some(d.clamp(low, high))
    }

    fn resize(&self, delta: f32) -> (f32, Edit) {
        let (a, b) = (&self.first, &self.second);
        if a.rest && (!b.rest || before(self.side)) {
            let second = b.resized(-delta);
            return (b.given - second.1 - b.gap, single(second));
        }
        // Round the divider once so half pixels cannot grow the pair.
        let first = a.resized(delta);
        let shift = first.1 + a.gap - a.given;
        let edit = if b.rest { single(first) } else { Edit::ResizePair { first, second: b.resized(-shift) } };
        (shift, edit)
    }

    fn preview_pixels(&self, w: &Workspace, delta: f32) -> Option<f32> {
        let (selected, neighbour, growth) =
            if before(self.side) { (&self.second, &self.first, -delta) } else { (&self.first, &self.second, delta) };
        if selected.rest && !neighbour.rest {
            // Other Rest blocks can share the room released by the neighbour.
            let solved = w.places_after_resize(&neighbour.id, neighbour.given - growth);
            return Some(file_pixels(given(solved.get(&selected.id)?.open()?, self.side), selected.gap));
        }
        Some(file_pixels(selected.given + growth, selected.gap))
    }
}

impl Allocation {
    fn new(w: &Workspace, node: &Node, spot: Spot, side: Side) -> Self {
        Self {
            id: node.id.clone(),
            given: given(spot, side),
            gap: node.size_gap,
            least: node.least.max(1. + node.size_gap),
            most: node.most.min(MAX_SIZE + node.size_gap),
            rest: matches!(w.inspected_size(node), Length::Rest(_)),
            below: node.narrowed_below(w.win().window.0),
        }
    }

    fn resized(&self, delta: f32) -> Resize {
        (self.id.clone(), file_pixels(self.given + delta, self.gap), self.below)
    }
}

fn single((id, px, below): Resize) -> Edit {
    Edit::Change { id, field: Property::Dragged(px), below }
}

fn before(side: Side) -> bool {
    matches!(side, Side::Left | Side::Top)
}

pub(super) fn across(side: Side) -> bool {
    matches!(side, Side::Left | Side::Right)
}

fn given(spot: Spot, side: Side) -> f32 {
    match side {
        Side::Left | Side::Right => spot.within.w,
        Side::Top | Side::Bottom => spot.within.h,
    }
}

pub(super) fn fixed(w: &Workspace, places: &Places, node: &Node) -> Option<f32> {
    let side = super::add_side(w, node);
    let spot = places.get(&node.id)?.open()?;
    Some(file_pixels(given(spot, side), node.size_gap))
}

fn file_pixels(given: f32, gap: f32) -> f32 {
    (given - gap).round().clamp(1., MAX_SIZE)
}

pub(super) fn visible<'a>(w: &'a Workspace, places: &Places, node: &Node) -> Vec<(Side, &'a Node)> {
    let placed = |n: &Node| places.spot(&n.id).is_some_and(|s| s.slot.w > 0. && s.slot.h > 0.);
    let shares = |n: &Node| places.get(&n.id).is_some_and(|p| !p.covering && p.open().is_some());
    if !placed(node) || !shares(node) {
        return vec![];
    }
    // A rail or covering panel still separates the blocks on either side.
    neighbours(w, node, placed).into_iter().filter(|(_, n)| shares(n)).collect()
}

pub(super) fn neighbours<'a>(w: &'a Workspace, node: &Node, include: impl Fn(&Node) -> bool) -> Vec<(Side, &'a Node)> {
    let Some(parent) = parent(w, node) else { return vec![] };
    let (before, after) = match parent.holds {
        Holds::Row(_) => (Side::Left, Side::Right),
        Holds::Column(_) => (Side::Top, Side::Bottom),
        _ => return vec![],
    };
    let siblings = parent.nodes();
    let Some(index) = siblings.iter().position(|n| n.id == node.id) else { return vec![] };
    let mut sides = vec![];
    if let Some(n) = siblings[..index].iter().rfind(|n| include(n)) {
        sides.push((before, n));
    }
    if let Some(n) = siblings[index + 1..].iter().find(|n| include(n)) {
        sides.push((after, n));
    }
    sides
}
