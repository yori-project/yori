//! Where each node of a row or a column starts along it, and how far its
//! slot reaches.

use super::{Given, Length, Node, OwnParts, Rect, Spot};

/// What a row or column has for its nodes, along itself.
pub(super) struct Room {
    /// What they share.
    pub(super) content: Span,
    /// What their slots fill: the margins round it too.
    slots: Span,
}

impl Room {
    pub(super) fn of(spot: Spot, axis: Axis, own: Option<OwnParts>) -> Room {
        let slots = axis.span(spot.slot);
        let Some(OwnParts { top, bottom }) = own else {
            return Room { content: axis.span(spot.content), slots };
        };
        let between = Span { start: slots.start + top, len: slots.len - top - bottom };
        Room { content: between, slots: between }
    }
}

/// Where each of `placed` starts: from the room's start, but those after
/// the last [`Length::Rest`] from its end, so in a window too short for them
/// all what stands at the foot still does.
pub(super) fn starts(placed: &[(&Node, Given)], room: &Room) -> Vec<f32> {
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
        end = starts[i] - node.gap;
    }
    starts
}

/// The slot of each of `placed`: to where the next one starts, the first and
/// the last to the ends of the room's. One that covers its neighbour is in no
/// other's way.
pub(super) fn slots(placed: &[(&Node, Given)], starts: &[f32], room: &Room) -> Vec<Span> {
    let from_start = from_start(placed);
    let first = placed.iter().position(|(_, given)| !given.covers());
    let mut slots = vec![Span { start: room.slots.start, len: 0.0 }; placed.len()];
    let mut end = room.slots.end();
    for (i, (_, given)) in placed.iter().enumerate().rev() {
        slots[i] = match given.covers() {
            true if i < from_start => Span::between(room.slots.start, starts[i] + given.len()),
            true => Span::between(starts[i], room.slots.end()),
            false => Span::between(if Some(i) == first { room.slots.start } else { starts[i] }, end),
        };
        end = if given.covers() { end } else { starts[i] };
    }
    slots
}

/// How many of `placed` are placed from the start: up to the last that
/// shares what the others leave.
fn from_start(placed: &[(&Node, Given)]) -> usize {
    placed.iter().rposition(|(node, _)| matches!(node.size, Length::Rest(_))).map_or(placed.len(), |rest| rest + 1)
}

/// Along a row or a column.
#[derive(Debug, Clone, Copy)]
pub(super) enum Axis {
    Across,
    Down,
}

/// Part of a row's width or a column's height.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    pub(super) start: f32,
    pub(super) len: f32,
}

impl Span {
    fn between(start: f32, end: f32) -> Span {
        Span { start, len: (end - start).max(0.0) }
    }

    pub(super) fn end(self) -> f32 {
        self.start + self.len
    }

    /// The part of it in `outer`: nothing, at its near end, where it is past it.
    pub(super) fn within(self, outer: Span) -> Span {
        let start = self.start.clamp(outer.start, outer.end().max(outer.start));
        Span::between(start, self.end().min(outer.end()))
    }
}

impl Axis {
    /// `r` along this axis.
    pub(super) fn span(self, r: Rect) -> Span {
        match self {
            Axis::Across => Span { start: r.x, len: r.w },
            Axis::Down => Span { start: r.y, len: r.h },
        }
    }

    /// `along` this axis, as wide or as high as `r` on the other.
    pub(super) fn rect(self, along: Span, r: Rect) -> Rect {
        match self {
            Axis::Across => Rect::new(along.start, r.y, along.len, r.h),
            Axis::Down => Rect::new(r.x, along.start, r.w, along.len),
        }
    }
}
