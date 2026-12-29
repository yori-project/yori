//! Drawing the structures: the window's tabs and panes made the structures'
//! again, new panes attached and gone ones detached, focus and order kept this
//! device's own.

use super::super::super::layout::{Axis, Node, PaneId, Tab, TabId, WindowId};
use super::super::super::machines::{MachineId, Place};
use super::super::super::pane::{Pane, Status};
use super::super::super::structure::{SNode, STab};
use super::super::Workspace;
use super::super::effect::Effect;
use super::{MAX_ORDER, MAX_TABS, is_provisional};
use std::collections::{BTreeSet, HashMap};
use yori_client::{Axis as SAxis, PaneId as SPaneId, TabId as STabId, TerminalId, TerminalState};

impl Workspace {
    /// Make the window's tabs and panes the structures' again: new panes
    /// attach, gone ones detach, and focus, the tab shown and the groups'
    /// order stay this device's own.
    pub(in super::super) fn rebuild(&mut self) {
        self.version += 1;
        self.follow_block_places();
        let shown = self.ordered_places();
        let mut seen = BTreeSet::new();
        let mut placed_beside = BTreeSet::new();
        let mut tabs = self.session_tabs(&shown, &mut seen, &mut placed_beside);
        self.wrap_hosts(&mut tabs);
        let promoted = self.focused_promotions();
        self.insert_viewer_tabs(&mut tabs);
        self.place_view_tabs(&mut tabs);
        self.place_browser_tabs(&mut tabs, &placed_beside);
        // The window's own tabs at the strip's end: the Agents view, then
        // settings.
        if let (Some(pane), Some(tab)) = (self.agents_view.pane, self.agents_view.tab) {
            tabs.push(Tab::new(tab, Node::Pane(pane), pane));
        }
        if let (Some(pane), Some(tab)) = (self.settings_tab, self.strip.settings) {
            tabs.push(Tab::new(tab, Node::Pane(pane), pane));
        }

        self.replace_tabs(tabs, &seen);
        self.select_promoted(promoted);
        let waiting = std::mem::take(&mut self.strip.window_selected);
        for (window, place, tab) in waiting {
            match self.strip.tab_ids.get(&(place.clone(), tab)) {
                Some(id) => self.layout.select(window, *id),
                None => self.strip.window_selected.push((window, place, tab)),
            }
        }
        if self.restored {
            self.close_empty_windows();
        }
        self.settle_terminal_windows();
        self.restore_groups();
        self.relayout();
        self.refresh_overlays();
        // Machines with tabs are kept connected, cached ones too, even past
        // the 32 clients.
        let tabbed: BTreeSet<MachineId> = self.strip.tab_keys.values().map(|(p, _)| p.machine.clone()).collect();
        if tabbed != self.tabbed {
            self.tabbed = tabbed;
            self.keep_machines();
        }
        self.drop_forgotten();
    }

    fn ordered_places(&mut self) -> Vec<(Place, Vec<STab>)> {
        let mut shown = self.places_to_draw();
        shown.retain(|(p, tabs)| !tabs.is_empty() && !self.strip.hidden.contains(p));

        // The groups in this device's order, a new one at the end. A
        // machine not answered yet keeps its places, so its groups come
        // back where they were.
        let machines = &self.machines.list;
        self.strip
            .order
            .retain(|p| shown.iter().any(|(q, _)| q == p) || machines.iter().any(|m| m.id == p.machine && !m.listed));
        for (p, _) in &shown {
            if !self.strip.order.contains(p) {
                self.strip.order.push(p.clone());
            }
        }
        let excess = self.strip.order.len().saturating_sub(MAX_ORDER);
        self.strip.order.drain(..excess);

        shown
    }

    fn session_tabs(
        &mut self,
        shown: &[(Place, Vec<STab>)],
        seen: &mut BTreeSet<PaneId>,
        placed_beside: &mut BTreeSet<super::super::super::browser::BrowserId>,
    ) -> Vec<Tab> {
        let before: HashMap<TabId, (PaneId, Vec<PaneId>)> =
            self.layout.tabs().iter().map(|t| (t.id, (t.stored_focus(), t.root.panes()))).collect();
        let mut tabs = Vec::new();
        let mut unshown = 0;
        for place in self.strip.order.clone() {
            let Some((_, stabs)) = shown.iter().find(|(p, _)| *p == place) else { continue };
            for stab in stabs {
                if tabs.len() >= MAX_TABS {
                    unshown += 1;
                    continue;
                }
                let id = self.app_tab(&place, stab.id);
                let root = self.app_node(&place, &stab.root, seen);
                let (root, placed) = self.overlay_browsers_in_tab(root);
                placed_beside.extend(placed);
                let panes = root.panes();
                let wanted = self
                    .strip
                    .focus
                    .get(&(place.clone(), stab.id))
                    .and_then(|f| self.strip.pane_ids.get(&(place.clone(), *f)));
                let focus = match before.get(&id) {
                    Some((f, _)) if panes.contains(f) => *f,
                    Some((f, old)) => nearest(old, *f, &panes),
                    None => wanted.copied().filter(|f| panes.contains(f)).unwrap_or(panes[0]),
                };
                tabs.push(Tab::new(id, root, focus));
            }
        }
        self.strip.unshown = unshown;
        tabs
    }

    fn insert_viewer_tabs(&self, tabs: &mut Vec<Tab>) {
        let mut loose = Vec::new();
        for &(id, pane) in &self.viewer_tabs {
            let viewer = &self.viewers[&pane];
            let tab = Tab::new(id, Node::Pane(pane), pane);
            let after = viewer.place.as_ref().and_then(|place| {
                tabs.iter().rposition(|t| {
                    self.place_of_tab(t.id) == Some(place)
                        || self.viewers.get(&t.stored_focus()).is_some_and(|v| v.place.as_ref() == Some(place))
                })
            });
            if let Some(i) = after {
                tabs.insert(i + 1, tab);
            } else {
                loose.push(tab);
            }
        }
        loose.sort_by_key(|t| {
            self.machines
                .list
                .iter()
                .position(|m| m.id == self.viewers[&t.stored_focus()].machine)
                .unwrap_or(usize::MAX)
        });
        tabs.extend(loose);
    }

    fn replace_tabs(&mut self, tabs: Vec<Tab>, seen: &BTreeSet<PaneId>) {
        let panes: Vec<PaneId> = tabs.iter().flat_map(|tab| tab.root.panes()).collect();
        let hidden = self.hidden_tab_windows();
        let present: BTreeSet<TabId> = tabs.iter().map(|t| t.id).chain(hidden.iter().map(|(t, _)| *t)).collect();
        self.strip.tab_keys.retain(|id, _| present.contains(id));
        let keys = &self.strip.tab_keys;
        self.strip.tab_ids.retain(|_, id| keys.contains_key(id));

        let wanted = self.strip.selected.clone().and_then(|(p, t)| self.strip.tab_ids.get(&(p, t)).copied());
        let active = wanted.or(self.layout.active().map(|t| t.id));
        if wanted.is_some() || self.machines.local().listed {
            self.strip.selected = None;
        }
        let places: HashMap<TabId, Place> = self.strip.tab_keys.iter().map(|(t, (p, _))| (*t, p.clone())).collect();
        self.layout.replace(tabs, active, |a, b| places.get(&a).is_some_and(|p| places.get(&b) == Some(p)));
        self.keep_hidden_tabs(hidden);
        // Only in its tab is a pane known to have a place.
        for pane in panes {
            if let Some(place) = self.place_of_pane(pane).cloned() {
                self.attach_if_ready(pane, &place);
            }
        }
        // Panes no structure has any more: detached, and a session no
        // pane shows is left.
        let left = self.detach_gone(seen);
        // A title-read agent no pane shows any more needs you no more.
        if !self.bell_asks.is_empty() {
            self.settle_bell_asks(None);
        }
        self.leave_unshown(left);
    }

    fn detach_gone(&mut self, seen: &BTreeSet<PaneId>) -> BTreeSet<Place> {
        // A pane hidden while its terminal's end is answered stays, attached,
        // and so does a `terminal` block's, which is of no structure.
        let stays = |p: &PaneId| self.strip.endings.hides(*p) || self.window_of_block(*p).is_some();
        let gone: Vec<PaneId> = self.panes.keys().copied().filter(|p| !seen.contains(p) && !stays(p)).collect();
        let mut left: BTreeSet<Place> = BTreeSet::new();
        for id in gone {
            self.let_go_of(id);
            if let Some((place, sp)) = self.strip.pane_keys.remove(&id) {
                // Adoption may already have assigned this key to a different pane.
                let key = (place.clone(), sp);
                if self.strip.pane_ids.get(&key) == Some(&id) {
                    self.strip.pane_ids.remove(&key);
                }
                left.insert(place);
            }
        }
        left
    }

    /// Keep open overlays (Jump anywhere, end questions, ports menu) in
    /// step with the rebuilt tabs and panes.
    fn refresh_overlays(&mut self) {
        self.refresh_jump();
        self.refresh_end_questions(None);
        self.refresh_ports_menu();
    }

    /// Leave each session of `left` (whose panes went) that no pane here
    /// shows now, once its machine answers; not one with a pane hidden
    /// while its terminal's end is answered.
    pub(in super::super) fn leave_unshown(&mut self, left: BTreeSet<Place>) {
        for place in left {
            let attached = self.panes.shown().filter(|(_, p)| p.attach_sent);
            let shows = attached.into_iter().any(|(id, _)| self.place_of_pane(id) == Some(&place));
            let answers = self.machines.get(&place.machine).is_some_and(|m| m.listed && m.reach.answers());
            let hidden = self.hides_in(&place.machine, &place.session);
            if !shows && !hidden && answers && !is_provisional(&place) {
                self.effects.push(Effect::Leave { machine: place.machine.clone(), session: place.session.clone() });
            }
        }
    }

    /// The tabs of panes hidden while their terminals' ends are answered,
    /// each with its window (see [`super::super::ending::Endings::hidden_tabs`]).
    fn hidden_tab_windows(&self) -> Vec<(TabId, WindowId)> {
        let tabs = self.strip.endings.hidden_tabs();
        tabs.into_iter().filter_map(|t| Some((t, self.layout.window_of(t)?))).collect()
    }

    /// Each of `hidden` none of whose panes is drawn stays in its window,
    /// keeping the window open, so a refusal brings it back there.
    fn keep_hidden_tabs(&mut self, hidden: Vec<(TabId, WindowId)>) {
        for (tab, window) in hidden {
            if self.layout.tab(tab).is_none() {
                self.layout.place(tab, window);
            }
        }
    }

    /// The app's id for `place`'s tab `tab`, made the first time.
    fn app_tab(&mut self, place: &Place, tab: STabId) -> TabId {
        let key = (place.clone(), tab);
        if let Some(id) = self.strip.tab_ids.get(&key) {
            return *id;
        }
        // From elsewhere, `Layout::replace` places it, unless it was
        // made here or kept in a window.
        let id = self.layout.unplaced_tab_id();
        if let Some(window) = self.strip.windows.remove(&key) {
            self.layout.place(id, window);
        }
        self.strip.tab_ids.insert(key, id);
        self.strip.tab_keys.insert(id, (place.clone(), tab));
        id
    }

    /// The window's tree for `node` of `place`, making each new pane.
    fn app_node(&mut self, place: &Place, node: &SNode, seen: &mut BTreeSet<PaneId>) -> Node {
        match node {
            SNode::Pane { id, terminal } => {
                let app = self.app_pane(place, *id, terminal.as_ref());
                seen.insert(app);
                Node::Pane(app)
            }
            SNode::Split { axis, ratio, first, second, .. } => Node::Split {
                axis: if *axis == SAxis::Down { Axis::Down } else { Axis::Right },
                ratio: ratio.share().clamp(0.05, 0.95),
                first: Box::new(self.app_node(place, first, seen)),
                second: Box::new(self.app_node(place, second, seen)),
            },
        }
    }

    /// The app's pane for `place`'s pane `pane` showing `terminal`: made
    /// the first time.
    fn app_pane(&mut self, place: &Place, pane: SPaneId, terminal: Option<&TerminalId>) -> PaneId {
        let key = (place.clone(), pane);
        let mut id = self.strip.pane_ids.get(&key).copied();
        // Showing another terminal now (a `Show` from elsewhere).
        let shows_another = |p: &Pane| p.terminal.is_some() && terminal.is_some() && p.terminal.as_ref() != terminal;
        if let Some(shown) = id.filter(|id| self.panes.get(id).is_some_and(shows_another)) {
            self.let_go_of(shown);
            // Another pane may show the terminal called after this one still.
            id = Some(shown).filter(|shown| !self.panes.contains_key(shown));
        }
        let id = id.unwrap_or_else(|| {
            let id = self.layout.new_pane_id();
            self.strip.pane_ids.insert(key.clone(), id);
            self.strip.pane_keys.insert(id, key);
            id
        });
        if !self.panes.contains_key(&id) {
            self.show_in(id, place, terminal);
        }
        id
    }

    /// `pane` of `place`, which shows nothing yet, shows `terminal`: the one
    /// open already, where another pane has it.
    pub(in super::super) fn show_in(&mut self, pane: PaneId, place: &Place, terminal: Option<&TerminalId>) {
        if let Some(open) = terminal.and_then(|terminal| self.panes.named(&place.machine, terminal)) {
            self.panes.show_too(pane, open);
            if let Some(p) = self.panes.get_mut(&pane).filter(|_| !is_provisional(place)) {
                p.session = Some(place.session.clone());
            }
            return;
        }
        let mut p = self.new_pane_on(pane, place.machine.clone());
        p.machine_note = self.machine_note(&place.machine);
        p.session = (!is_provisional(place)).then(|| place.session.clone());
        p.terminal = terminal.cloned();
        // Its machine was forgotten: it never attaches.
        if let Some(why) = self.removed(&place.machine) {
            p.status = Status::Detached(Some(why));
        }
        self.panes.insert(pane, p);
        self.on_sessions_names(pane, place);
    }

    /// `pane` shows its terminal no more, which is detached if no other does.
    pub(in super::super) fn let_go_of(&mut self, pane: PaneId) {
        if let Some(p) = self.panes.remove(&pane)
            && p.attach_sent
        {
            self.effects.push(Effect::Detach { pane: p.id });
        }
    }

    /// Attach `pane` if it has a terminal, isn't attached yet, and its
    /// machine answers; else say what it waits for.
    pub(in super::super) fn attach_if_ready(&mut self, pane: PaneId, place: &Place) {
        let Some(m) = self.machines.get(&place.machine) else { return };
        let Some(p) = self.panes.get(&pane) else { return };
        if p.attach_sent || p.terminal.is_none() {
            return;
        }
        let shown = self.has_a_place(pane);
        let note = self
            .waiting_note(&place.machine)
            .or_else(|| (!shown).then(|| crate::language::messages::refusals::not_shown_yet().into()));
        let listed =
            self.panes.get(&pane).and_then(|p| p.terminal.as_ref()).and_then(|t| {
                m.sessions.iter().flat_map(|s| &s.terminals).find(|x| &x.id == t).map(|x| x.state.clone())
            });
        let refused = self.attach_refused(&place.machine);
        let note = note.or_else(|| self.too_many_in_blocks(pane));
        let Some(p) = self.panes.get_mut(&pane) else { return };
        if let Some(note) = note {
            p.status = Status::Waiting(note);
            return;
        }
        match (listed, refused) {
            // Gone from its machine's list (its holder died): the daemon
            // takes the pane out of its tab.
            (None | Some(TerminalState::Lost), _) => p.status = Status::EndedWhileClosed,
            (Some(_), Some(why)) => p.status = Status::Failed(why),
            (Some(_), None) => {
                p.status = Status::Attaching;
                p.attach_sent = true;
                let (terminal, session, size) = (p.terminal.clone(), p.session.clone(), p.cells);
                if let Some(terminal) = terminal {
                    let machine = place.machine.clone();
                    self.effects.push(Effect::Attach { machine, pane, terminal, session, size });
                }
            }
        }
    }

    fn on_sessions_names(&mut self, pane: PaneId, place: &Place) {
        let Some(m) = self.machines.get(&place.machine) else { return };
        if let Some(p) = self.panes.get_mut(&pane)
            && let Some(t) = m.sessions.iter().flat_map(|s| &s.terminals).find(|t| Some(&t.id) == p.terminal.as_ref())
        {
            p.name = Some(t.name.clone());
            p.command = Some(t.command.clone()).filter(|c| !c.is_empty());
            p.title = t.title.clone();
            p.folder = t.folder.as_ref().map(|f| f.display().to_string());
        }
    }
}

/// The pane to focus once `gone` has left its tab: the one before it in
/// tree order, else the one after, else the first.
pub(super) fn nearest(old: &[PaneId], gone: PaneId, now: &[PaneId]) -> PaneId {
    let Some(i) = old.iter().position(|p| *p == gone) else { return now[0] };
    old[..i].iter().rev().chain(old[i + 1..].iter()).find(|p| now.contains(p)).copied().unwrap_or(now[0])
}
