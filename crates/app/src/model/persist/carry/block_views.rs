//! Preserve later versions' fields by block and by layout, even after a reorder.

use super::super::{SavedPanes, SavedTerminal};
use super::Keyed;

impl Keyed for SavedTerminal {
    fn same_key(&self, other: &Self) -> bool {
        self.chosen == other.chosen
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other.clone_from(&last.other);
    }
}

impl Keyed for SavedPanes {
    fn same_key(&self, other: &Self) -> bool {
        self.layout == other.layout
    }

    fn carry(&mut self, last: &Self, notes: &mut Vec<String>) {
        self.other.clone_from(&last.other);
        for (node, tab) in &mut self.shown {
            if let Some(before) = last.shown.get(node).filter(|before| tab.same_key(before)) {
                tab.carry(before, notes);
            }
        }
    }
}

impl Keyed for super::super::SavedTurn {
    fn same_key(&self, other: &Self) -> bool {
        self.layout == other.layout && self.stack == other.stack
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other.clone_from(&last.other);
    }
}
