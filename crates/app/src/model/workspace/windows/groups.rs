//! Independent groups of panes share the window's strip. Only the last
//! one used supplies its selected tab, also to earlier releases.

use super::saved::tab_key;
use super::{WindowState, Workspace};
use crate::model::blocks::{Block, NodeId};
use crate::model::layout::{Groups, PaneId, TabId, WindowId};
use crate::model::persist::SavedPanes;
use crate::model::placement::TabView;

impl Workspace {
    pub(crate) fn tab_shown_by(&self, node: &NodeId) -> Option<TabId> {
        self.layout.tab_shown_in(self.layout.current(), node)
    }

    pub(crate) fn several_groups(&self) -> bool {
        !self.layout.groups.is_empty() && self.layout.groups.contains_key(&self.layout.current())
    }

    pub(crate) fn shown_in_another_group(&self, tab: TabId) -> bool {
        self.several_groups() && self.placement().views().others.iter().any(|(other, _)| other.id == tab)
    }

    pub(in super::super) fn arrange_groups(&mut self, window: WindowId) {
        let Some(state) = self.view_of(window) else { return };
        let name = state.layout.showing().to_owned();
        let nodes: Vec<_> = state
            .tree
            .iter()
            .flat_map(|tree| tree.walk())
            .filter(|n| n.block() == Some(Block::Panes))
            .map(|n| n.id.clone())
            .collect();
        if let Some(old) = self.layout.groups.get(&window) {
            if old.name == name && old.nodes == nodes {
                return;
            }
            let saved = self.saved_groups(window, state);
            self.change_view(window, |state| state.layout.panes = saved);
            self.layout.groups.remove(&window);
        }
        if nodes.len() < 2 {
            return;
        }
        let mut groups = Groups::new(name, nodes);
        let saved = self.view_of(window).and_then(|s| s.layout.panes.iter().find(|p| p.layout == groups.name));
        if let Some(active) = saved.map(|s| NodeId::from(s.active.as_str())).filter(|id| groups.nodes.contains(id)) {
            groups.active = active;
        }
        self.layout.groups.insert(window, groups);
        self.restore_groups();
    }

    pub(super) fn saved_groups(&self, window: WindowId, state: &WindowState) -> Vec<SavedPanes> {
        let mut saved = state.layout.panes.clone();
        let Some(groups) = self.layout.groups.get(&window) else { return saved };
        let mut here =
            saved.iter().position(|p| p.layout == groups.name).map(|i| saved.remove(i)).unwrap_or_else(|| SavedPanes {
                layout: groups.name.clone(),
                active: String::new(),
                shown: Default::default(),
                other: Default::default(),
            });
        here.active = groups.active.as_str().to_owned();
        here.shown.retain(|node, _| groups.nodes.contains(&NodeId::from(node.as_str())));
        for node in &groups.nodes {
            if let Some(tab) = self.layout.tab_shown_in(window, node).and_then(|id| self.saved_tab_ref(id)) {
                here.shown.entry(node.as_str().into()).or_insert(tab);
            }
        }
        saved.push(here);
        saved
    }

    /// A layout file can arrive before or after its sessions do.
    pub(in super::super) fn restore_groups(&mut self) {
        for (window, groups) in &mut self.layout.groups {
            let Some(state) = self.windows.get_mut(window) else { continue };
            let Some(saved) = state.layout.panes.iter_mut().find(|p| p.layout == groups.name) else { continue };
            saved.shown.retain(|name, tab| {
                let node = NodeId::from(name.as_str());
                if node == groups.active || !groups.nodes.contains(&node) {
                    return false;
                }
                let Some(key) = tab_key(tab) else { return false };
                let Some(id) = self.strip.tab_ids.get(&key) else { return true };
                groups.shown.insert(node, *id);
                false
            });
        }
    }

    pub(in super::super) fn other_tabs(&self, window: WindowId) -> Vec<TabView> {
        let Some(groups) = self.layout.groups.get(&window) else { return Vec::new() };
        groups
            .nodes
            .iter()
            .filter(|node| *node != &groups.active)
            .filter_map(|node| {
                let id = self.layout.tab_shown_in(window, node)?;
                let tab = self.layout.tab(id)?;
                let zoomed = groups.zoom.get(node).copied().filter(|p| *p == tab.stored_focus());
                Some(TabView { node: node.clone(), id, root: tab.root.clone(), zoomed })
            })
            .collect()
    }

    pub(in super::super) fn group_zoom(&self, window: WindowId) -> Option<PaneId> {
        match self.layout.groups.get(&window) {
            Some(groups) => groups.zoom.get(&groups.active).copied(),
            None => self.view_of(window)?.zoomed,
        }
    }

    pub(in super::super) fn zoom_group(&mut self, pane: Option<PaneId>) {
        let window = self.layout.current();
        if let Some(groups) = self.layout.groups.get_mut(&window) {
            groups.zoom.remove(&groups.active);
            if let Some(pane) = pane {
                groups.zoom.insert(groups.active.clone(), pane);
            }
        } else {
            self.win_mut().zoomed = pane;
        }
    }

    pub(crate) fn focus_panes_at(&mut self, at: (f32, f32)) {
        if !self.several_groups() {
            return;
        }
        let places = self.outside();
        if let Some(place) = places.at(at).filter(|p| p.block == Some(Block::Panes)) {
            self.focus_group(&place.id);
        }
    }

    pub(in super::super) fn focus_group(&mut self, node: &NodeId) {
        if self.layout.groups.get(&self.layout.current()).is_none_or(|g| &g.active == node) {
            return;
        }
        self.layout.use_group(node);
        self.layout_changed = true;
        self.relayout();
    }
}
