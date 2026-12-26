use super::{PaneMenu, PaneMenuAction, PaneMenuItem, PaneMenuRows};

/// Keyboard selection follows an action, except in positional port menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneMenuSelection {
    /// A terminal action whose row can move as the menu changes.
    Action(PaneMenuAction),
    /// A port row, clamped when fewer ports remain.
    Row(usize),
}

impl PaneMenuSelection {
    /// Resolve a captured action or port position against the current rows.
    pub fn index(&self, items: &[PaneMenuItem]) -> Option<usize> {
        match self {
            Self::Action(action) => items.iter().position(|item| item.action == *action),
            Self::Row(index) => (*index < items.len()).then_some(*index),
        }
    }
}

impl PaneMenu {
    /// The selected row now, or none once the selected action disappears.
    pub fn selected_index(&self, items: &[PaneMenuItem]) -> Option<usize> {
        self.selected.as_ref()?.index(items)
    }

    /// Capture the identity of a drawn or keyboard-selected row.
    pub fn selection(&self, index: usize, item: &PaneMenuItem) -> PaneMenuSelection {
        match self.rows {
            PaneMenuRows::Ports => PaneMenuSelection::Row(index),
            _ => PaneMenuSelection::Action(item.action.clone()),
        }
    }

    pub(super) fn select(&mut self, index: usize, items: &[PaneMenuItem]) {
        self.selected = Some(self.selection(index, &items[index]));
    }
}
