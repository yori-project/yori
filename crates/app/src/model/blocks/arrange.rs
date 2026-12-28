//! Placing a tree's nodes in a window: first how long each is along its
//! parent (`lengths`), then where each starts.

mod lengths;

use super::{Ask, Asks, Holds, Length, Node, NodeId, OwnParts, Place, Places, Sides, Spot};
use crate::model::layout::Rect;
use lengths::{Given, lengths};

/// Place `tree` in a window of `size`, but for what is in a column whose
/// nodes are as long as their content ([`Length::Content`]): that is
/// [`arrange_inside`]'s, once their content is known.
pub fn arrange(tree: &Node, size: (f32, f32), asks: &Asks) -> Places {
    let whole = Rect::new(0.0, 0.0, size.0.max(0.0), size.1.max(0.0));
    let mut places = Places::default();
    let spot = Spot { slot: whole, content: inset(whole, tree.inset) };
    place(tree, spot, asks, &mut places);
    places
}

/// Place what is in `column` of `tree`, which [`arrange`] placed, by what its
/// nodes ask for: nothing where it is folded.
pub fn arrange_inside(places: &mut Places, tree: &Node, column: NodeId, asks: &Asks) {
    let Some(node) = tree.find(column) else { return };
    let Some(at) = places.drawn.iter().position(|place| place.id == column && !place.folded) else { return };
    let Some(spot) = places.drawn[at].spot else { return };
    let mut inside = Places::default();
    place_nodes(node, spot, asks, &mut inside);
    places.drawn.splice(at + 1..at + 1, inside.drawn);
    places.closed.append(&mut inside.closed);
}

fn place(node: &Node, spot: Spot, asks: &Asks, places: &mut Places) {
    places.drawn.push(Place::of(node, Some(spot), false));
    let waits = node.nodes().iter().any(|inner| matches!(inner.size, Length::Content { .. }));
    if !waits {
        place_nodes(node, spot, asks, places);
    }
}

/// `node`, folded, and what is in it, which has no place then.
fn place_folded(node: &Node, spot: Option<Spot>, places: &mut Places) {
    places.drawn.push(Place::of(node, spot, true));
    for inner in node.nodes() {
        place_folded(inner, None, places);
    }
}

/// The nodes of the row or column `parent`, which is at `spot`.
fn place_nodes(parent: &Node, spot: Spot, asks: &Asks, places: &mut Places) {
    let axis = if matches!(parent.holds, Holds::Row(_)) { Axis::Across } else { Axis::Down };
    let room = Room::of(spot, axis, asks.own_parts(parent.id));
    let asking: Vec<&Node> = parent.nodes().iter().filter(|n| asks.of(n.id) != Some(Ask::Closed)).collect();
    let given = lengths(&asking, room.to_give(), asks);
    let closed = asking.iter().zip(&given).filter(|(_, given)| **given == Given::Closed);
    places.closed.extend(closed.map(|(node, _)| node.id));
    let placed: Vec<(&Node, Given)> =
        asking.into_iter().zip(given).filter(|(_, given)| *given != Given::Closed).collect();
    let starts = starts(&placed, &room);
    for (i, (node, given)) in placed.iter().enumerate() {
        let content = Span { start: starts[i], len: given.len() };
        let slot = slot_of(&placed, &starts, i, &room);
        // One held open is its least in a parent shorter than that too, and
        // runs out of it.
        let runs_out = matches!(asks.of(node.id), Some(Ask::Held(_)));
        let slot = axis.rect(if runs_out { slot } else { slot.within(axis.span(spot.slot)) }, spot.slot);
        let within = axis.rect(content, spot.content);
        match given {
            Given::Folded(folded) => {
                place_folded(node, Some(Spot { slot, content: inset(within, folded.inset) }), places)
            }
            _ => place(node, Spot { slot, content: inset(within, node.inset) }, asks, places),
        }
    }
}

/// What a row or column has for its nodes, along itself.
struct Room {
    /// What they share.
    content: Span,
    /// What their slots fill: the margins round it too.
    slots: Span,
    /// Kept over the last of them.
    over_last: f32,
}

impl Room {
    fn of(spot: Spot, axis: Axis, own: Option<OwnParts>) -> Room {
        let slots = axis.span(spot.slot);
        let Some(OwnParts { top, over_last }) = own else {
            return Room { content: axis.span(spot.content), slots, over_last: 0.0 };
        };
        let under = Span { start: slots.start + top, len: slots.len - top };
        Room { content: under, slots: under, over_last }
    }

    fn to_give(&self) -> f32 {
        (self.content.len - self.over_last).max(0.0)
    }
}

/// Where each of `placed` starts: from the room's start, but those after
/// the [`Length::Rest`] from its end, so in a window too short for them all
/// what stands at the foot still does.
fn starts(placed: &[(&Node, Given)], room: &Room) -> Vec<f32> {
    let from_start = from_start(placed);
    let mut starts = vec![room.content.start; placed.len()];
    let mut at = room.content.start;
    let mut first = true;
    for (i, (node, given)) in placed.iter().enumerate().take(from_start) {
        if given.covers() {
            continue;
        }
        at += if first { 0.0 } else { node.gap };
        starts[i] = at;
        at += given.len();
        first = false;
    }
    let mut end = room.content.end();
    for (i, (node, given)) in placed.iter().enumerate().skip(from_start).rev() {
        if given.covers() {
            starts[i] = (room.content.end() - given.len()).max(room.content.start);
            continue;
        }
        starts[i] = end - given.len();
        // Fitted to what is shared, so never over a part above it.
        if matches!(node.size, Length::Content { .. }) {
            starts[i] = starts[i].max(room.content.start);
        }
        end = starts[i] - node.gap - if i + 1 == placed.len() { room.over_last } else { 0.0 };
    }
    starts
}

/// The slot of the `i`th of `placed`: to where the next one starts, the
/// first and the last to the ends of the room's. One that covers its
/// neighbour is in no other's way.
fn slot_of(placed: &[(&Node, Given)], starts: &[f32], i: usize, room: &Room) -> Span {
    let takes = |j: &usize| !placed[*j].1.covers();
    let last = placed.len() - 1;
    if placed[i].1.covers() {
        return if i < from_start(placed) {
            Span::between(room.slots.start, starts[i] + placed[i].1.len())
        } else {
            Span::between(starts[i], room.slots.end())
        };
    }
    let start = if (0..i).any(|j| takes(&j)) { starts[i] } else { room.slots.start };
    let end = match (i + 1..placed.len()).find(takes) {
        Some(next) => starts[next] - if next == last { room.over_last } else { 0.0 },
        None => room.slots.end(),
    };
    Span::between(start, end)
}

/// How many of `placed` are placed from the start: up to the last that
/// shares what the others leave.
fn from_start(placed: &[(&Node, Given)]) -> usize {
    placed.iter().rposition(|(node, _)| matches!(node.size, Length::Rest(_))).map_or(placed.len(), |rest| rest + 1)
}

/// Along a row or a column.
#[derive(Debug, Clone, Copy)]
enum Axis {
    Across,
    Down,
}

/// Part of a row's width or a column's height.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: f32,
    len: f32,
}

impl Span {
    fn between(start: f32, end: f32) -> Span {
        Span { start, len: (end - start).max(0.0) }
    }

    fn end(self) -> f32 {
        self.start + self.len
    }

    /// The part of it in `outer`: nothing, at its near end, where it is past it.
    fn within(self, outer: Span) -> Span {
        let start = self.start.clamp(outer.start, outer.end());
        Span::between(start, self.end().min(outer.end()))
    }
}

impl Axis {
    /// `r` along this axis.
    fn span(self, r: Rect) -> Span {
        match self {
            Axis::Across => Span { start: r.x, len: r.w },
            Axis::Down => Span { start: r.y, len: r.h },
        }
    }

    /// `along` this axis, as wide or as high as `r` on the other.
    fn rect(self, along: Span, r: Rect) -> Rect {
        match self {
            Axis::Across => Rect::new(along.start, r.y, along.len, r.h),
            Axis::Down => Rect::new(r.x, along.start, r.w, along.len),
        }
    }
}

fn inset(r: Rect, by: Sides) -> Rect {
    r.inset(by.top, by.right, by.bottom, by.left)
}
