//! How much of a window its folding blocks take, the sidebar the first of
//! them (the owner, 2026-11-27): the person's choice, a full column at its
//! width or folded, held back where the window is narrow so the panes keep
//! room for a narrow settings card, down to the column's least, then folded.
//! Worked out from the choice and the window each time it's asked, never
//! stored, so the choice `window-state.json` keeps is never written over:
//! widening the window brings the chosen width back.

use super::Workspace;
use super::windows::{Change, WindowState};
use crate::model::blocks::{Node, NodeId, WithoutRoom};
pub use crate::model::blocks::{SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN};
use crate::model::layout_card::Asked;
use std::sync::Arc;

/// Dragged to less than this share of its least, a node that folds is folded.
const FOLDED_UNDER: f32 = 0.8;

/// The sidebar as a window shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShownSidebar {
    /// The full sidebar, this wide.
    Full(f32),
    /// The 44 px rail.
    Rail,
    /// Its layout has none.
    Absent,
}

impl ShownSidebar {
    /// The full sidebar's width; none for the rail.
    pub fn width(self) -> Option<f32> {
        match self {
            ShownSidebar::Full(width) => Some(width),
            ShownSidebar::Rail | ShownSidebar::Absent => None,
        }
    }
}

impl Workspace {
    /// The sidebar the current window shows.
    pub fn sidebar_shown(&self) -> ShownSidebar {
        self.sidebar_shown_in(self.win())
    }

    /// The sidebar `window` shows: the chosen width while that leaves the
    /// panes their least, else what does, down to its least; narrower, the
    /// rail, or the least width while the person asked for the sidebar there.
    fn sidebar_shown_in(&self, window: &WindowState) -> ShownSidebar {
        let tree = self.tree_in(window);
        let Some(sidebar) = tree.sidebar() else { return ShownSidebar::Absent };
        let places = self.places_with(window, sidebar, window.change_of(sidebar));
        match places.get(&sidebar.id) {
            None => ShownSidebar::Absent,
            Some(place) => place.open().map_or(ShownSidebar::Rail, |spot| ShownSidebar::Full(spot.slot.w)),
        }
    }

    /// The node of the current window's tree that is its sidebar: what ⌘B
    /// folds and unfolds.
    pub fn sidebar_node(&self) -> Option<NodeId> {
        self.tree().sidebar().map(|node| node.id.clone())
    }

    /// ⌘B: the full sidebar becomes the rail, and the rail
    /// the full sidebar.
    pub(super) fn toggle_sidebar(&mut self) {
        match self.sidebar_shown() {
            ShownSidebar::Full(_) => self.close_sidebar(),
            ShownSidebar::Rail => self.open_sidebar(),
            ShownSidebar::Absent => drop(self.place_for(Asked::sidebar())),
        }
    }

    /// The person asked for the full sidebar (⌘B, a click on the rail).
    pub fn open_sidebar(&mut self) {
        if let Some(sidebar) = self.sidebar_node() {
            self.unfold(&sidebar);
        }
    }

    /// The person chose the rail (⌘B).
    pub fn close_sidebar(&mut self) {
        if let Some(sidebar) = self.sidebar_node() {
            self.fold(&sidebar);
        }
    }

    /// The person asked for `node` unfolded: shown, at its least length where
    /// the window has no room for it, until it is folded or the window has.
    pub fn unfold(&mut self, node: &NodeId) {
        self.change_node(node, |change| change.folded = Some(false));
        if self.outside().get(node).is_some_and(|place| place.folded) {
            self.change_node(node, |change| change.held = true);
        }
    }

    /// The person folded `node`.
    pub fn fold(&mut self, node: &NodeId) {
        self.change_node(node, |change| {
            change.folded = Some(true);
            change.held = false;
        });
    }

    /// The button that folds `node`, or a press on it folded.
    pub fn turn_fold(&mut self, node: &NodeId) {
        match self.outside().get(node).is_some_and(|place| place.folded) {
            true => self.unfold(node),
            false => self.fold(node),
        }
    }

    /// `stack` shows its `node`.
    pub fn turn_stack(&mut self, stack: NodeId, node: NodeId) {
        self.win_mut().turn(stack, node);
        self.layout_changed = true;
    }

    /// The side of `node` was dragged, to where it is `len` long: folded, it
    /// opens, and one that folds is folded well short of its least.
    pub fn drag_node(&mut self, node: &NodeId, len: f32) {
        let Some(found) = self.node(node) else { return };
        let folds = found.without_room == WithoutRoom::Fold && len < FOLDED_UNDER * found.least;
        let folded = self.outside().get(node).is_some_and(|place| place.folded);
        match (folds, folded) {
            (true, true) => return,
            (true, false) => return self.fold(node),
            (false, true) => self.unfold(node),
            (false, false) => {}
        }
        self.size_node(node, len);
    }

    /// `node` is `len` long, between its least and its most.
    pub fn size_node(&mut self, node: &NodeId, len: f32) {
        let Some(found) = self.node(node) else { return };
        let len = len.min(found.most).max(found.least);
        self.change_node(node, |change| change.len = Some(len));
    }

    /// The person changed `node`, if the current window's tree has it.
    pub(super) fn change_node(&mut self, node: &NodeId, change: impl FnOnce(&mut Change)) {
        let tree = self.tree();
        if let Some(found) = tree.walk().find(|n| n.id == *node) {
            self.win_mut().change(found, change);
            self.layout_changed = true;
        }
    }

    fn node(&self, id: &NodeId) -> Option<Node> {
        self.tree().walk().find(|node| node.id == *id).cloned()
    }

    /// The window was resized: once it has room for a node asked for in a
    /// narrower one, that follows the rule again, so a later narrowing folds
    /// it.
    pub(super) fn folds_after_resize(&mut self) {
        let tree: Arc<Node> = self.tree();
        for node in tree.walk() {
            let change = self.win().change_of(node);
            if !change.held {
                continue;
            }
            let places = self.places_with(self.win(), node, Change { held: false, ..change });
            if places.get(&node.id).is_some_and(|place| !place.folded) {
                self.win_mut().change(node, |change| change.held = false);
            }
        }
    }

    /// `state`'s word on a window's sidebar: what it shows, and the
    /// choice behind it.
    pub fn sidebar_json(&self, window: &WindowState) -> serde_json::Value {
        let shown = self.sidebar_shown_in(window);
        serde_json::json!({
            "visible": shown.width().is_some(),
            "width": shown.width(),
            "chosen": {"visible": window.sidebar_visible, "width": window.sidebar_width},
        })
    }
}

#[cfg(test)]
mod tests;
