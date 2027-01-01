//! Which window lists each terminal and session, kept settled as tabs move
//! between windows.

use super::super::super::layout::WindowId;
use super::super::super::machines::{MachineId, Place};
use super::super::Workspace;
use std::collections::{BTreeSet, HashMap};
use yori_client::TerminalId;

impl Workspace {
    /// Whether the current window's sidebar lists terminal `terminal` of
    /// `place` (by terminal: the owner, "I only
    /// want to see what is open in that window"): its window here, as
    /// [`Workspace::settle_terminal_windows`] keeps it.
    pub fn lists_terminal(&self, place: &Place, terminal: &TerminalId) -> bool {
        match self.terminal_window(&place.machine, terminal) {
            Some(w) => w == self.layout.current(),
            None => self.lists_session(place),
        }
    }

    /// The window terminal `terminal` of `machine` is in on this device, as
    /// [`Workspace::settle_terminal_windows`] keeps it after every change:
    /// a lookup, never a search.
    pub fn terminal_window(&self, machine: &MachineId, terminal: &TerminalId) -> Option<WindowId> {
        self.terminal_windows.get(&(machine.clone(), terminal.clone())).copied()
    }

    /// Give every listed terminal its window, once, and keep it: so a
    /// terminal's row never shows in a window it isn't in, even for the moment
    /// between its pane and its listing.
    /// - Shown in a pane: that pane's window.
    /// - Not shown, but being started here (its session has a pane still
    ///   waiting for its terminal): that pane's window.
    /// - Neither, and new here: the window holding its session's tabs, else
    ///   the one focused last; kept from then on.
    /// - Its pane closed: it stays where it was until it's no longer listed.
    /// - Its window closed: where a new one goes.
    pub(in super::super) fn settle_terminal_windows(&mut self) {
        let open: BTreeSet<WindowId> = self.layout.windows().iter().copied().collect();
        // What each pane shows, and where.
        let mut shown: Vec<((MachineId, TerminalId), WindowId)> = Vec::new();
        let mut starting: HashMap<Place, WindowId> = HashMap::new();
        for (id, p) in self.panes.shown() {
            let Some(w) = self.layout.window_of_pane(id) else { continue };
            match &p.terminal {
                Some(t) => shown.push(((p.machine.clone(), t.clone()), w)),
                None => {
                    if let Some(place) = self.place_of_pane(id) {
                        starting.insert(place.clone(), w);
                    }
                }
            }
        }
        for (key, w) in shown {
            self.terminal_windows.insert(key, w);
        }
        // Listed terminals, by machine (only those listed now: a machine not
        // answered yet keeps what it had).
        let mut listed: BTreeSet<(MachineId, TerminalId)> = BTreeSet::new();
        let mut fresh: Vec<(Place, TerminalId)> = Vec::new();
        for m in self.machines.list.iter().filter(|m| m.listed) {
            for s in &m.sessions {
                for t in &s.terminals {
                    let key = (m.id.clone(), t.id.clone());
                    let home = self.terminal_windows.get(&key).filter(|w| open.contains(w));
                    if home.is_none() {
                        fresh.push((Place::new(m.id.clone(), s.id.clone()), t.id.clone()));
                    }
                    listed.insert(key);
                }
            }
        }
        let last = self.layout.recent().first().copied().unwrap_or(self.layout.current());
        for (place, terminal) in fresh {
            let session_window = || {
                self.layout
                    .recent()
                    .iter()
                    .copied()
                    .find(|w| self.layout.tabs_in(*w).iter().any(|t| self.place_of_tab(t.id) == Some(&place)))
            };
            let w = starting.get(&place).copied().or_else(session_window).unwrap_or(last);
            self.terminal_windows.insert((place.machine.clone(), terminal), w);
        }
        let answering: BTreeSet<MachineId> =
            self.machines.list.iter().filter(|m| m.listed).map(|m| m.id.clone()).collect();
        self.terminal_windows.retain(|key, _| !answering.contains(&key.0) || listed.contains(key));
    }

    /// The window whose tabs a session's row lists under its machine in
    /// the current window's sidebar: a session is listed
    /// in each window holding a tab of it, and one open in no window in
    /// the focused window's (the one focused last when none has the focus).
    pub fn lists_session(&self, place: &Place) -> bool {
        let here = self.layout.current();
        let windows: BTreeSet<WindowId> = self
            .layout
            .tabs()
            .iter()
            .filter(|t| self.place_of_tab(t.id) == Some(place))
            .filter_map(|t| self.layout.window_of(t.id))
            .collect();
        if !windows.is_empty() {
            return windows.contains(&here);
        }
        // With no window of the app focused, the one focused last: never
        // whichever window happens to be drawing.
        let focused = self.windows().into_iter().find(|(_, v)| v.window_focused).map(|(w, _)| w);
        focused.or_else(|| self.layout.recent().first().copied()).unwrap_or(here) == here
    }
}
