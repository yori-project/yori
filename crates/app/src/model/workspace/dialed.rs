//! The machines this home dials, as its daemon lists them: a machine let go,
//! its tabs, and the clients the bridge keeps.

use super::super::layout::PaneId;
use super::super::machines::{MachineId, Reach};
use super::super::pane::Status;
use super::Workspace;
use super::effect::Effect;
use super::prompt::Asked;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use std::collections::{BTreeMap, BTreeSet};
use yori_client::Machine;

impl Workspace {
    /// The machines this home dials, as its daemon listed them, told whenever
    /// they change: the sidebar shows each, and the bridge is told which to
    /// keep a client of. One no longer listed is let go at once
    /// ([`Workspace::let_go`]); one renamed shows its new name in its row, its
    /// groups' labels and its panes' notes.
    pub fn on_machines(&mut self, dialed: Vec<Machine>) {
        let listed: BTreeSet<MachineId> = dialed.iter().map(|m| MachineId::of(&m.fingerprint)).collect();
        // Recorded again while its tabs were still open: they come back
        // from its structure, in place of those kept.
        let back: Vec<MachineId> = self.forgotten.keys().filter(|id| listed.contains(*id)).cloned().collect();
        for id in back {
            self.forgotten.remove(&id);
            self.strip.pending.retain(|p| p.place.machine != id);
        }
        let local = self.machines.local_id().clone();
        let gone: Vec<super::super::machines::MachineView> =
            self.machines.list.iter().filter(|m| m.id != local && !listed.contains(&m.id)).cloned().collect();
        let names: BTreeMap<MachineId, String> =
            self.machines.list.iter().map(|m| (m.id.clone(), m.name.clone())).collect();
        let had_none = self.machines.listed && self.machines.visible_owned().next().is_none();
        self.machines.set_dialed(dialed);
        self.enforce_sandbox_clipboard_guard();
        if had_none {
            self.machine_settings.setup.first_paired = self.machines.visible_owned().next().map(|m| m.id.clone());
        }
        self.follow_machines(&names);
        for view in gone {
            self.let_go(view);
        }
        let notes: Vec<(PaneId, Option<Said>)> =
            self.panes.values().map(|p| (p.id, self.machine_note(&p.machine))).collect();
        for (id, note) in notes {
            if let Some(p) = self.panes.get_mut(&id)
                && !self.forgotten.contains_key(&p.machine)
            {
                p.machine_note = note;
            }
        }
        self.rebuild();
        // An end one of them never answered now can't bring a tab back.
        self.open_first_tab_if_due();
        self.keep_machines();
        self.try_open_deferred_default_shell();
        self.refresh_jump();
    }

    /// Machine `view` is no longer dialed: its panes
    /// stay, detached, saying it was removed, their attachments (and so
    /// its client, once the bridge is told which machines to keep) let go;
    /// what the app knew of its files, git, installed programs and agents
    /// goes, with its launch-cache file. Its tabs stay, as last listed,
    /// while any is open. One listed only from the launch cache (not
    /// answered since launch) holds no panes and just goes.
    fn let_go(&mut self, mut view: super::super::machines::MachineView) {
        let id = view.id.clone();
        let why = Said::from(refusals::machine_removed(Theirs::name(&view.name)));
        let mut detached = Vec::new();
        for pane in self.panes.values_mut().filter(|p| p.machine == id) {
            if pane.attach_sent {
                detached.push(pane.id);
                pane.attach_sent = false;
            }
            pane.status = Status::Detached(Some(why.clone()));
            pane.presence.driver = None;
            pane.machine_note = None;
            pane.git_asked = None;
            pane.predict.reset();
        }
        for pane in detached {
            self.effects.push(Effect::Detach { pane });
        }
        self.files.forget_machine(&id);
        self.files.toggled.remove(&id);
        self.git.forget(&id);
        self.installs.forget(&id);
        self.agents_seen.retain(|(m, _), _| *m != id);
        self.agent_starts.remove(&id);
        // Its agents' notifications go with it.
        self.notifications.forget_machine(&id);
        self.sounds.forget_machine(&id);
        self.chats.forget_machine(&id);
        self.cache_writes.remove(&id);
        self.cache_forgets.insert(id.clone());
        if self.win().message_about.as_ref() == Some(&id) {
            self.win_mut().message = None;
            self.win_mut().message_about = None;
        }
        // A question about it has nothing left to do.
        let about_it = match self.win().prompt.as_ref().map(|p| &p.action) {
            Some(Asked::Forget { machine, .. }) => *machine == id,
            Some(Asked::EndWatched(w)) => w.machine == id,
            _ => false,
        };
        if about_it {
            self.win_mut().prompt = None;
        }
        // Its edits not answered yet are never answered now, nor its ends.
        self.strip.pending.retain(|p| p.place.machine != id);
        self.strip.endings.forget_machine(&id);
        self.ended_news.forget_machine(&id);
        self.held_listings.forget_machine(&id);
        self.close_remote_desktops_for_machine(&id);
        if view.listed && self.has_tabs_on(&id) {
            view.reach = Reach::NotChecked;
            view.live_rtt = None;
            self.forgotten.insert(id, view);
        }
        self.layout_changed = true;
    }

    /// Whether a tab of `machine` is open here: a pane, a viewer or a
    /// changes view.
    fn has_tabs_on(&self, machine: &MachineId) -> bool {
        self.strip.tab_keys.values().any(|(p, _)| &p.machine == machine)
            || self.viewers.values().any(|v| &v.machine == machine)
            || self.changes.values().any(|v| &v.machine == machine)
            || self.history.values().any(|v| &v.machine == machine)
            || self.worktrees.views.values().any(|v| &v.machine == machine)
    }

    /// Why nothing more is done on `machine` here, if this home forgot it
    /// while its tabs were open: "build was removed".
    pub fn removed(&self, machine: &MachineId) -> Option<Said> {
        self.forgotten.get(machine).map(|m| refusals::machine_removed(Theirs::name(&m.name)).into())
    }

    /// Machine `id` as the sidebar lists it, else as it was when it was
    /// forgotten with tabs open.
    pub(in super::super) fn machine_view(&self, id: &MachineId) -> Option<&super::super::machines::MachineView> {
        self.machines.get(id).or_else(|| self.forgotten.get(id))
    }

    /// The machines forgotten here whose tabs are all closed now: nothing
    /// of them is kept any more.
    pub(in super::super) fn drop_forgotten(&mut self) {
        let done: Vec<MachineId> = self.forgotten.keys().filter(|id| !self.has_tabs_on(id)).cloned().collect();
        for id in done {
            self.forgotten.remove(&id);
            self.strip.pending.retain(|p| p.place.machine != id);
        }
    }

    /// Say to the bridge which machines to keep a client of, if that
    /// changed: those with a pane open, or in [`Workspace::tabbed`]
    /// (another part's tabs, say the cached and dimmed ones, which hold
    /// no panes), count as having tabs. Call it again after changing
    /// `tabbed`.
    pub fn keep_machines(&mut self) {
        let with_tabs = self.machines_with_tabs();
        let kept = self.machines.kept(|id| with_tabs.contains(id));
        let all: Vec<MachineId> = self.machines.list.iter().skip(1).map(|m| m.id.clone()).collect();
        for id in &all {
            if !kept.contains(id)
                && let Some(m) = self.machines.get_mut(id)
            {
                m.reach = Reach::NotChecked;
            }
        }
        for id in &kept {
            if !self.kept.contains(id)
                && let Some(m) = self.machines.get_mut(id)
                && m.reach == Reach::NotChecked
            {
                m.reach = Reach::Connecting;
            }
        }
        if kept != self.kept {
            self.kept = kept.clone();
            self.effects.push(Effect::Keep { machines: kept });
        }
    }

    fn machines_with_tabs(&self) -> std::collections::HashSet<MachineId> {
        let mut with_tabs: std::collections::HashSet<MachineId> =
            self.panes.values().map(|p| p.machine.clone()).collect();
        with_tabs.extend(self.tabbed.iter().cloned());
        for b in self.browsers.panes.values() {
            if let crate::model::browser::BrowserMode::RemoteDesktop { machine, .. } = &b.mode {
                with_tabs.insert(machine.clone());
            }
        }
        with_tabs
    }

    /// How many answers the window is still waiting for to reads it
    /// started by itself, nobody asking: whether a machine has git and
    /// what a pane's repository says (the pane bar's), what's installed
    /// on a machine (the catalog's look), a folder's listing (the tree's,
    /// and the one that says where a machine's home is). Each may draw a
    /// frame when it comes, at no time the window can know: `state`'s
    /// `perf.reads_pending` (client.md, Idle).
    pub fn reads_pending(&self) -> usize {
        self.git.pending() + self.installs.pending() + self.files.pending()
    }
}
