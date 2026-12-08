//! The window's side of the worktrees tabs (the
//! tab itself is `model::worktrees`): one tab per machine this home owns,
//! opened from the worktrees icon on its sidebar row or `worktrees.open`,
//! this device's own; when it asks its machine (the tab opened or
//! shown again, the window's focus, after a Clean up; its sidebar row,
//! for the icon's count, when its machine is reached, and on focus; one
//! ask of a machine at a time, never on a timer); and its commands.
//!
//! Offering it only to a machine's Owner is a courtesy: the daemon
//! decides who lists and removes worktrees (D3, D27), and says so.

mod acting;
mod reading;

use super::super::layout::{Node, PaneId, Tab, TabId};
use super::super::machines::{MachineId, MachineView};
use super::super::worktrees::WorktreesEffect;
use super::super::worktrees::view::View;
use super::tabs::{Group, MAX_TABS};
use super::{Daemon, Effect, Workspace};
use crate::model::commands::Command;
use std::path::PathBuf;

impl Workspace {
    // ---- which machines list worktrees ----

    /// Why `machine`'s worktrees can't be asked for now, if they can't:
    /// it isn't this home's (only a machine you own), it can't be
    /// reached, or its daemon is from before worktrees.
    pub(super) fn worktrees_refused(&self, machine: &MachineId) -> Option<String> {
        let Some(m) = self.machines.get(machine) else {
            return Some(self.removed(machine).unwrap_or_else(|| "that machine is no longer dialed".into()));
        };
        if m.is_shared() {
            return Some(format!("only an owner of {} lists its worktrees", m.name));
        }
        if let Some(why) = self.refused_on(machine) {
            return Some(why);
        }
        (!m.worktrees_feature).then(|| format!("{}'s Yori is too old to list worktrees: update it", m.name))
    }

    /// How many linked worktrees the icon on `machine`'s sidebar row
    /// counts, if it has the icon: a machine this home
    /// owns whose daemon lists them, with at least one.
    pub fn worktrees_count(&self, machine: &MachineId) -> Option<usize> {
        let owned = self.machines.get(machine).is_some_and(|m| !m.is_shared() && m.worktrees_feature);
        let linked = self.worktrees.listings.get(machine).map_or(0, |l| l.linked());
        (owned && linked > 0).then_some(linked)
    }

    // ---- asking ----

    /// Ask `machine` for its worktrees, unless an ask is under way (it is
    /// then followed by another). Why it wasn't asked, if it couldn't be.
    pub(super) fn ask_worktrees(&mut self, machine: &MachineId) -> Result<(), String> {
        if let Some(why) = self.worktrees_refused(machine) {
            return Err(why);
        }
        if self.worktrees.listings.entry(machine.clone()).or_default().want_read() {
            self.effects.push(Effect::Worktrees(WorktreesEffect::List { machine: machine.clone() }));
        }
        Ok(())
    }

    /// Ask for tab `pane`'s list and its shown worktree's files again; a
    /// machine that can't be asked says why in the tab.
    fn read_worktrees_tab(&mut self, pane: PaneId) {
        let Some(machine) = self.worktrees.views.get(&pane).map(|v| v.machine.clone()) else { return };
        if let Err(why) = self.ask_worktrees(&machine) {
            self.worktrees.listings.entry(machine).or_default().problem = Some(why);
            return;
        }
        self.read_detail_again(pane);
    }

    /// One turn: a tab shown since the last asks again, and so does the
    /// sidebar row of a machine reached since the last.
    /// Nothing is worked out while no tab is open and no row's machine
    /// changed.
    pub(super) fn worktrees_turn(&mut self) {
        if !self.worktrees.views.is_empty() {
            self.worktrees_tabs_turn();
        }
        // The machines whose row asks now and hadn't, or had and no longer does.
        let rows = &self.worktrees.rows_asked;
        let changed: Vec<(MachineId, bool)> = self
            .machines
            .owned()
            .map(|m| (m, self.row_asks(m)))
            .filter(|(m, asks)| *asks != rows.contains(&m.id))
            .map(|(m, asks)| (m.id.clone(), asks))
            .collect();
        for (machine, asks) in changed {
            if !asks {
                self.worktrees.rows_asked.remove(&machine);
            } else if self.worktrees.rows_asked.insert(machine.clone()) {
                let _ = self.ask_worktrees(&machine);
            }
        }
    }

    /// Whether `machine`'s sidebar row asks for its worktrees: answering,
    /// and its daemon lists them (as [`Self::worktrees_refused`] would say
    /// nothing, without its words). Collapsed or not: the icon is on the
    /// machine's own row.
    fn row_asks(&self, machine: &MachineView) -> bool {
        let answers = match machine.id == *self.machines.local_id() {
            true => self.daemon == Daemon::Connected,
            false => machine.reach.answers(),
        };
        machine.worktrees_feature && answers
    }

    fn worktrees_tabs_turn(&mut self) {
        let shown = self.shown_panes();
        let panes: Vec<PaneId> = self.worktrees.views.keys().copied().collect();
        for pane in panes {
            let now = shown.contains(&pane);
            let Some(view) = self.worktrees.views.get_mut(&pane) else { continue };
            let was = std::mem::replace(&mut view.shown, now);
            if now && !was {
                self.read_worktrees_tab(pane);
            }
            if now {
                self.ask_for_diff_shown(pane);
            }
        }
    }

    /// The window gained focus: each tab shown asks again, and each
    /// reached machine's row; a machine is asked once for both.
    pub(super) fn worktrees_on_focus(&mut self) {
        let shown = self.shown_panes();
        let tabs: Vec<PaneId> = shown.into_iter().filter(|p| self.worktrees.views.contains_key(p)).collect();
        let mut asked: Vec<MachineId> = Vec::new();
        for pane in tabs {
            asked.extend(self.worktrees.views.get(&pane).map(|v| v.machine.clone()));
            self.read_worktrees_tab(pane);
        }
        let rows: Vec<MachineId> = self.worktrees.rows_asked.iter().cloned().collect();
        for machine in rows.into_iter().filter(|m| !asked.contains(m)) {
            let _ = self.ask_worktrees(&machine);
        }
    }

    // ---- the tabs ----

    /// Open `machine`'s worktrees tab, or go to the one open (one per
    /// machine), and ask for its list.
    pub fn open_worktrees(&mut self, machine: &MachineId) -> Result<(), String> {
        if let Some(why) = self.worktrees_refused(machine) {
            return Err(why);
        }
        let open = self.worktrees.views.iter().find(|(_, v)| &v.machine == machine).map(|(p, _)| *p);
        if let Some(pane) = open {
            self.layout.focus(pane);
            self.relayout();
            self.read_worktrees_tab(pane);
            return Ok(());
        }
        if self.layout.tabs().len() + self.strip.unshown >= MAX_TABS {
            return Err(format!("at most {MAX_TABS} tabs are open on this device: close some first"));
        }
        let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        let pane = self.layout.new_pane_id();
        let mut view = View::new(machine.clone(), name, self.layout.new_tab_id());
        // Asked for here, below: once.
        view.shown = true;
        self.worktrees.views.insert(pane, view);
        self.win_mut().jump = None;
        self.rebuild();
        self.layout.focus(pane);
        self.relayout();
        self.read_worktrees_tab(pane);
        Ok(())
    }

    /// Each worktrees tab, at the strip's end before the window's own
    /// tabs, in the order opened.
    pub(super) fn place_worktrees_tabs(&self, tabs: &mut Vec<Tab>) {
        for (pane, view) in &self.worktrees.views {
            tabs.push(Tab { id: view.tab, root: Node::Pane(*pane), focus: *pane });
        }
    }

    /// `group` with each worktrees tab in it as a group of its own,
    /// labelled as the tab is titled ("studio · worktrees");
    /// the tabs before and after one keep `group`'s label.
    pub(super) fn worktrees_apart(&self, group: Group) -> Vec<Group> {
        let view = |tab: &TabId| self.layout.tab(*tab).and_then(|t| self.worktrees.views.get(&t.focus));
        let mut out: Vec<Group> = Vec::new();
        for tab in &group.tabs {
            match (view(tab), out.last_mut()) {
                (Some(view), _) => out.push(Group { label: view.title(), tabs: vec![*tab], ..group.clone() }),
                (None, Some(last)) if view(&last.tabs[0]).is_none() => last.tabs.push(*tab),
                (None, _) => out.push(Group { tabs: vec![*tab], ..group.clone() }),
            }
        }
        out
    }

    /// Close `pane` if it is a worktrees tab's.
    pub(super) fn close_worktrees(&mut self, pane: PaneId) -> bool {
        if self.worktrees.views.remove(&pane).is_none() {
            return false;
        }
        self.rebuild();
        self.layout_changed = true;
        true
    }

    /// The worktrees tab the commands act on: the one focused, else the
    /// one opened last.
    pub fn worktrees_view(&self) -> Option<(PaneId, &View)> {
        let focused = self.layout.focused().and_then(|p| self.worktrees.views.get(&p).map(|v| (p, v)));
        focused.or_else(|| self.worktrees.views.iter().next_back().map(|(p, v)| (*p, v)))
    }

    // ---- commands ----

    /// `worktrees.open [machine]` (the machine named, else the focused
    /// pane's when this home owns it, else this machine) and
    /// `worktrees.clean-up [path]` (the worktree at that path in the tab
    /// the commands act on, else the selected one: its dialog, which asks
    /// first).
    pub(super) fn worktrees_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        if command == Command::OpenWorktrees {
            let machine = match args.first() {
                Some(who) => self.machines.find(who)?.id.clone(),
                None => self.focused_owned_machine(),
            };
            return self.open_worktrees(&machine);
        }
        let (pane, view) = self.worktrees_view().ok_or("there's no worktrees tab open: `worktrees.open` opens one")?;
        let path = match args.first() {
            Some(path) => PathBuf::from(path),
            None => view.selected.clone().ok_or("which worktree? select one, or give its path")?,
        };
        self.open_clean_up(pane, &path)
    }

    /// The focused pane's machine when this home owns it, else this one.
    fn focused_owned_machine(&self) -> MachineId {
        let focused = self.layout.focused();
        let of_pane = focused.and_then(|p| self.panes.get(&p)).map(|p| p.machine.clone());
        let of_tab = focused.and_then(|p| self.worktrees.views.get(&p)).map(|v| v.machine.clone());
        of_pane
            .or(of_tab)
            .filter(|id| self.machines.get(id).is_some_and(|m| !m.is_shared()))
            .unwrap_or_else(|| self.machines.local_id().clone())
    }
}

#[cfg(test)]
mod tests;
