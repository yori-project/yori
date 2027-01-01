//! The tabs of every window: which is shown, which pane has focus, and
//! splitting, moving and closing them.

use super::{Axis, Layout, Node, PaneId, Tab, TabId, WindowId};
use std::collections::{HashMap, HashSet};

impl Layout {
    /// Show these tabs from now on, in strip order (the
    /// sessions' structures, drawn), `active` shown in its window if it is
    /// one of them. Each tab stays in its window. One new here goes where
    /// a tab from elsewhere goes: to the window that held
    /// one of its panes, else the window of the tab before it in its group
    /// (`same_group`), else of the one after it, else the window focused
    /// last. A single group follows a closed tab to its neighbour.
    /// Independent groups keep their own selections, including empty ones.
    pub fn replace(&mut self, tabs: Vec<Tab>, active: Option<TabId>, same_group: impl Fn(TabId, TabId) -> bool) {
        let shown_at = self.shown_places();
        let pane_window = self.pane_windows();
        self.tabs = tabs;
        let present: HashSet<TabId> = self.tabs.iter().map(|t| t.id).collect();
        let windows = &self.windows;
        self.window_of.retain(|t, w| present.contains(t) && windows.contains(w));
        self.place_new_tabs(&pane_window, &same_group);
        if let Some(a) = active.filter(|a| present.contains(a))
            && let Some(w) = self.window_of(a)
        {
            if self.active.get(&w) != Some(&a) {
                self.choose_group(w, a);
            }
            self.active.insert(w, a);
        }
        self.show_where_shown_went(&shown_at);
        self.forget_absent_tabs();
    }

    /// Where each window's shown tab is among its tabs.
    fn shown_places(&self) -> HashMap<WindowId, usize> {
        self.windows.iter().filter_map(|w| Some((*w, self.index_in(*w, *self.active.get(w)?)?))).collect()
    }

    /// The window each pane of every placed tab is in.
    fn pane_windows(&self) -> HashMap<PaneId, WindowId> {
        self.tabs
            .iter()
            .filter_map(|t| Some((t, *self.window_of.get(&t.id)?)))
            .flat_map(|(t, w)| t.root.panes().into_iter().map(move |p| (p, w)))
            .collect()
    }

    /// Each tab in no window yet goes to the window that held one of its
    /// panes, else the window of the tab before it in its group, else of
    /// the one after it, else the window focused last.
    fn place_new_tabs(&mut self, pane_window: &HashMap<PaneId, WindowId>, same_group: &impl Fn(TabId, TabId) -> bool) {
        let last = self.recent.first().copied().unwrap_or(self.current);
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id;
            if self.window_of.contains_key(&id) {
                continue;
            }
            let by_pane = self.tabs[i].root.panes().iter().find_map(|p| pane_window.get(p).copied());
            let neighbour = |range: &mut dyn Iterator<Item = usize>| {
                range
                    .map(|j| self.tabs[j].id)
                    .take_while(|t| same_group(*t, id))
                    .find_map(|t| self.window_of.get(&t).copied())
            };
            let window = by_pane
                .or_else(|| neighbour(&mut (0..i).rev()))
                .or_else(|| neighbour(&mut (i + 1..self.tabs.len())))
                .unwrap_or(last);
            self.window_of.insert(id, window);
        }
    }

    /// Only a fresh group may follow the first listing. A deliberate
    /// empty selection survives later listings.
    fn show_where_shown_went(&mut self, shown_at: &HashMap<WindowId, usize>) {
        for w in self.windows.clone() {
            let shown = self.active.get(&w).copied().filter(|a| self.window_of(*a) == Some(w));
            if shown.is_some() {
                continue;
            }
            if let Some(groups) = self.groups.get(&w) {
                if groups.awaiting_first
                    && let Some(tab) = self.tabs_in(w).first().map(|t| t.id)
                {
                    self.select(w, tab);
                }
                continue;
            }
            let mine = self.tabs_in(w);
            let at = shown_at.get(&w).copied().unwrap_or(0).min(mine.len().saturating_sub(1));
            match mine.get(at).map(|t| t.id) {
                Some(t) => {
                    self.active.insert(w, t);
                }
                None => {
                    self.active.remove(&w);
                }
            }
        }
    }

    /// Every tab, of every window, in strip order.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// The tab shown in the current window.
    pub fn active(&self) -> Option<&Tab> {
        self.active_in(self.current)
    }

    /// The tab shown, to change.
    pub fn active_mut(&mut self) -> Option<&mut Tab> {
        let id = *self.active.get(&self.current)?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// The index of the tab shown among the current window's.
    pub fn active_index(&self) -> Option<usize> {
        let id = *self.active.get(&self.current)?;
        self.index_in(self.current, id)
    }

    /// The pane the person last chose in the tab shown, on screen or not:
    /// what the window's arrangement, the saved state and moving between
    /// panes go by. What is typed goes by
    /// [`keyboard_pane`](super::super::workspace::Workspace::keyboard_pane).
    pub fn stored_focus(&self) -> Option<PaneId> {
        self.active().map(|t| t.focus)
    }

    /// The tab `id`.
    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    /// The tab holding `pane`.
    pub fn tab_of(&self, pane: PaneId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.root.contains(pane))
    }

    /// Every pane of every tab.
    pub fn all_panes(&self) -> Vec<PaneId> {
        self.tabs.iter().flat_map(|t| t.root.panes()).collect()
    }

    /// A new tab of `root` after the tab shown, shown, with focus on `focus`.
    pub fn add_tab(&mut self, root: Node, focus: PaneId) -> TabId {
        let id = self.new_tab_id();
        let at = self
            .active()
            .and_then(|a| self.tabs.iter().position(|t| t.id == a.id))
            .map(|i| i + 1)
            .unwrap_or(self.tabs.len());
        self.tabs.insert(at, Tab { id, root, focus });
        self.choose(self.current, id);
        id
    }

    /// A tab of `root` at the end, as `window-state.json` restores them.
    pub fn push_tab(&mut self, root: Node, focus: PaneId) -> TabId {
        let id = self.new_tab_id();
        self.tabs.push(Tab { id, root, focus });
        if !self.active.contains_key(&self.current) {
            self.select(self.current, id);
        }
        id
    }

    /// Show tab `id` in its window; one in another window than the
    /// current is wanted forward ([`Layout::take_wanted`]).
    pub fn show(&mut self, id: TabId) -> bool {
        match self.window_of(id).filter(|_| self.tabs.iter().any(|t| t.id == id)) {
            Some(w) => {
                self.choose(w, id);
                self.want(w);
                true
            }
            None => false,
        }
    }

    /// Window `window` shows tab `tab` (one of its own), nothing wanted forward.
    pub fn select(&mut self, window: WindowId, tab: TabId) {
        if self.window_of(tab) == Some(window) {
            if let Some(groups) = self.groups.get(&window) {
                self.pick_in(window, groups.active.clone(), tab);
            }
            self.active.insert(window, tab);
        }
    }

    fn want(&mut self, window: WindowId) {
        if window != self.current {
            self.wanted = Some(window);
        }
    }

    /// The window a tab was last shown or a pane focused in, other than
    /// the current one, once.
    pub fn take_wanted(&mut self) -> Option<WindowId> {
        self.wanted.take()
    }

    /// Show the current window's tab at `index` (0-based).
    pub fn show_index(&mut self, index: usize) -> bool {
        match self.window_tabs().get(index).map(|t| t.id) {
            Some(t) => {
                self.choose(self.current, t);
                true
            }
            None => false,
        }
    }

    /// Show the current window's next tab (`step` 1) or the previous one
    /// (`step` -1), wrapping.
    pub fn step_tab(&mut self, step: isize) -> bool {
        let (Some(i), n) = (self.active_index(), self.window_tabs().len() as isize) else { return false };
        if n < 2 {
            return false;
        }
        let next = (i as isize + step).rem_euclid(n) as usize;
        self.show_index(next)
    }

    /// Move the tab at `from` to `to`, keeping which tab is shown.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return false;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        true
    }

    /// Focus `pane`, showing its tab in its window.
    pub fn focus(&mut self, pane: PaneId) -> bool {
        let Some(index) = self.tabs.iter().position(|t| t.root.contains(pane)) else { return false };
        let id = self.tabs[index].id;
        if let Some(w) = self.window_of(id) {
            self.choose(w, id);
            if let Some(groups) = self.groups.get_mut(&w)
                && groups.zoom.get(&groups.active).is_some_and(|(_, zoom)| *zoom != pane)
            {
                groups.zoom.remove(&groups.active);
            }
            self.want(w);
        }
        self.tabs[index].focus_on(pane);
        true
    }

    /// The person chose `tab`, of `window`.
    pub(super) fn choose(&mut self, window: WindowId, tab: TabId) {
        self.choose_group(window, tab);
        self.remember_choice(window, tab);
    }

    /// An explicit choice from the empty group's own menu can show a second copy.
    pub(crate) fn choose_here(&mut self, tab: TabId) {
        let window = self.current;
        self.pick_in(window, self.groups[&window].active.clone(), tab);
        self.remember_choice(window, tab);
    }

    fn remember_choice(&mut self, window: WindowId, tab: TabId) {
        if let Some(groups) = self.groups.get_mut(&window) {
            groups.chosen.insert(groups.active.clone());
        }
        self.active.insert(window, tab);
        self.aside.remove(&window);
    }

    /// The person chose `pane`, which `window` shows in none of its tabs.
    /// Whether they had chosen something else.
    pub fn focus_aside(&mut self, window: WindowId, pane: PaneId) -> bool {
        self.want(window);
        self.aside.insert(window, pane) != Some(pane)
    }

    /// The pane in no tab that the person last chose in `window`, unless they
    /// chose a tab or a pane of one since.
    pub fn aside_in(&self, window: WindowId) -> Option<PaneId> {
        self.aside.get(&window).copied()
    }

    /// Split `target` with `new` (right of or below it), focusing `new`.
    pub fn split(&mut self, target: PaneId, axis: Axis, new: PaneId) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.root.contains(target)) else { return false };
        if !tab.root.split(target, axis, new) {
            return false;
        }
        tab.focus = new;
        true
    }

    /// Take `pane` out. Its tab closes when it was the last pane; focus
    /// goes to the pane that takes its place. Whether its tab closed.
    pub fn remove(&mut self, pane: PaneId) -> Option<bool> {
        let index = self.tabs.iter().position(|t| t.root.contains(pane))?;
        let tab = &mut self.tabs[index];
        match tab.root.clone().remove(pane) {
            Some(root) => {
                if tab.focus == pane {
                    // The sibling's nearest pane: the first of what's left
                    // where the closed pane was, else the first of all.
                    tab.focus = root.panes().into_iter().next().unwrap_or(pane);
                    if let Some(near) = nearest_left(&tab.root, pane)
                        && root.contains(near)
                    {
                        tab.focus = near;
                    }
                }
                tab.root = root;
                Some(false)
            }
            None => {
                let id = tab.id;
                let window = self.window_of(id);
                let at = window.and_then(|w| self.index_in(w, id));
                self.tabs.remove(index);
                self.window_of.remove(&id);
                self.forget_absent_tabs();
                if let Some(w) = window
                    && self.active.get(&w) == Some(&id)
                {
                    self.active.remove(&w);
                    let left = self.tabs_in(w);
                    if let Some(t) = at.and_then(|i| left.get(i.min(left.len().saturating_sub(1)))).map(|t| t.id) {
                        self.active.insert(w, t);
                    }
                }
                Some(true)
            }
        }
    }

    /// Set the ratio of the split at `path` in tab `tab`, within 0.05–0.95.
    pub fn set_ratio(&mut self, tab: TabId, path: &[bool], value: f32) -> bool {
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) else { return false };
        match t.root.at_mut(path) {
            Some(Node::Split { ratio, .. }) => {
                *ratio = value.clamp(0.05, 0.95);
                true
            }
            _ => false,
        }
    }

    /// The ratio of the split at `path` in tab `tab`.
    pub fn ratio(&mut self, tab: TabId, path: &[bool]) -> Option<f32> {
        let t = self.tabs.iter_mut().find(|t| t.id == tab)?;
        match t.root.at_mut(path) {
            Some(Node::Split { ratio, .. }) => Some(*ratio),
            _ => None,
        }
    }
}
/// The pane just before `pane` in tree order, if there is one.
fn nearest_left(root: &Node, pane: PaneId) -> Option<PaneId> {
    let panes = root.panes();
    let i = panes.iter().position(|p| *p == pane)?;
    match i {
        0 => panes.get(1).copied(),
        i => panes.get(i - 1).copied(),
    }
}
