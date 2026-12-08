//! A tab's panes as a binary tree of splits, and its geometry: each pane's
//! rectangle and each divider.

use super::{Axis, PaneId, Rect};

/// A tab's panes: one pane, or a split of two parts.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// One pane.
    Pane(PaneId),
    /// Two parts, `first` left of (or above) `second`.
    Split {
        /// Which way the parts sit.
        axis: Axis,
        /// The first part's share of the space, between 0 and 1.
        ratio: f32,
        /// Left or top.
        first: Box<Node>,
        /// Right or bottom.
        second: Box<Node>,
    },
}

/// Which part of a split, on the way from a tab's root to a node.
pub type Path = Vec<bool>;

/// The gap between two parts of a split: the handle that drags it.
#[derive(Debug, Clone, PartialEq)]
pub struct Divider {
    /// The split it belongs to: from the root, `false` for first, `true` for second.
    pub path: Path,
    /// The split's axis.
    pub axis: Axis,
    /// The gap itself.
    pub rect: Rect,
    /// The whole split's area, to turn a pointer position into a ratio.
    pub area: Rect,
}

impl Node {
    /// Every pane, left to right in the tree.
    pub fn panes(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Pane(p) => out.push(*p),
            Node::Split { first, second, .. } => {
                first.collect(out);
                second.collect(out);
            }
        }
    }

    /// Whether `pane` is in this node.
    pub fn contains(&self, pane: PaneId) -> bool {
        match self {
            Node::Pane(p) => *p == pane,
            Node::Split { first, second, .. } => first.contains(pane) || second.contains(pane),
        }
    }

    /// The two parts' areas of a split of `area` with `gap` between them.
    pub fn split_area(axis: Axis, ratio: f32, area: Rect, gap: f32) -> (Rect, Rect) {
        match axis {
            Axis::Right => {
                let avail = (area.w - gap).max(0.0);
                let a = (avail * ratio).round();
                (Rect::new(area.x, area.y, a, area.h), Rect::new(area.x + a + gap, area.y, avail - a, area.h))
            }
            Axis::Down => {
                let avail = (area.h - gap).max(0.0);
                let a = (avail * ratio).round();
                (Rect::new(area.x, area.y, area.w, a), Rect::new(area.x, area.y + a + gap, area.w, avail - a))
            }
        }
    }

    /// Each pane's rectangle, in tree order.
    pub fn rects(&self, area: Rect, gap: f32) -> Vec<(PaneId, Rect)> {
        let mut out = Vec::new();
        self.place(area, gap, &mut out);
        out
    }

    fn place(&self, area: Rect, gap: f32, out: &mut Vec<(PaneId, Rect)>) {
        match self {
            Node::Pane(p) => out.push((*p, area)),
            Node::Split { axis, ratio, first, second } => {
                let (a, b) = Node::split_area(*axis, *ratio, area, gap);
                first.place(a, gap, out);
                second.place(b, gap, out);
            }
        }
    }

    /// Every divider, outermost first.
    pub fn dividers(&self, area: Rect, gap: f32) -> Vec<Divider> {
        let mut out = Vec::new();
        self.find_dividers(area, gap, &mut Vec::new(), &mut out);
        out
    }

    fn find_dividers(&self, area: Rect, gap: f32, path: &mut Path, out: &mut Vec<Divider>) {
        if let Node::Split { axis, ratio, first, second } = self {
            let (a, b) = Node::split_area(*axis, *ratio, area, gap);
            let rect = match axis {
                Axis::Right => Rect::new(a.right(), area.y, gap, area.h),
                Axis::Down => Rect::new(area.x, a.bottom(), area.w, gap),
            };
            out.push(Divider { path: path.clone(), axis: *axis, rect, area });
            path.push(false);
            first.find_dividers(a, gap, path, out);
            path.pop();
            path.push(true);
            second.find_dividers(b, gap, path, out);
            path.pop();
        }
    }

    /// The node at `path`.
    pub fn at_mut(&mut self, path: &[bool]) -> Option<&mut Node> {
        let Some((&side, rest)) = path.split_first() else { return Some(self) };
        match self {
            Node::Pane(_) => None,
            Node::Split { first, second, .. } => if side { second } else { first }.at_mut(rest),
        }
    }

    /// Put `new` beside `target` (right of it or below it); `false` if
    /// `target` isn't here.
    pub fn split(&mut self, target: PaneId, axis: Axis, new: PaneId) -> bool {
        match self {
            Node::Pane(p) if *p == target => {
                *self = Node::Split {
                    axis,
                    ratio: 0.5,
                    first: Box::new(Node::Pane(target)),
                    second: Box::new(Node::Pane(new)),
                };
                true
            }
            Node::Pane(_) => false,
            Node::Split { first, second, .. } => first.split(target, axis, new) || second.split(target, axis, new),
        }
    }

    /// Take `target` out; its sibling takes the split's place. `None` when
    /// this node was `target` itself (nothing is left).
    pub fn remove(self, target: PaneId) -> Option<Node> {
        match self {
            Node::Pane(p) if p == target => None,
            Node::Pane(p) => Some(Node::Pane(p)),
            Node::Split { axis, ratio, first, second } => {
                match ((*first).clone().remove(target), (*second).clone().remove(target)) {
                    (None, rest) | (rest, None) => rest,
                    (Some(first), Some(second)) => {
                        Some(Node::Split { axis, ratio, first: Box::new(first), second: Box::new(second) })
                    }
                }
            }
        }
    }
}
