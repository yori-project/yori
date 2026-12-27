//! An entry moved a step up or down with the keys: past its neighbour, into
//! an open group beside it, and out of one at its end.

use crate::model::quick_actions::{Lifted, Placed, QuickActions, RowAt, Slot, Surface};
use std::collections::BTreeSet;

/// Which way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Towards the first.
    Up,
    /// Towards the last.
    Down,
}

impl QuickActions {
    /// Where one step takes `row` of `surface`, the groups in `shut` being
    /// closed; none where it stays.
    pub fn step_slot(&self, surface: Surface, row: &RowAt, way: Way, shut: &BTreeSet<String>) -> Option<Slot> {
        let list = self.items(surface, row.parent.as_deref());
        let at = self.index_of(surface, row)?;
        let next = match way {
            Way::Up => at.checked_sub(1),
            Way::Down => Some(at + 1).filter(|i| *i < list.len()),
        };
        let past = |index: usize| index + usize::from(way == Way::Down);
        let Some(next) = next else {
            let group = Placed::Action(row.parent.clone()?);
            let index = self.items(surface, None).iter().position(|p| *p == group)?;
            let out = Slot { parent: None, index: past(index) };
            return self.takes(surface, row, &out).then_some(out);
        };
        let inside = self.end_inside(&list[next], way, shut).filter(|slot| self.takes(surface, row, slot));
        Some(inside.unwrap_or(Slot { parent: row.parent.clone(), index: past(next) }))
    }

    /// The near end of the open group `placed`, coming from the side `way`
    /// leaves.
    fn end_inside(&self, placed: &Placed, way: Way, shut: &BTreeSet<String>) -> Option<Slot> {
        let Placed::Action(handle) = placed else { return None };
        if !self.is_group(placed) || shut.contains(handle) {
            return None;
        }
        let index = if way == Way::Down { 0 } else { self.items_of(placed).len() };
        Some(Slot { parent: Some(handle.clone()), index })
    }

    fn takes(&self, surface: Surface, row: &RowAt, slot: &Slot) -> bool {
        self.why_not(surface, &Lifted::Row(row.clone()), slot.parent.as_deref()).is_none()
    }
}

#[cfg(test)]
mod tests;
