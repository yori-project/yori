//! What tabs and panes are called: a session's name, a tab's title, a view's
//! title, and a folder as the pane bar shows it.

use super::super::layout::{PaneId, TabId};
use super::super::machines::MachineId;
use super::super::strip;
use super::Workspace;
use crate::language::messages::{commands, panes};
use crate::language::{Said, Theirs};
use yori_client::SessionId;

impl Workspace {
    /// The name of session `id` on `machine`, as the sidebar shows it.
    pub fn session_name(&self, machine: &MachineId, id: &SessionId) -> Option<&str> {
        self.sessions_of(machine).iter().find(|s| &s.id == id).map(|s| s.name.as_str())
    }

    /// The title of the tab of `pane`, when it is a changes view, a
    /// session's history or a machine's worktrees.
    fn view_title(&self, pane: PaneId) -> Option<Said> {
        let changes = self.changes.get(&pane).map(|v| v.title());
        let history = || self.history.get(&pane).map(|v| v.title(self.place_name(&v.place)));
        changes.or_else(history).or_else(|| self.worktrees.views.get(&pane).map(|v| v.title()))
    }

    /// A tab's title: its focused pane's title, else its session's name.
    pub fn tab_title(&self, tab: TabId) -> Said {
        let theirs = |name: &str| Theirs::name(strip::tab_title(name)).into();
        let Some(t) = self.layout.tab(tab) else { return panes::terminal().into() };
        if self.settings_tab == Some(t.stored_focus()) {
            return commands::settings().into();
        }
        if self.is_agents_view(t.stored_focus()) {
            return panes::agents().into();
        }
        if let Some(v) = self.viewers.get(&t.stored_focus()) {
            return theirs(&v.name());
        }
        if let Some(b) = self.browsers.panes.get(&t.stored_focus()) {
            return theirs(&b.display_title());
        }
        if let Some(title) = self.view_title(t.stored_focus()) {
            return title;
        }
        let Some(pane) = self.panes.get(&t.stored_focus()) else { return panes::terminal().into() };
        // An SSH run's tab is named for what it does.
        if let Some(run) = self.connect.run.as_ref().filter(|r| r.pane == t.stored_focus()) {
            return panes::adding(Theirs::address(&run.dest)).into();
        }
        if pane.title.as_ref().is_some_and(|t| !t.trim().is_empty()) {
            return pane.shown_title();
        }
        self.place_of_tab(tab)
            .and_then(|p| self.place_name(p))
            .or_else(|| pane.session.as_ref().and_then(|s| self.session_name(&pane.machine, s)))
            .map_or_else(|| pane.shown_title(), theirs)
    }

    /// A folder of `machine` as the pane bar shows it, with that machine's
    /// own home folder as `~` where the app knows it ([`Workspace::home_of`]);
    /// else as it is, never shortened with another machine's home.
    pub fn short_folder(&self, machine: &MachineId, folder: &str) -> String {
        match self.home_of(machine).and_then(|h| folder.strip_prefix(&*h.to_string_lossy())) {
            Some("") => "~".into(),
            Some(rest) if rest.starts_with('/') => format!("~{rest}"),
            _ => folder.to_string(),
        }
    }
}
