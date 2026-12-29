//! A window with several groups of panes. The active group's tab always
//! comes from the strip, including when a tab closes or moves away.

use super::{Layout, PaneId, TabId, WindowId};
use crate::model::blocks::NodeId;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub(crate) struct Groups {
    pub name: String,
    pub nodes: Vec<NodeId>,
    pub active: NodeId,
    pub shown: HashMap<NodeId, TabId>,
    pub zoom: HashMap<NodeId, PaneId>,
    last: HashMap<TabId, NodeId>,
}

impl Groups {
    pub fn new(name: String, nodes: Vec<NodeId>) -> Self {
        Self {
            name,
            active: nodes[0].clone(),
            nodes,
            shown: HashMap::new(),
            zoom: HashMap::new(),
            last: HashMap::new(),
        }
    }

    /// Which group sizes a tab while another is shown in its place.
    pub fn last_used(&self, tab: TabId) -> Option<&NodeId> {
        self.last.get(&tab)
    }

    fn pick(&mut self, node: NodeId, tab: TabId, before: Option<TabId>) {
        if let Some(old) = before {
            self.last.insert(old, self.active.clone());
            for other in &self.nodes {
                self.shown.entry(other.clone()).or_insert(old);
            }
            self.shown.insert(self.active.clone(), old);
        }
        if self.shown.insert(node.clone(), tab) != Some(tab) {
            self.zoom.remove(&node);
        }
        self.active = node;
        self.last.insert(tab, self.active.clone());
    }
}

impl Layout {
    pub(crate) fn tab_shown_in(&self, window: WindowId, node: &NodeId) -> Option<TabId> {
        if let Some(groups) = self.groups.get(&window)
            && node != &groups.active
            && let Some(tab) = groups.shown.get(node)
            && self.window_of(*tab) == Some(window)
        {
            return Some(*tab);
        }
        self.active.get(&window).copied()
    }

    /// A click or pane key can choose a different copy of the same tab.
    pub(crate) fn use_group(&mut self, node: &NodeId) {
        let window = self.current;
        let Some(tab) = self.tab_shown_in(window, node) else { return };
        self.pick_in(window, node.clone(), tab);
        self.active.insert(window, tab);
        self.aside.remove(&window);
    }

    pub(super) fn choose_group(&mut self, window: WindowId, tab: TabId) {
        let Some(groups) = self.groups.get(&window) else { return };
        let already = groups.nodes.iter().find(|n| self.tab_shown_in(window, n) == Some(tab));
        let same = self.active.get(&window) == Some(&tab);
        let node = already.filter(|_| !same).unwrap_or(&groups.active);
        self.pick_in(window, node.clone(), tab);
    }

    fn pick_in(&mut self, window: WindowId, node: NodeId, tab: TabId) {
        let groups = self.groups.get_mut(&window).expect("several groups");
        groups.pick(node, tab, self.active.get(&window).copied());
    }

    pub(super) fn forget_absent_tabs(&mut self) {
        for (window, groups) in &mut self.groups {
            let here = |tab: &TabId| self.window_of.get(tab) == Some(window);
            groups.shown.retain(|_, tab| here(tab));
            groups.last.retain(|tab, _| here(tab));
            groups.zoom.retain(|node, _| groups.shown.contains_key(node));
        }
    }
}
