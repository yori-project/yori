//! The window's side of git: changes views as tabs in
//! their session's group, their commands, keys and clicks; the
//! branch switcher and switching, told first what comes along. Every
//! read and change is a [`GitJob`] for the bridge, run as git through an
//! exec on the repository's machine, which its daemon allows an Owner of
//! the machine only (D3); the app only doesn't offer it to others.

mod discard;
mod git_jobs;
mod staging;
mod switcher;
mod view_input;

use super::agent_tools::{Focus, Origin, RequestedBy};
use super::{Effect, Workspace};
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::changes::{GitJob, View};
use crate::model::layout::{Node, PaneId, Tab, TabId};
use crate::model::layout_card::Asked;
use crate::model::machines::{MachineId, Place};
use std::path::PathBuf;

/// A branch switch, as asked.
#[derive(Debug, Clone, PartialEq)]
pub struct Switch {
    /// The repository's machine.
    pub machine: MachineId,
    /// Its top folder.
    pub root: PathBuf,
    /// The branch.
    pub branch: String,
    /// Made first, from `HEAD`.
    pub create: bool,
    /// The changes view it was asked from, if one.
    pub view: Option<PaneId>,
}

impl Workspace {
    // ---- the tabs ----

    /// The session a changes tab sits with, if it is one.
    pub fn changes_place(&self, tab: TabId) -> Option<&Place> {
        self.changes.values().find(|v| v.tab == tab).and_then(|v| v.place.as_ref())
    }

    /// Each changes view's tab, after its session's last tab, or at
    /// the strip's end when that session has no tab drawn.
    pub(super) fn place_changes_tabs(&self, tabs: &mut Vec<Tab>) {
        for (pane, view) in &self.changes {
            let tab = Tab::new(view.tab, Node::Pane(*pane), *pane);
            let after = view
                .place
                .as_ref()
                .and_then(|place| {
                    tabs.iter().rposition(|t| self.strip.tab_keys.get(&t.id).map(|(p, _)| p) == Some(place))
                })
                // Its session's other changes tabs come before it too.
                .map(|i| {
                    let mut i = i + 1;
                    while i < tabs.len()
                        && self.changes.get(&tabs[i].stored_focus()).is_some_and(|v| v.place == view.place)
                    {
                        i += 1;
                    }
                    i
                });
            match after {
                Some(i) => tabs.insert(i, tab),
                None => tabs.push(tab),
            }
        }
    }

    /// Close `pane` if it is a changes view's.
    pub(super) fn close_changes(&mut self, pane: PaneId) -> bool {
        if self.changes.remove(&pane).is_none() {
            return false;
        }
        if self.win().switcher.as_ref().is_some_and(|s| s.pane == pane) {
            self.win_mut().switcher = None;
        }
        self.rebuild();
        self.layout_changed = true;
        true
    }

    /// The changes view the commands act on: the one focused, else the
    /// one opened last.
    pub fn changes_view(&self) -> Option<(PaneId, &View)> {
        let focused = self.keyboard_pane();
        if let Some(p) = focused
            && let Some(v) = self.changes.get(&p)
        {
            return Some((p, v));
        }
        self.changes.iter().next_back().map(|(p, v)| (*p, v))
    }

    pub(super) fn view_pane(&self) -> Result<PaneId, Said> {
        self.changes_view().map(|(p, _)| p).ok_or_else(|| refusals::no_changes_view().into())
    }

    pub(super) fn push_jobs(
        &mut self,
        pane: Option<PaneId>,
        machine: &MachineId,
        jobs: impl IntoIterator<Item = GitJob>,
    ) {
        // A machine forgotten: git runs there no more.
        if self.removed(machine).is_some() {
            return;
        }
        for job in jobs {
            self.effects.push(Effect::Git { pane, machine: machine.clone(), job });
        }
    }

    /// The machine and folder of the focused pane's terminal, where git
    /// may run: an Owner's machine only.
    fn focused_repository(&self) -> Result<(PaneId, MachineId, PathBuf), Said> {
        let id = self.keyboard_pane().ok_or_else(refusals::no_pane)?;
        if let Some(v) = self.changes.get(&id) {
            return Ok((id, v.machine.clone(), v.root().cloned().unwrap_or_else(|| v.folder.clone())));
        }
        let pane = self.panes.get(&id).ok_or_else(refusals::no_folder_here)?;
        let m = self.machines.get(&pane.machine).ok_or_else(refusals::no_longer_dialed)?;
        if m.is_shared() {
            return Err(refusals::only_owner_git(Theirs::name(&m.name)).into());
        }
        let folder = pane.folder.as_ref().map(PathBuf::from).filter(|f| f.is_absolute());
        let folder = folder.ok_or_else(refusals::folder_not_known)?;
        Ok((id, pane.machine.clone(), folder))
    }

    /// Open the changes view of the focused pane's repository, or go to
    /// the one open (from the pane bar's diff).
    pub fn open_changes(&mut self) -> Result<(), Said> {
        let (from, machine, folder) = self.focused_repository()?;
        if self.changes.contains_key(&from) {
            return Ok(());
        }
        let place = self.place_of_pane(from).cloned();
        self.open_changes_of(
            &machine,
            folder,
            Origin { requested_by: RequestedBy::Person, place, host: Some(from), focus: Focus::User },
            None,
        )
    }

    /// Why the focused pane has no changes to show.
    pub(super) fn changes_refused(&self) -> Option<Said> {
        self.focused_repository().map_or_else(Some, |(_, machine, _)| self.refused_on(&machine))
    }

    /// Open the changes view of `folder`'s repository on `machine`, beside
    /// `place`'s tabs if given, or go to the one open.
    pub(super) fn open_changes_of(
        &mut self,
        machine: &MachineId,
        folder: PathBuf,
        origin: Origin,
        target_file: Option<String>,
    ) -> Result<(), Said> {
        if origin.requested_by == RequestedBy::Person {
            self.place_for(Asked::view())?;
        }
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        let root = self.git.status(machine, &folder).map(|s| s.root.clone()).unwrap_or(folder);
        let open =
            self.changes.iter().find(|(_, v)| v.machine == *machine && (v.folder == root || v.root() == Some(&root)));
        let (pane, defer) = if let Some((pane, _)) = open {
            let pane = *pane;
            self.check_viewer(pane)?;
            (pane, self.pane_active(pane))
        } else {
            self.room_for_a_tab()?;
            let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
            let pane = self.layout.new_pane_id();
            let tab = self.tab_for_origin(&origin);
            let mut view = View::new(machine.clone(), name, root, tab, origin.place);
            view.shown = true;
            self.changes.insert(pane, view);
            self.rebuild();
            (pane, false)
        };
        self.present_pane(pane, origin.focus);
        let view = self.changes.get_mut(&pane).expect("view just opened");
        view.set_target(target_file, defer);
        self.read_view(pane);
        Ok(())
    }

    /// A previously unlisted subfolder can resolve to an open checkout.
    /// Keep the established view, including its draft and outstanding writes.
    fn join_checkout(&mut self, pane: PaneId, root: &std::path::Path) -> bool {
        let Some(new) = self.changes.get(&pane) else { return false };
        if new.read.is_some() || new.busy() || !new.message.is_empty() || new.editing {
            return false;
        }
        let Some(existing) = self.other_checkout(pane, &new.machine, root) else { return false };
        // Resolving a subfolder must not redirect this new view into
        // another window where the existing checkout cannot be shown.
        if self.check_viewer(existing).is_err() {
            return false;
        }
        let focus = self.keyboard_pane() == Some(pane);
        let defer = self.pane_active(existing);
        let target = new.target_file.as_ref().map(|t| t.file.clone());
        self.close_changes(pane);
        let focus = if focus { Focus::Caller(self.layout.current()) } else { Focus::Background };
        self.present_pane(existing, focus);
        self.changes.get_mut(&existing).expect("established view").set_target(target, defer);
        self.read_view(existing);
        true
    }

    fn other_checkout(&self, pane: PaneId, machine: &MachineId, root: &std::path::Path) -> Option<PaneId> {
        self.changes.iter().find_map(|(&id, view)| {
            (id != pane && &view.machine == machine && view.root().is_some_and(|path| path == root)).then_some(id)
        })
    }

    /// Read `pane`'s view again.
    fn read_view(&mut self, pane: PaneId) {
        let Some(v) = self.changes.get_mut(&pane) else { return };
        let machine = v.machine.clone();
        let job = v.want_read();
        self.push_jobs(Some(pane), &machine, job);
    }

    /// One turn: each changes view shown since the last is read again, and
    /// a binary file shown has its sizes asked for. Never on a timer.
    pub(super) fn changes_turn(&mut self) {
        // Shown in any window.
        let shown = self.shown_panes();
        let panes: Vec<PaneId> = self.changes.keys().copied().collect();
        for pane in panes {
            let now = shown.contains(&pane);
            let Some(machine) = self.changes.get(&pane).map(|v| v.machine.clone()) else { continue };
            let unreachable = self.refused_on(&machine);
            let Some(v) = self.changes.get_mut(&pane) else { continue };
            v.unreachable = unreachable;
            let was = std::mem::replace(&mut v.shown, now);
            if !now && was {
                v.reveal_target();
            }
            if now && !was {
                self.read_view(pane);
            }
            let Some(v) = self.changes.get_mut(&pane).filter(|_| now) else { continue };
            let (machine, jobs) = (v.machine.clone(), v.want_for_shown());
            self.push_jobs(Some(pane), &machine, jobs);
        }
    }

    /// The window gained focus: each changes view shown is read again.
    pub(super) fn changes_on_focus(&mut self) {
        // Shown in any window.
        let shown = self.shown_panes();
        let views: Vec<PaneId> = shown.into_iter().filter(|p| self.changes.contains_key(p)).collect();
        for pane in views {
            self.read_view(pane);
        }
    }
}

#[cfg(test)]
mod tests;
