//! Resolve a live request against this device's windows and the caller's listing.
use super::{MachineId, PaneId, Place, TabId, TerminalId, WindowId, Workspace};
use yori_client::{OpenAsked, OpenInApp};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Focus {
    User,
    Caller(WindowId),
    Background,
}

pub(super) struct Origin {
    pub place: Option<Place>,
    pub host: Option<PaneId>,
    pub focus: Focus,
}

impl Workspace {
    /// Only an exact, focused caller can give its keyboard to another pane.
    pub fn on_app_action(&mut self, machine: &MachineId, asked: OpenAsked) {
        if self.machines.get(machine).is_none_or(|m| m.is_shared()) {
            return;
        }
        let caller = asked.terminal_id.map(|id| TerminalId::new(yori_proto::id_address(id)));
        let mut origin = self.origin_of(machine, caller.as_ref());
        let requested = match &asked.target {
            OpenInApp::File(f) => f.focus,
            OpenInApp::Changes(c) => c.focus,
        };
        if requested != Some(true) {
            origin.focus = Focus::Background;
        }
        let result = match asked.target {
            OpenInApp::File(file) => self.present_file(machine, file, origin),
            // Changes always has its own tab. Only file viewers can split a terminal.
            OpenInApp::Changes(changes) => self.open_changes_of(machine, changes.folder.into(), origin, changes.file),
        };
        if let Err(why) = result {
            self.say(why);
        }
    }

    fn origin_of(&self, machine: &MachineId, caller: Option<&TerminalId>) -> Origin {
        let mut origin = Origin { place: None, host: None, focus: Focus::Background };
        let Some(mut id) = caller else { return origin };
        let sessions = self.sessions_of(machine);
        let terminals = || sessions.iter().flat_map(|s| &s.terminals);
        for _ in 0..terminals().count() {
            let Some(t) = self.listed(machine, id) else { break };
            origin.place.get_or_insert_with(|| Place::new(machine.clone(), t.session.clone()));
            if let Some(host) = self.open_host(machine, id) {
                origin.host = Some(host);
                if Some(id) == caller && self.caller_focused(host) {
                    origin.focus = Focus::Caller(self.layout.current());
                }
                break;
            }
            let Some(parent) = &t.parent else { break };
            id = parent;
        }
        origin
    }

    fn open_host(&self, machine: &MachineId, id: &TerminalId) -> Option<PaneId> {
        let shown = self.shown_panes();
        self.layout
            .all_panes()
            .into_iter()
            .filter(|p| self.panes.get(p).is_some_and(|t| &t.machine == machine && t.terminal.as_ref() == Some(id)))
            .min_by_key(|p| (Some(*p) != self.layout.stored_focus(), !shown.contains(p)))
    }

    fn caller_focused(&self, host: PaneId) -> bool {
        self.win().window_focused
            && self.looked_at() == Some(host)
            && self.zoomed_pane().is_none()
            && !self.overlay_busy()
            && !self.chat_typing()
            && self.win().share.is_none()
    }

    pub(super) fn tab_for_origin(&mut self, origin: &Origin) -> TabId {
        let tab = self.layout.new_tab_id();
        if let Some(window) = origin.host.and_then(|p| self.layout.window_of_pane(p)) {
            self.layout.place(tab, window);
        }
        tab
    }

    pub(super) fn may_focus(&self, pane: PaneId, focus: Focus) -> bool {
        match focus {
            Focus::User => true,
            Focus::Caller(window) => self.layout.window_of_pane(pane) == Some(window),
            Focus::Background => false,
        }
    }

    pub(super) fn present_pane(&mut self, pane: PaneId, focus: Focus) {
        if self.may_focus(pane, focus) {
            self.layout.focus(pane);
            self.relayout();
        } else if !self.open_visible(pane) {
            self.presentation.open_marks.insert(pane);
        }
        self.layout_changed = true;
    }

    fn open_visible(&self, pane: PaneId) -> bool {
        self.windows().any(|(window, view)| {
            if self.layout.groups.contains_key(&window) {
                return view.window_shown && self.placement_of(window).is_some_and(|p| p.shown(pane).is_some());
            }
            let Some(tab) = self.layout.active_in(window) else { return false };
            view.window_shown
                && tab.root.contains(pane)
                && (view.zoomed != Some(tab.stored_focus()) || tab.stored_focus() == pane)
        })
    }

    pub(super) fn clear_seen_opens(&mut self) {
        let mut marks = std::mem::take(&mut self.presentation.open_marks);
        marks.retain(|p| self.layout.tab_of(*p).is_some() && !self.open_visible(*p));
        self.presentation.open_marks = marks;
    }

    pub(super) fn pane_active(&self, pane: PaneId) -> bool {
        self.layout.windows().iter().any(|w| self.layout.active_in(*w).is_some_and(|t| t.stored_focus() == pane))
    }
}

#[cfg(test)]
mod tests;
