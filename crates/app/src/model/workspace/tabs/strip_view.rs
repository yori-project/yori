//! What the strip shows: each tab's place and name, and the groups, from the
//! structures with this app's edits drawn over them.

use super::super::super::layout::{PaneId, TabId};
use super::super::super::machines::{Place, Reach};
use super::super::super::structure::{self as st, STab};
use super::super::Workspace;
use super::{Group, is_provisional, read_only_tab};
use crate::language::messages::{panes, words};
use crate::language::{Said, Theirs};
use crate::model::machines::SessionView;
use yori_client::TabId as STabId;

impl Workspace {
    /// The place and structure id of tab `tab`, if it is a session's.
    pub fn place_of_tab(&self, tab: TabId) -> Option<&Place> {
        self.strip.tab_keys.get(&tab).map(|(p, _)| p)
    }

    /// The place of pane `pane`, if it is a session's, in a tab or not.
    pub fn place_of_pane(&self, pane: PaneId) -> Option<&Place> {
        self.strip.pane_keys.get(&pane).map(|(p, _)| p).or_else(|| self.place_of_block(pane))
    }

    /// The structure's id of tab `tab`.
    pub fn tab_key(&self, tab: TabId) -> Option<STabId> {
        self.strip.tab_keys.get(&tab).map(|(_, t)| *t)
    }

    /// The session at `place`, as its machine lists it (or as the launch
    /// cache kept it).
    pub(in super::super) fn place_session(&self, place: &Place) -> Option<&SessionView> {
        self.sessions_of(&place.machine).iter().find(|s| s.id == place.session)
    }

    /// A session's name, as its machine lists it, else the one it was
    /// cached with.
    pub fn place_name(&self, place: &Place) -> Option<&str> {
        self.place_session(place).map(|s| s.name.as_str())
    }

    /// A group's label: the session's name, and the machine's after
    /// ` · ` where it isn't this machine.
    pub fn label(&self, place: &Place) -> Said {
        let name = Theirs::name(self.place_name(place).unwrap_or_default());
        match self.machine_view(&place.machine) {
            Some(m) if m.kind != super::super::super::machines::Kind::Local => {
                words::joined(name, Theirs::name(&m.name)).into()
            }
            _ => name.into(),
        }
    }

    /// The changes, history and worktrees tabs, each where it goes in the
    /// strip.
    pub(super) fn place_view_tabs(&self, tabs: &mut Vec<super::super::super::layout::Tab>) {
        self.place_changes_tabs(tabs);
        self.place_history_tabs(tabs);
        self.place_worktrees_tabs(tabs);
    }

    /// Close `pane` if it is a changes view's, a session history's or a
    /// machine's worktrees tab's.
    pub(super) fn close_view(&mut self, pane: PaneId) -> bool {
        self.close_changes(pane) || self.close_history(pane) || self.close_worktrees(pane)
    }

    /// The strip's groups, in order, each with its tabs.
    pub fn groups(&self) -> Vec<Group> {
        self.session_groups().into_iter().flat_map(|g| self.worktrees_apart(g)).collect()
    }

    /// The strip's groups by session, in order, each with its tabs.
    fn session_groups(&self) -> Vec<Group> {
        let mut out: Vec<Group> = Vec::new();
        // The current window's tabs only.
        let mine = self.layout.window_tabs();
        for tab in mine.iter().copied() {
            // A viewer's tab: in its session's group, or under "files · build".
            let viewer = self.viewers.get(&tab.stored_focus()).filter(|_| self.tab_key(tab.id).is_none());
            let files = viewer.map(|v| v.machine.clone());
            let place = match viewer {
                Some(v) => v.place.clone().filter(|p| mine.iter().any(|t| self.place_of_tab(t.id) == Some(p))),
                // A changes tab sits in its session's group.
                None => self
                    .place_of_tab(tab.id)
                    .or_else(|| self.changes_place(tab.id))
                    .or_else(|| self.history_place(tab.id))
                    .or_else(|| self.browser_place_of_tab(tab.id))
                    .cloned(),
            };
            let files = files.filter(|_| place.is_none());
            match out.last_mut() {
                Some(g) if g.place == place && g.files == files => g.tabs.push(tab.id),
                _ if files.is_some() => {
                    let m = files.as_ref().and_then(|id| self.machine_view(id));
                    let label = match m {
                        Some(m) if m.kind != super::super::super::machines::Kind::Local => {
                            words::joined(panes::files(), Theirs::name(&m.name))
                        }
                        _ => panes::files(),
                    };
                    out.push(Group {
                        label: Some(label.into()),
                        dimmed: false,
                        dulled: files.as_ref().is_some_and(|id| self.dulled(id)),
                        starting: false,
                        reach: m.map(|m| m.reach.clone()).unwrap_or(Reach::Connecting),
                        place: None,
                        files,
                        tabs: vec![tab.id],
                    })
                }
                _ => {
                    let machine = place.as_ref().and_then(|p| self.machine_view(&p.machine));
                    out.push(Group {
                        label: place.as_ref().map(|p| self.label(p)),
                        dimmed: machine.is_some_and(|m| !m.listed),
                        dulled: place.as_ref().is_some_and(|p| self.dulled(&p.machine)),
                        starting: place.as_ref().is_some_and(is_provisional),
                        reach: machine.map(|m| m.reach.clone()).unwrap_or(Reach::Connecting),
                        place,
                        files: None,
                        tabs: vec![tab.id],
                    })
                }
            }
        }
        out
    }

    /// Whether `place`'s tabs are its machine's structure: a shared
    /// session's. Otherwise they are this device's own, a session new
    /// there (not listed yet) included, by what its daemon says
    /// (`SessionView::shared`), never guessed. A member is
    /// told a session is solo only as their role there is taken away: from
    /// then on what their device shows of it is its own, as a forgotten
    /// machine's tabs are: it stays as it was,
    /// to be detached saying why, and each pane closed goes at once, sending
    /// nothing ([`Workspace::settle_homes`]).
    pub(in super::super) fn machine_keeps(&self, place: &Place) -> bool {
        self.place_session(place).is_some_and(|s| s.shared)
    }

    /// What `place`'s tabs look like now: those kept, with this app's edits
    /// drawn over them, less the panes of closes the last run didn't finish.
    pub(super) fn shown_tabs(&self, place: &Place) -> Vec<STab> {
        let mut tabs = self.tabs_with_edits(place);
        for pane in self.strip.endings.waiting.iter().filter(|c| &c.place == place).flat_map(|c| &c.panes) {
            st::apply(&mut tabs, &st::Op::ClosePane(*pane));
        }
        tabs
    }

    /// `place`'s tabs as they are kept: by its machine or, for a solo
    /// session, by this device.
    pub(in super::super) fn kept_tabs(&self, place: &Place) -> Vec<STab> {
        if self.machine_keeps(place) {
            self.machine_tabs(place)
        } else {
            self.strip.own.get(place).map(|o| o.tabs.clone()).unwrap_or_default()
        }
    }

    /// `place`'s tabs as they are kept, with this app's edits drawn over
    /// them.
    pub(in super::super) fn tabs_with_edits(&self, place: &Place) -> Vec<STab> {
        let mut tabs = self.kept_tabs(place);
        for p in self.strip.pending.iter().filter(|p| &p.place == place) {
            st::apply(&mut tabs, &p.op);
        }
        tabs
    }

    /// `place`'s tabs as its machine keeps them.
    pub(in super::super) fn machine_tabs(&self, place: &Place) -> Vec<STab> {
        self.place_session(place)
            .map(|s| {
                if s.structure.tabs.is_empty()
                    && (s.structure.read_only.is_some() || self.strip.viewing.contains(place))
                {
                    read_only_tab(s)
                } else {
                    st::tabs_of(&s.structure)
                }
            })
            .unwrap_or_default()
    }
}
