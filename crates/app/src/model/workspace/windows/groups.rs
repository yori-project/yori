//! Independent groups of panes share the window's strip. Only the last
//! one used supplies its selected tab, also to earlier releases.

use super::saved::tab_key;
use super::{WindowState, Workspace};
use crate::model::blocks::{Block, NodeId};
use crate::model::layout::{Groups, PaneId, TabId, WindowId};
use crate::model::layouts::names;
use crate::model::persist::SavedPanes;
use crate::model::placement::TabView;

impl Workspace {
    pub(crate) fn tab_shown_by(&self, node: &NodeId) -> Option<TabId> {
        self.layout.tab_shown_in(self.layout.current(), node)
    }

    pub(crate) fn several_groups(&self) -> bool {
        self.layout.groups.contains_key(&self.layout.current())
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
            if names::same(&old.name, &name) && old.nodes == nodes {
                return;
            }
            let saved = self.saved_groups(window, state);
            self.change_view(window, |state| state.layout.panes = saved);
            self.layout.groups.remove(&window);
            if self.layout.active_in(window).is_none()
                && let Some(tab) = self.layout.tabs_in(window).first().map(|t| t.id)
            {
                self.layout.select(window, tab);
            }
        }
        if nodes.len() >= 2 {
            self.start_groups(window, name, nodes);
        }
    }

    fn start_groups(&mut self, window: WindowId, name: String, nodes: Vec<NodeId>) {
        let saved = self.view_of(window).and_then(|s| s.layout.panes.iter().find(|p| names::same(&p.layout, &name)));
        let active = saved.map(|s| NodeId::from(s.active.as_str())).filter(|id| nodes.contains(id));
        // Before any tabs arrive the placement still knows which node
        // the stack exposes, even though there are no copies to draw.
        let mut groups = Groups::new(name, nodes);
        let first = || self.placement_of(window)?.views().tab.as_ref().map(|view| view.node().clone());
        if let Some(node) = active.or_else(first) {
            groups.active = node;
        }
        if saved.is_none() {
            if let Some(tab) = self.layout.active_in(window) {
                groups.shown.insert(groups.active.clone(), tab.id);
            } else {
                groups.awaiting_first = true;
            }
        }
        self.layout.groups.insert(window, groups);
        self.layout.follow_group(window);
        self.restore_groups();
    }

    /// Refresh the candidates at the point of an explicit selection.
    /// Visibility alone must never change the active node.
    pub(in super::super) fn prepare_groups(&mut self, window: WindowId) {
        if !self.layout.groups.contains_key(&window) {
            return;
        }
        let Some(placement) = self.placement_of(window) else { return };
        let insides = self
            .view_of(window)
            .and_then(|w| w.geometry)
            .map_or(crate::model::placement::PaneInsides::UNMEASURED, |g| g.insides());
        let shown =
            placement.views().groups().filter(|v| v.shows(v.area(), &insides)).map(|v| v.node().clone()).collect();
        if let Some(groups) = self.layout.groups.get_mut(&window) {
            groups.visible = shown;
        }
    }

    pub(super) fn saved_groups(&self, window: WindowId, state: &WindowState) -> Vec<SavedPanes> {
        let mut saved = state.layout.panes.clone();
        let Some(groups) = self.layout.groups.get(&window) else { return saved };
        let mut here =
            saved.iter().position(|p| names::same(&p.layout, &groups.name)).map(|i| saved.remove(i)).unwrap_or_else(
                || SavedPanes {
                    layout: groups.name.clone(),
                    active: String::new(),
                    shown: Default::default(),
                    other: Default::default(),
                },
            );
        here.active = groups.active.as_str().to_owned();
        here.shown.retain(|node, _| {
            let node = NodeId::from(node.as_str());
            can_restore_tab(groups, &node)
        });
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
        for window in self.layout.groups.keys().copied().collect::<Vec<_>>() {
            let tabs: Vec<_> = self.layout.tabs_in(window).iter().map(|t| t.id).collect();
            let groups = self.layout.groups.get_mut(&window).expect("registered group");
            let Some(state) = self.windows.get_mut(&window) else { continue };
            let Some(saved) = state.layout.panes.iter_mut().find(|p| names::same(&p.layout, &groups.name)) else {
                continue;
            };
            let mut active = None;
            saved.shown.retain(|name, tab| {
                let node = NodeId::from(name.as_str());
                if !can_restore_tab(groups, &node) {
                    return false;
                }
                let Some(key) = tab_key(tab) else { return false };
                let Some(id) = self.strip.tab_ids.get(&key) else { return true };
                if !tabs.contains(id) {
                    return false;
                }
                if node == groups.active {
                    active = Some(*id)
                }
                groups.shown.insert(node, *id);
                false
            });
            if let Some(id) = active {
                self.layout.select(window, id);
            }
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
                let zoomed = groups.zoomed(node, tab);
                Some(TabView { node: node.clone(), id, root: tab.root.clone(), zoomed })
            })
            .collect()
    }

    pub(in super::super) fn group_zoom(&self, window: WindowId) -> Option<PaneId> {
        match self.layout.groups.get(&window) {
            Some(groups) => groups.zoomed(&groups.active, self.layout.active_in(window)?),
            None => {
                let tab = self.layout.active_in(window)?;
                self.view_of(window)?.zoomed.filter(|pane| tab.stored_focus() == *pane && tab.root.contains(*pane))
            }
        }
    }

    pub(in super::super) fn zoom_group(&mut self, pane: Option<PaneId>) {
        let window = self.layout.current();
        let tab = self.layout.active().map(|t| t.id);
        if let Some(groups) = self.layout.groups.get_mut(&window) {
            groups.zoom.remove(&groups.active);
            if let (Some(tab), Some(pane)) = (tab, pane) {
                groups.zoom.insert(groups.active.clone(), (tab, pane));
            }
        } else {
            self.win_mut().zoomed = pane;
        }
    }

    pub(crate) fn focused_group(&self, node: &NodeId) -> bool {
        self.layout.groups.get(&self.layout.current()).is_some_and(|g| &g.active == node) && !self.chose_a_block()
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
        if self.layout.groups.get(&self.layout.current()).is_none_or(|g| &g.active == node && !self.chose_a_block()) {
            return;
        }
        self.layout.use_group(node);
        self.layout_changed = true;
        self.relayout();
    }
}

/// A delayed listing may supply a tab only until the person chooses one here.
fn can_restore_tab(groups: &Groups, node: &NodeId) -> bool {
    groups.nodes.contains(node) && !groups.chosen.contains(node)
}
