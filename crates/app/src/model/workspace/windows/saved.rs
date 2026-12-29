//! What `window-state.json` keeps of the windows, and taking it back in.

use super::super::super::layout::{MAX_WINDOWS, TabId, WindowId};
use super::super::super::layouts::Layout;
use super::super::super::machines::{MachineId, Place};
use super::super::super::persist::{Saved, SavedAppWindow, SavedLayoutChange, SavedTabRef};
use super::super::layouts::Picked;
use super::super::tabs::is_provisional;
use super::super::{SIDEBAR_MAX, SIDEBAR_MIN, Workspace};
use super::block_panes::Shows;
use super::window_state::WindowState;
use crate::model::layouts::{Changed, Kept, Says};
use crate::model::persist::{SavedTerminal, SavedTurn};
use yori_client::{SessionId, TabId as STabId};
use yori_proto::keeping::{OrUnknown, OtherKeys};

impl Workspace {
    /// Every window as `window-state.json` keeps it, back to front.
    pub(in super::super) fn saved_windows(&self) -> Vec<SavedAppWindow> {
        let mut order: Vec<WindowId> = self.layout.recent().to_vec();
        order.reverse();
        order
            .into_iter()
            .filter_map(|w| {
                let v = self.view_of(w)?;
                let drawn = self.layout.tabs_in(w).into_iter().filter_map(|t| self.saved_tab_ref(t.id));
                let (layout_changes, stack_turns) = saved_changes(v, &self.layouts.yoris_layout);
                Some(SavedAppWindow {
                    id: w.to_string(),
                    width: v.window.0,
                    height: v.window.1,
                    x: v.window_position.map(|p| p.0),
                    y: v.window_position.map(|p| p.1),
                    full_screen: v.full_screen,
                    sidebar_width: v.sidebar_width,
                    sidebar_visible: v.sidebar_visible,
                    layout: v.layout.to_save(),
                    layout_changes,
                    block_terminals: self.saved_terminals(v),
                    block_tabs: self.saved_groups(w, v),
                    stack_turns,
                    tabs: drawn.chain(self.closing_tabs(w)).chain(self.awaited_tabs(w)).collect(),
                    selected: self.saved_selected(w),
                    other: OtherKeys::default(),
                })
            })
            .collect()
    }

    /// The tabs of `window` that aren't drawn while they close and that a
    /// refusal brings back, at the next launch too: until then the window is
    /// theirs.
    fn closing_tabs(&self, window: WindowId) -> impl Iterator<Item = SavedTabRef> {
        let tabs = self.strip.endings.returning_tabs().into_iter();
        let hidden = tabs.filter(move |t| self.layout.tab(*t).is_none() && self.layout.window_of(*t) == Some(window));
        hidden.filter_map(|t| self.saved_tab_ref(t))
    }

    /// Whether a tab of `machine` that isn't drawn may still be: until the
    /// restore is done and the machine has listed its sessions, or isn't one
    /// of this device's any more.
    fn awaits(&self, machine: &MachineId) -> bool {
        !self.restored || self.machines.get(machine).map_or(!self.machines.listed, |m| !m.listed)
    }

    /// The tabs `window` was saved with that aren't drawn yet, as their
    /// machine hasn't answered or a close of the last run isn't settled: an
    /// app that quits before saves the window with them.
    pub(super) fn awaited_tabs(&self, window: WindowId) -> Vec<SavedTabRef> {
        let awaited = |place: &Place, tab: STabId| self.awaits(&place.machine) || self.may_come_back(place, tab);
        let here = self.strip.windows.iter().filter(|((place, tab), w)| **w == window && awaited(place, *tab));
        let mut tabs: Vec<SavedTabRef> = here.filter_map(|((place, tab), _)| tab_ref(place, *tab)).collect();
        tabs.sort_by(|a, b| (&a.machine, &a.session, &a.tab).cmp(&(&b.machine, &b.session, &b.tab)));
        tabs
    }

    /// The tab `window` showed when it was saved, while it waits to be
    /// drawn.
    fn awaited_selected(&self, window: WindowId) -> Option<SavedTabRef> {
        let mut awaited = self.strip.window_selected.iter().filter(|(_, place, _)| self.awaits(&place.machine));
        awaited.find(|(w, ..)| *w == window).and_then(|(_, place, tab)| tab_ref(place, *tab))
    }

    /// Whether `window` has no tab and is to stay open all the same.
    pub(in super::super) fn stays_without_tabs(&self, window: WindowId) -> bool {
        self.view_of(window).is_some_and(|v| v.without_tabs)
    }

    /// A window that has a tab closes with its last one, whatever it was
    /// saved with. The app's own tabs (settings, the Agents view) aren't
    /// kept across launches, so they don't count.
    pub(super) fn note_windows_with_tabs(&mut self) {
        let has_tab = |w: &WindowId| {
            self.layout.tabs_in(*w).iter().any(|t| {
                self.strip.tab_keys.contains_key(&t.id)
                    || self.viewers.contains_key(&t.stored_focus())
                    || self.browsers.panes.contains_key(&t.stored_focus())
            })
        };
        let with: Vec<WindowId> = self.layout.windows().iter().copied().filter(has_tab).collect();
        for window in with {
            self.change_view(window, |v| v.without_tabs = false);
        }
    }

    /// Tab `tab` as `window-state.json` names it, if it is a session's.
    pub(in super::super) fn saved_tab_ref(&self, tab: TabId) -> Option<SavedTabRef> {
        let (place, stab) = self.strip.tab_keys.get(&tab)?;
        tab_ref(place, *stab)
    }

    /// The tab `window` shows, as `window-state.json` keeps it: none while it
    /// showed a kept tab (a later release's) and the person hasn't shown
    /// another there since the restore, so the write keeps the kept one.
    pub(in super::super) fn saved_selected(&self, window: WindowId) -> Option<SavedTabRef> {
        let shown = self.layout.active_in(window).map(|t| t.id);
        let kept = self.strip.kept_selected.get(&window).is_some_and(|instead| !self.restored || *instead == shown);
        if kept {
            return None;
        }
        self.awaited_selected(window).or_else(|| self.saved_tab_ref(shown?))
    }

    /// The restore is done: each window that showed a kept tab keeps it as
    /// its tab shown while it shows what it shows now.
    pub(in super::super) fn settle_kept_selections(&mut self) {
        let windows: Vec<WindowId> = self.strip.kept_selected.keys().copied().collect();
        for w in windows {
            let shown = self.layout.active_in(w).map(|t| t.id);
            self.strip.kept_selected.insert(w, shown);
        }
    }

    /// Whether `t` names a tab a later release added that `window-state.json`
    /// keeps.
    fn names_kept(&self, t: &SavedTabRef) -> bool {
        let place = Place::new(MachineId::new(t.machine.clone()), SessionId::new(t.session.clone()));
        self.strip.kept.get(&place).is_some_and(|k| k.ids.contains(&t.tab))
    }

    /// Take in `saved`'s windows (format 3): each opens, back to front, the
    /// front one current; each tab goes back to the window it was in once
    /// drawn, and each window shows the tab it showed. A window none of
    /// whose tabs come back closes once the restore is done; one saved
    /// without any stays.
    pub(in super::super) fn restore_windows(&mut self, saved: &Saved) {
        let windows: Vec<(WindowId, &SavedAppWindow)> =
            saved.windows.iter().filter_map(|s| Some((WindowId::parse(&s.id)?, s))).take(MAX_WINDOWS).collect();
        if windows.is_empty() {
            // Format 2's one window.
            if saved.selected.as_ref().is_some_and(|t| self.names_kept(t)) {
                self.strip.kept_selected.insert(self.layout.current(), None);
            }
            return;
        }
        // The first launch's window takes the place of the first saved one,
        // so the bound counts only the windows saved.
        let first = self.layout.current();
        let base = self.windows.remove(&first).unwrap_or_else(WindowState::blank);
        for (n, (id, s)) in windows.iter().enumerate() {
            if n == 0 {
                self.layout.rename_window(first, *id);
            } else if !self.layout.open_window(*id) {
                continue;
            }
            // An only window has none because it was given none yet, not to be
            // left so once there is another.
            let without_tabs = windows.len() > 1 && !saved.holds_tabs(s);
            let mut state = state_as_saved(&base, s);
            state.restore_blocks(&self.layouts.yoris_layout);
            self.windows.insert(*id, WindowState { without_tabs, ..state });
            self.await_tabs(*id, s);
            self.restore_terminals(*id, s);
            if let Some((name, text)) = s.layout.as_deref().and_then(crate::model::layouts::shipped) {
                self.show_shipped(*id, name, text);
            }
            self.layout.touch(*id);
        }
        if let Some((front, _)) = windows.last() {
            self.enter(*front);
        }
        // The front window's selected tab is the strip's.
        self.strip.selected = windows.last().and_then(|(_, s)| s.selected.as_ref()).and_then(tab_key);
    }

    fn saved_terminals(&self, state: &WindowState) -> Vec<SavedTerminal> {
        state
            .block_panes
            .given()
            .filter_map(|(shows, pane, place)| {
                let terminal = self.panes.get(&pane)?.terminal.as_ref()?.as_str().to_owned();
                let chosen = match shows {
                    Shows::Picked => None,
                    Shows::Chosen { layout, node } => Some((layout.clone(), node.as_str().to_owned())),
                };
                Some(SavedTerminal {
                    machine: place.machine.to_string(),
                    session: place.session.as_str().to_owned(),
                    terminal,
                    chosen,
                    other: OtherKeys::default(),
                })
            })
            .collect()
    }

    fn restore_terminals(&mut self, window: WindowId, saved: &SavedAppWindow) {
        for given in &saved.block_terminals {
            let shows = match &given.chosen {
                Some((layout, node)) => Shows::Chosen { layout: layout.clone(), node: node.as_str().into() },
                None => Shows::Picked,
            };
            let place = Place::new(MachineId::new(&given.machine), SessionId::new(&given.session));
            self.give_block(window, &shows, Some((place, yori_client::TerminalId::new(&given.terminal))));
        }
    }

    /// The tabs `saved` has go to `window` once drawn, and it shows the one
    /// it showed.
    fn await_tabs(&mut self, window: WindowId, saved: &SavedAppWindow) {
        self.strip.windows.extend(saved.tabs.iter().filter_map(tab_key).map(|key| (key, window)));
        let Some(selected) = &saved.selected else { return };
        if let Some((place, tab)) = tab_key(selected) {
            self.strip.window_selected.push((window, place, tab));
        }
        if self.names_kept(selected) {
            self.strip.kept_selected.insert(window, None);
        }
    }
}

/// What the person changed in the layouts `window` showed.
fn saved_changes(window: &WindowState, yoris: &Layout) -> (Vec<OrUnknown<SavedLayoutChange>>, Vec<SavedTurn>) {
    let mut changes = Vec::new();
    let mut turns = Vec::new();
    for (layout, kept) in window.layout_changes(yoris) {
        if let Says::First(child) = kept.changed.says {
            turns.push(SavedTurn {
                layout,
                stack: kept.changed.node.as_str().into(),
                first: kept.was,
                child,
                other: OtherKeys::default(),
            });
        } else {
            changes.push(OrUnknown::Known(SavedLayoutChange::of((layout, kept))));
        }
    }
    (changes, turns)
}

fn stack_change(turn: &SavedTurn) -> (String, Kept) {
    let changed = Changed { node: turn.stack.as_str().into(), below: None, says: Says::First(turn.child.clone()) };
    (turn.layout.clone(), Kept { changed, was: turn.first.clone() })
}

/// A window of its size, place and sidebar as `saved` has them, and the rest
/// as `base` has it.
fn state_as_saved(base: &WindowState, saved: &SavedAppWindow) -> WindowState {
    let mut state = WindowState::opened_from(base);
    state.window = (saved.width.max(640.0), saved.height.max(400.0));
    state.window_position = saved.x.zip(saved.y);
    state.sidebar_visible = saved.sidebar_visible;
    state.sidebar_width = saved.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
    state.full_screen = saved.full_screen;
    let changes = saved.layout_changes.iter().filter_map(OrUnknown::known).map(SavedLayoutChange::kept);
    state.layout =
        Picked::saved(saved.layout.as_deref(), changes.chain(saved.stack_turns.iter().map(stack_change)).collect());
    state.layout.panes = saved.block_tabs.clone();
    state
}

/// The session and the id of the tab `saved` names, if it is an id.
pub(super) fn tab_key(saved: &SavedTabRef) -> Option<(Place, STabId)> {
    let place = Place::new(MachineId::new(saved.machine.clone()), SessionId::new(saved.session.clone()));
    Some((place, STabId::parse(&saved.tab)?))
}

/// Tab `tab` of `place` as the saved state names it, once its session has
/// its id.
fn tab_ref(place: &Place, tab: STabId) -> Option<SavedTabRef> {
    (!is_provisional(place)).then(|| SavedTabRef {
        machine: place.machine.as_str().to_string(),
        session: place.session.as_str().to_string(),
        tab: tab.to_string(),
        other: OtherKeys::default(),
    })
}

#[cfg(test)]
mod tests;
