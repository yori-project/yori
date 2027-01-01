//! Each group owns its tab. The strip follows the active group, even when empty.

use super::{Layout, PaneId, Tab, TabId, WindowId};
use crate::model::blocks::NodeId;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(crate) struct Groups {
    pub name: String,
    pub nodes: Vec<NodeId>,
    pub active: NodeId,
    pub shown: HashMap<NodeId, TabId>,
    /// Only a fresh layout may inherit the first tab from a delayed listing.
    pub awaiting_first: bool,
    pub visible: Vec<NodeId>,
    pub chosen: HashSet<NodeId>,
    pub zoom: HashMap<NodeId, (TabId, PaneId)>,
    focus: HashMap<NodeId, PaneId>,
    last: HashMap<TabId, NodeId>,
}

impl Groups {
    pub fn new(name: String, nodes: Vec<NodeId>) -> Self {
        Self {
            name,
            active: nodes[0].clone(),
            nodes,
            shown: HashMap::new(),
            awaiting_first: false,
            visible: Vec::new(),
            chosen: HashSet::new(),
            zoom: HashMap::new(),
            focus: HashMap::new(),
            last: HashMap::new(),
        }
    }

    /// Which group sizes a tab while another is shown in its place.
    pub fn last_used(&self, tab: TabId) -> Option<&NodeId> {
        self.last.get(&tab)
    }

    pub fn zoomed(&self, node: &NodeId, tab: &Tab) -> Option<PaneId> {
        let &(id, pane) = self.zoom.get(node)?;
        (id == tab.id && tab.root.contains(pane)).then_some(pane)
    }

    fn pick(&mut self, node: NodeId, tab: TabId) {
        self.awaiting_first = false;
        if self.shown.insert(node.clone(), tab) != Some(tab) {
            self.zoom.remove(&node);
            self.focus.remove(&node);
        }
        self.active = node;
        self.last.insert(tab, self.active.clone());
    }
}

impl Layout {
    pub(crate) fn tab_shown_in(&self, window: WindowId, node: &NodeId) -> Option<TabId> {
        match self.groups.get(&window) {
            Some(groups) => groups.shown.get(node).copied().filter(|t| self.window_of(*t) == Some(window)),
            None => self.active.get(&window).copied(),
        }
    }

    pub(crate) fn follow_group(&mut self, window: WindowId) {
        let groups = &self.groups[&window];
        match groups.shown.get(&groups.active) {
            Some(tab) => {
                self.active.insert(window, *tab);
            }
            None => {
                self.active.remove(&window);
            }
        }
    }

    pub(crate) fn use_group(&mut self, node: &NodeId) {
        let window = self.current;
        self.aside.remove(&window);
        if !self.groups.contains_key(&window) {
            return;
        }
        if let Some(tab) = self.tab_shown_in(window, node) {
            self.pick_in(window, node.clone(), tab);
        } else if let Some(groups) = self.groups.get_mut(&window) {
            groups.active = node.clone();
        }
        self.follow_group(window);
    }

    pub(super) fn choose_group(&mut self, window: WindowId, tab: TabId) {
        let Some(groups) = self.groups.get(&window) else { return };
        let visible = &groups.visible;
        let already = visible.iter().find(|n| self.tab_shown_in(window, n) == Some(tab));
        let current = visible.iter().find(|n| **n == groups.active);
        let node = already.or(current).or_else(|| visible.first()).unwrap_or(&groups.active);
        self.pick_in(window, node.clone(), tab);
    }

    pub(super) fn pick_in(&mut self, window: WindowId, node: NodeId, tab: TabId) {
        let before = self.active_in(window).map(|tab| (tab.id, tab.stored_focus()));
        let groups = self.groups.get_mut(&window).expect("several groups");
        if let Some((id, pane)) = before {
            groups.last.insert(id, groups.active.clone());
            groups.focus.insert(groups.active.clone(), pane);
        }
        groups.pick(node.clone(), tab);
        if let Some(target) = self.tabs.iter_mut().find(|t| t.id == tab)
            && let Some(pane) = groups.zoomed(&node, target).or_else(|| groups.focus.get(&node).copied())
            && target.root.contains(pane)
        {
            target.focus_on(pane);
        }
    }

    pub(super) fn forget_absent_tabs(&mut self) {
        for (window, groups) in &mut self.groups {
            let here = |tab: &TabId| self.window_of.get(tab) == Some(window);
            groups.shown.retain(|_, tab| here(tab));
            groups.last.retain(|tab, _| here(tab));
            groups.focus.retain(|node, _| groups.shown.contains_key(node));
            groups.zoom.retain(|node, (id, pane)| {
                groups.shown.get(node) == Some(id)
                    && self.tabs.iter().any(|tab| tab.id == *id && tab.root.contains(*pane))
            });
            if !groups.shown.contains_key(&groups.active) {
                self.active.remove(window);
            }
        }
    }
}
