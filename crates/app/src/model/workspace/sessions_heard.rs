//! What the daemons say of themselves and their sessions: connected or not,
//! this machine's id, each machine's sessions as last listed.

use super::super::machines::{MachineId, SessionView};
use super::super::pane::Status;
use super::ended_footer::EndedLines;
use super::{Daemon, Workspace};
use yori_client::{Session, TerminalId, TerminalState};

impl Workspace {
    /// Connected to the daemon (with a local daemon).
    pub fn on_connected(&mut self) {
        self.on_connected_mode(false);
    }

    /// Connected to this machine's daemon, or opened an in-process daemonless
    /// home (`daemonless == true`).
    pub fn on_connected_mode(&mut self, daemonless: bool) {
        self.daemon = Daemon::Connected;
        if daemonless {
            self.machines.remote_only = true;
            self.machines.local_mut().listed = true;
            for win in self.windows.values_mut() {
                win.quick_start = None;
            }
            self.restore_if_ready();
        } else {
            let local = self.machines.local_id().clone();
            self.catalog_reached(&local);
            self.history_reached(&local);
            self.chat_reached(&local);
            self.access_reached(&local);
        }
        // Add a machine's card, open before the daemon was reached: it
        // watches the machines nearby from now.
        let effects = self.connect.connected();
        self.connect_effects(effects);
    }

    /// This machine's daemon said who this machine is: its id (its key's
    /// fingerprint) and name. Panes made before are this machine's.
    pub fn on_this_machine(&mut self, id: MachineId, name: String) {
        let old = self.machines.local_id().clone();
        for pane in self.panes.values_mut().filter(|p| p.machine == old) {
            pane.machine = id.clone();
        }
        if self.machines.star.as_ref() == Some(&id) {
            self.machines.star = None;
        }
        // Another machine listed under this id (a launch cache's) is this one.
        self.machines.list.retain(|m| m.kind == super::super::machines::Kind::Local || m.id != id);
        self.machines.set_local(id.clone(), name);
        self.rekey(&old, &id);
        self.layout_changed = true;
    }

    /// The daemon can't be reached, and why.
    pub fn on_unavailable(&mut self, why: String) {
        self.daemon = Daemon::Unavailable(why);
        self.rebuild();
    }

    /// This machine's daemon listed its sessions again (see
    /// [`Workspace::on_machine_sessions`]).
    pub fn on_sessions(&mut self, sessions: Vec<Session>) {
        let local = self.machines.local_id().clone();
        self.on_machine_sessions(&local, sessions);
    }

    /// Machine `machine` listed its sessions again: each pane's name,
    /// command, title and folder are the daemon's.
    pub fn on_machine_sessions(&mut self, machine: &MachineId, sessions: Vec<Session>) {
        let Some((sessions, ended)) = self.before_listing(machine, sessions) else { return };
        let Some(m) = self.machines.get_mut(machine) else { return };
        m.set_sessions(sessions.into_iter().map(SessionView::from).collect());
        m.listed = true;
        self.panes_listed(machine);
        // The chats the app watches by itself there.
        self.chat_listed(machine);
        self.remember_agents(machine);
        // What this person has seen there, on any of their devices.
        self.seen_listed(machine);
        // Title-read agents that rang: forgotten once they report, end or go.
        self.settle_bell_asks(Some(machine));
        // Its agents' notifications, shown and withdrawn.
        self.notify_listed(machine);
        // Its agents' sounds where no pane hears them live.
        self.sound_listed(machine);
        self.working_listed(machine);
        // Each session's tabs are its structure's, kept for launch.
        self.cache_writes.insert(machine.clone());
        // A solo session's are this device's own.
        self.settle_homes(machine);
        self.restore_if_ready();
        self.rebuild();
        self.send_ops();
        self.finish_last_runs_closes(machine);
        self.open_first_tab_if_due();
        self.after_listing(machine, ended);
        self.try_open_deferred_default_shell();
        self.read_waiting_viewers(machine);
        // Its folders shown: its home is listed now it answers.
        self.sync_tree(machine);
    }

    /// Each pane on `machine` takes its terminal's name, command, title,
    /// folder and program as the listing says them.
    fn panes_listed(&mut self, machine: &MachineId) {
        let Some(m) = self.machines.get(machine) else { return };
        for pane in self.panes.values_mut().filter(|p| &p.machine == machine) {
            let Some(id) = &pane.terminal else { continue };
            let found = m.sessions.iter().find_map(|s| s.terminals.iter().find(|t| &t.id == id).map(|t| (s, t)));
            if let Some((session, t)) = found {
                pane.address = Some(super::super::sidebar::address(session, t));
                pane.name = Some(t.name.clone());
                pane.command = Some(t.command.clone()).filter(|c| !c.is_empty());
                pane.title = t.title.clone();
                pane.folder = t.folder.as_ref().map(|f| f.display().to_string());
                pane.program = t.program.clone();
                if pane.status == Status::Lost && t.state == TerminalState::LostKept {
                    pane.status = Status::LostKept;
                }
            }
        }
    }

    /// Since when each agent on `machine` has been working, as its titles
    /// say: kept for those still working, forgotten for the rest.
    fn working_listed(&mut self, machine: &MachineId) {
        let Some(m) = self.machines.get(machine) else { return };
        let now = std::time::Instant::now();
        let working: Vec<yori_client::TerminalId> = m
            .sessions
            .iter()
            .flat_map(|s| &s.terminals)
            .filter(|t| t.state == TerminalState::Running && super::super::sidebar::title_working(t.title.as_deref()))
            .map(|t| t.id.clone())
            .collect();
        self.working_since.retain(|(mm, t), _| mm != machine || working.contains(t));
        for t in working {
            self.working_since.entry((machine.clone(), t)).or_insert(now);
        }
    }

    /// `machine`'s list `sessions`, to take in now, with what it tells
    /// before it is: the terminals this app removed that it lists no more,
    /// and what the footer says of the panes that go with it. `None` when
    /// it isn't taken in now: held aside for a test, or of a machine not
    /// known.
    fn before_listing(&mut self, machine: &MachineId, sessions: Vec<Session>) -> Option<(Vec<Session>, EndedLines)> {
        let sessions = self.held_listings.hold_back(machine, sessions)?;
        self.machines.get(machine)?;
        let listed: Vec<&TerminalId> = sessions.iter().flat_map(|s| &s.terminals).map(|t| &t.id).collect();
        self.layout_changed |= self.strip.endings.listed(machine, &listed);
        let ended = self.ended_lines(machine, &sessions);
        Some((sessions, ended))
    }

    /// Once `machine`'s list is taken in: an open question about ending
    /// follows who is on it now, and watchers are told who ended a
    /// terminal whose pane went with it (`ended`).
    fn after_listing(&mut self, machine: &MachineId, ended: EndedLines) {
        self.refresh_end_questions(Some(machine));
        self.say_ended(ended);
    }

    /// The sessions of `machine`, as last listed (as it was forgotten,
    /// for one whose tabs are still open).
    pub fn sessions_of(&self, machine: &MachineId) -> &[SessionView] {
        self.machine_view(machine).map(|m| m.sessions.as_slice()).unwrap_or(&[])
    }

    /// This machine's sessions, as last listed.
    pub fn local_sessions(&self) -> &[SessionView] {
        &self.machines.local().sessions
    }

    /// Terminal `id` on `machine`, as last listed.
    pub fn listed(&self, machine: &MachineId, id: &TerminalId) -> Option<&yori_client::Terminal> {
        self.sessions_of(machine).iter().flat_map(|s| &s.terminals).find(|t| &t.id == id)
    }
}
