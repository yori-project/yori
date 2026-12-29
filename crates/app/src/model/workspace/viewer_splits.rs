//! Local leaves belong only to the drawn tree. Structure edits always use the original tree.
use super::{MachineId, PaneId, TabId, TerminalId, Workspace};
use crate::model::layout::{Axis, Node, Tab};

use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Presentation {
    pub splits: BTreeMap<Host, Attachment>,
    pub visible_viewers: BTreeSet<PaneId>,
    pub open_marks: BTreeSet<PaneId>,
    pub shown_count: u64,
}

type Host = (MachineId, TerminalId);

#[derive(Clone, Copy)]
pub(super) struct Attachment {
    pub viewer_pane: PaneId,
    pub axis: Axis,
    pub ratio: f32,
    // A terminal may appear twice. Prefer its previous occurrence while it still exists.
    pub occurrence: PaneId,
}

impl Workspace {
    pub(super) fn split_host(&self, host: PaneId, viewer: PaneId) -> Option<Host> {
        let place = self.place_of_pane(host)?;
        if self.machine_keeps(place) {
            return None;
        }
        let key = (place.machine.clone(), self.panes.get(&host)?.terminal.clone()?);
        let tab = self.layout.tab_of(host)?;
        let window = self.layout.window_of(tab.id)?;
        let mut root = tab.root.clone();
        if let Some(old) = self.presentation.splits.get(&key) {
            root = root.remove(old.viewer_pane)?;
        }
        root.split(host, Axis::Right, viewer);
        self.fits_in(window, &root).then_some(key)
    }

    pub(super) fn attach_viewer(&mut self, key: Host, occurrence: PaneId, viewer_pane: PaneId) {
        let split = Attachment { occurrence, viewer_pane, axis: Axis::Right, ratio: 0.5 };
        if let Some(old) = self.presentation.splits.insert(key, split) {
            self.release_viewer(old.viewer_pane);
        }
    }

    pub(super) fn protected_split(&self, pane: PaneId) -> bool {
        self.pane_active(pane) || self.viewers[&pane].has_pending_edits()
    }

    fn release_viewer(&mut self, pane: PaneId) {
        if self.protected_split(pane) {
            let tab = self.layout.unplaced_tab_id();
            self.viewer_tabs.push((tab, pane));
        } else {
            self.viewers.remove(&pane);
        }
        self.layout_changed = true;
    }

    pub(super) fn wrap_hosts(&mut self, tabs: &mut [Tab]) {
        for (key, mut split) in std::mem::take(&mut self.presentation.splits) {
            let viewer = split.viewer_pane;
            let Some((index, host)) = self.occurrence(tabs, &key, split) else {
                self.release_viewer(viewer);
                continue;
            };
            split.occurrence = host;
            let tab = &mut tabs[index];
            wrap(&mut tab.root, split);
            if self.layout.tab(tab.id).is_some_and(|t| t.stored_focus() == viewer) {
                tab.focus_on(viewer);
            }
            self.presentation.splits.insert(key, split);
        }
    }

    fn occurrence(&self, tabs: &[Tab], key: &Host, split: Attachment) -> Option<(usize, PaneId)> {
        let place = self.viewers.get(&split.viewer_pane)?.place.as_ref()?;
        if self.machine_keeps(place) || place.machine != key.0 {
            return None;
        }
        tabs.iter()
            .enumerate()
            .filter(|(_, tab)| self.place_of_tab(tab.id) == Some(place))
            .flat_map(|(i, tab)| tab.root.panes().into_iter().map(move |p| (i, p)))
            .filter(|(_, p)| self.panes.get(p).and_then(|t| t.terminal.as_ref()) == Some(&key.1))
            .min_by_key(|(_, p)| *p != split.occurrence)
    }

    pub(super) fn focused_promotions(&self) -> Vec<TabId> {
        self.viewer_tabs
            .iter()
            .filter(|(tab, pane)| self.layout.tab(*tab).is_none() && self.pane_active(*pane))
            .map(|(tab, _)| *tab)
            .collect()
    }

    pub(super) fn select_promoted(&mut self, promoted: Vec<TabId>) {
        for tab in promoted {
            if let Some(window) = self.layout.window_of(tab) {
                self.layout.select(window, tab);
            }
        }
    }

    pub(super) fn detach_viewer(&mut self, viewer: PaneId) {
        let Some(split) = self.attachment(viewer) else { return };
        self.presentation.splits.retain(|_, s| s.viewer_pane != viewer);
        // Its tab's own focus alone: the keyboard may be in no tab.
        if let Some(tab) = self.layout.active_mut().filter(|tab| tab.stored_focus() == viewer) {
            tab.focus_on(split.occurrence);
        }
    }

    pub(crate) fn viewer_host(&self, viewer: PaneId) -> Option<(PaneId, f32)> {
        self.attachment(viewer).map(|s| (s.occurrence, s.ratio))
    }

    fn attachment(&self, pane: PaneId) -> Option<Attachment> {
        self.presentation.splits.values().find(|s| s.viewer_pane == pane).copied()
    }

    pub(super) fn resize_viewer(&mut self, tab: TabId, path: &[bool], ratio: f32) -> bool {
        let Some(mut root) = self.layout.tab(tab).map(|t| t.root.clone()) else { return false };
        let Some(Node::Split { second, .. }) = root.at_mut(path) else { return false };
        let Node::Pane(pane) = **second else { return false };
        let Some(split) = self.presentation.splits.values_mut().find(|s| s.viewer_pane == pane) else { return false };
        split.ratio = ratio;
        self.layout.set_ratio(tab, path, ratio);
        self.relayout();
        true
    }

    pub(crate) fn tab_has_edits(&self, tab: TabId) -> bool {
        self.layout
            .tab(tab)
            .is_some_and(|t| t.root.panes().iter().any(|p| self.viewers.get(p).is_some_and(|v| v.is_dirty())))
    }

    pub(crate) fn terminal_count(&self, tab: &Tab) -> usize {
        tab.root.panes().iter().filter(|p| self.panes.contains_key(p)).count()
    }
}

fn wrap(node: &mut Node, split: Attachment) {
    match node {
        Node::Pane(host) if *host == split.occurrence => {
            *node = Node::Split {
                axis: split.axis,
                ratio: split.ratio,
                first: Box::new(Node::Pane(*host)),
                second: Box::new(Node::Pane(split.viewer_pane)),
            };
        }
        Node::Split { first, second, .. } => {
            wrap(first, split);
            wrap(second, split);
        }
        Node::Pane(_) => {}
    }
}
