//! Preserve future layout changes within the window's shared budget.

use super::{OrUnknown, SavedAppWindow};

pub(super) fn carry(window: &mut SavedAppWindow, old: &SavedAppWindow, notes: &mut Vec<String>) {
    // A change only a later release can read.
    let unread = old.layout_changes.iter().filter(|change| matches!(change, OrUnknown::Unknown(_)));
    let missing: Vec<_> = unread.filter(|change| !window.layout_changes.contains(change)).cloned().collect();
    window.layout_changes.extend(missing);
    retain_changes(window, notes);
}

/// Evict the oldest understood changes first so a newer release can still
/// recover its settings. Report even an input made entirely of excess unknowns.
fn retain_changes(window: &mut SavedAppWindow, notes: &mut Vec<String>) {
    use crate::model::layouts::MOST_CHANGES;
    let changes = &mut window.layout_changes;
    let mut excess = changes.len().saturating_sub(MOST_CHANGES);
    changes.retain(|entry| {
        if excess == 0 || matches!(entry, OrUnknown::Unknown(_)) {
            return true;
        }
        excess -= 1;
        false
    });
    if excess > 0 {
        changes.drain(..excess);
        notes.push(format!("window {} exceeded the limit by {excess} unknown layout changes", window.id));
    }
}
