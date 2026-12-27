//! Where each entry of a surface's list is: the one geometry it is drawn by
//! and dropped into.

use crate::model::layout::Rect;
use crate::model::quick_actions::{Placed, QuickActions, Slot, Surface};
use std::collections::BTreeSet;

/// A top-level entry's row.
pub(in super::super) const ROW: f32 = 42.0;
/// A row in a group.
const CHILD: f32 = 34.0;
/// Between top-level entries.
const GAP: f32 = 6.0;
/// The well's edge around the rows in it.
const WELL: f32 = 4.0;
/// "Add an action", under a group's rows, and alone in an empty one.
const FOOT: (f32, f32) = (32.0, 44.0);
/// What an empty surface says instead.
const EMPTY: f32 = 104.0;

/// The whole list.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::ui) struct ListLayout {
    /// Where it is.
    pub area: Rect,
    /// Its top-level entries, in order.
    pub blocks: Vec<Block>,
}

/// A top-level entry.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui) struct Block {
    /// Which.
    pub placed: Placed,
    /// All of it, the rows of an open group too.
    pub rect: Rect,
    /// Its own row.
    pub head: Rect,
    /// Whether it is a group.
    pub group: bool,
    /// An open group's rows.
    pub kids: Option<Kids>,
}

/// The rows of an open group.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui) struct Kids {
    /// The well they lie in.
    pub well: Rect,
    /// Each row.
    pub rows: Vec<(Placed, Rect)>,
    /// "Add an action", under them.
    pub foot: Rect,
}

impl Block {
    /// Its group's handle, if it is one.
    pub fn group_handle(&self) -> Option<&str> {
        match &self.placed {
            Placed::Action(handle) if self.group => Some(handle),
            _ => None,
        }
    }
}

impl ListLayout {
    /// `surface`'s list `width` wide with its top left at `(x, y)`, the
    /// groups in `shut` closed.
    pub(in super::super) fn new(
        file: &QuickActions,
        surface: Surface,
        shut: &BTreeSet<String>,
        (x, y, width): (f32, f32, f32),
    ) -> ListLayout {
        let mut top = y;
        let mut blocks = Vec::new();
        for placed in file.items(surface, None) {
            let block = block(file, shut, placed, Rect::new(x, top, width, ROW));
            top = block.rect.bottom() + GAP;
            blocks.push(block);
        }
        let height = if blocks.is_empty() { EMPTY } else { top - GAP - y };
        ListLayout { area: Rect::new(x, y, width, height), blocks }
    }

    /// The group known by `handle`.
    pub fn group(&self, handle: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.group_handle() == Some(handle))
    }

    /// The line at `slot`: from its left to its right, at the middle of the
    /// gap. None in a group with no rows, or a closed one.
    pub(in super::super) fn line_at(&self, slot: &Slot) -> Option<Rect> {
        let (rects, beyond): (Vec<Rect>, f32) = match &slot.parent {
            None => (self.blocks.iter().map(|b| b.rect).collect(), GAP / 2.0),
            Some(group) => (self.group(group)?.kids.as_ref()?.rows.iter().map(|(_, r)| *r).collect(), 0.0),
        };
        let (first, last) = (rects.first()?, rects.last()?);
        let y = match slot.index {
            0 => first.y - beyond,
            i if i >= rects.len() => last.bottom() + beyond,
            i => (rects[i - 1].bottom() + rects[i].y) / 2.0,
        };
        Some(Rect::new(first.x + 6.0, y - 1.5, first.w - 12.0, 3.0))
    }
}

fn block(file: &QuickActions, shut: &BTreeSet<String>, placed: &Placed, head: Rect) -> Block {
    let group = file.is_group(placed);
    let open = matches!(placed, Placed::Action(handle) if group && !shut.contains(handle));
    let kids = open.then(|| kids(file.items_of(placed), head));
    let bottom = kids.as_ref().map_or(head.bottom(), |k| k.well.bottom() + 6.0);
    Block { placed: placed.clone(), rect: Rect { h: bottom - head.y, ..head }, head, group, kids }
}

fn kids(items: &[Placed], head: Rect) -> Kids {
    let (x, width) = (head.x + 38.0, head.w - 44.0);
    let row = |y: f32, h: f32| Rect::new(x + WELL, y, width - 2.0 * WELL, h);
    let top = head.bottom() - 1.0;
    let rows: Vec<(Placed, Rect)> =
        items.iter().enumerate().map(|(i, p)| (p.clone(), row(top + WELL + i as f32 * CHILD, CHILD))).collect();
    let under = top + WELL + rows.len() as f32 * CHILD;
    let foot = row(under, if rows.is_empty() { FOOT.1 } else { FOOT.0 });
    Kids { well: Rect::new(x, top, width, foot.bottom() + WELL - top), rows, foot }
}
