//! Preserve later versions' fields by block and by layout, even after a reorder.

use super::super::{SavedPanes, SavedTerminal};
use super::Keyed;
use crate::model::layouts::names;

impl Keyed for SavedTerminal {
    fn same_key(&self, other: &Self) -> bool {
        match (&self.chosen, &other.chosen) {
            (Some((layout, node)), Some((name, id))) => node == id && names::same(layout, name),
            (None, None) => true,
            _ => false,
        }
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other.clone_from(&last.other);
    }
}

impl Keyed for SavedPanes {
    fn same_key(&self, other: &Self) -> bool {
        names::same(&self.layout, &other.layout)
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
        names::same(&self.layout, &other.layout) && self.stack == other.stack
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other.clone_from(&last.other);
    }
}
