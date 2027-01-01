//! How each machine is reached now: its sessions dimmed while it
//! doesn't answer, what its panes say of it, what it offers, and its pins.

use super::super::layout::PaneId;
use super::super::machines::{MachineId, Reach};
use super::super::pane::Status;
use super::Workspace;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::pane::InputError;
use yori_client::Pins;

/// How the daemon is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Daemon {
    /// Connecting (and starting it if none runs).
    Connecting,
    /// Connected.
    Connected,
    /// It can't be reached, and why (`yori` isn't installed: the window says how to fix it).
    Unavailable(String),
}

impl Workspace {
    /// How machine `machine` is reached now (its client's state): its
    /// sessions are dimmed while it doesn't answer, and its panes
    /// say why. Whether anything shown changed.
    pub fn on_machine_reach(&mut self, machine: &MachineId, reach: Reach) -> bool {
        // One no longer kept stays not checked, whatever its last task said.
        if machine != self.machines.local_id() && !self.kept.contains(machine) {
            return false;
        }
        let Some(m) = self.machines.get_mut(machine) else { return false };
        if m.reach == reach {
            return false;
        }
        // Only why it's offline changed: its tooltip says so, drawn with the
        // next frame; nothing to draw now.
        if let (Reach::Offline { last_seen: a, .. }, Reach::Offline { last_seen: b, .. }) = (&m.reach, &reach)
            && a == b
        {
            m.reach = reach;
            return false;
        }
        // Not answering: once reached again, its home may be asked for
        // again if it still isn't known.
        if !reach.answers() {
            self.files.homes_asked.remove(machine);
        }
        let answers_again = !m.reach.answers() && reach.answers();
        m.reach = reach;
        self.machine_changes += 1;
        if self.win().message_about.as_ref() == Some(machine) {
            self.win_mut().message = None;
            self.win_mut().message_about = None;
        }
        self.follow_reach(machine, answers_again);
        true
    }

    /// What follows from `machine`'s new reach: its panes told, and a
    /// question about ending there dimmed while it doesn't answer; reached,
    /// what's installed there looked at (unless it has been) and panes
    /// waiting for it attached; answering again, what its open trees show
    /// read again.
    fn follow_reach(&mut self, machine: &MachineId, answers_again: bool) {
        self.tell_panes_of_reach(machine);
        self.refresh_end_questions(None);
        if self.machines.get(machine).is_some_and(|m| matches!(m.reach, Reach::NotTrusted { .. })) {
            self.close_remote_desktops_for_machine(machine);
        }
        if self.machines.get(machine).is_some_and(|m| matches!(m.reach, Reach::Online { .. })) {
            self.catalog_reached(machine);
        }
        if self.machines.get(machine).is_some_and(|m| m.reach.answers()) {
            self.attach_waiting_panes(Some(machine));
            self.try_open_deferred_default_shell();
        }
        if answers_again {
            self.read_again(machine, None);
            // Its folders kept shown: its listing may have come first, after
            // a launch.
            self.sync_tree(machine);
        }
    }

    /// This machine's client told its connection to its daemon: lost (what
    /// needs it is refused, saying so), or serving. Made again after it
    /// was lost or by a later connection than the last told (the daemon
    /// restarted): what its open trees show is read again.
    pub fn on_local_connection(&mut self, connection: yori_client::Connection) {
        use yori_client::Connection::{Lost, Serving};
        let again = match (self.local_connection, connection) {
            (Some(Lost), Serving { .. }) => true,
            (Some(Serving { nth: before }), Serving { nth }) => nth > before,
            _ => false,
        };
        self.local_connection = Some(connection);
        if again {
            let local = self.machines.local_id().clone();
            self.read_again(&local, None);
        }
        if let Serving { nth } = connection {
            if again || (self.sandbox.watch_conn_nth > 0 && nth > self.sandbox.watch_conn_nth) {
                self.on_sandbox_connection_serving(nth);
            }
            self.try_open_deferred_default_shell();
        }
    }

    /// What `machine`'s panes say of it now: detached, saying why, once it
    /// no longer trusts this home (which never dials it again), not left
    /// reconnecting; its note; keys going again once it is heard.
    fn tell_panes_of_reach(&mut self, machine: &MachineId) {
        let note = self.machine_note(machine);
        let removed = self.machines.get(machine).and_then(|m| match m.reach {
            Reach::NotTrusted { .. } if m.is_shared() => Some(refusals::access_removed(Theirs::name(&m.name))),
            Reach::NotTrusted { .. } => Some(refusals::not_trusted(Theirs::name(&m.name))),
            _ => None,
        });
        for pane in self.panes.values_mut().filter(|p| &p.machine == machine) {
            if let Some(why) = &removed
                && matches!(
                    pane.status,
                    Status::Attaching | Status::Live | Status::Reconnecting | Status::Unreachable | Status::Waiting(_)
                )
            {
                pane.status = Status::Detached(Some(why.clone().into()));
                pane.presence.driver = None;
            }
            pane.machine_note = note.clone();
            if note.is_some() {
                // Its echo can't come now.
                pane.predict.reset();
            }
            // Heard again: keys go again.
            if note.is_none() && pane.error == Some(InputError::KeysNotSent) {
                pane.error = None;
            }
        }
    }

    /// `machine` answers now (or any, with none named, once there is a place
    /// for panes): a pane that waited attaches (its machine's listing may
    /// have come before it was heard, after a launch).
    pub(super) fn attach_waiting_panes(&mut self, machine: Option<&MachineId>) {
        let waiting: Vec<PaneId> = self
            .panes
            .shown()
            .filter(|(_, p)| machine.is_none_or(|m| &p.machine == m) && matches!(p.status, Status::Waiting(_)))
            .map(|(id, _)| id)
            .collect();
        for pane in waiting {
            if let Some(place) = self.place_of_pane(pane).cloned() {
                self.attach_if_ready(pane, &place);
            }
        }
    }

    /// What panes on `machine` say of it now, if anything.
    pub(super) fn machine_note(&self, machine: &MachineId) -> Option<Said> {
        let m = self.machines.get(machine)?;
        let name = Theirs::name(&m.name);
        let said = match &m.reach {
            Reach::NotAnswering => refusals::not_answering(name),
            Reach::Offline { .. } => refusals::offline_reconnecting(name),
            // A machine that only shared sessions: the access was removed.
            Reach::NotTrusted { .. } if m.is_shared() => refusals::still_runs_there(name),
            Reach::NotTrusted { .. } => refusals::not_trusted(name),
            _ => return None,
        };
        Some(said.into())
    }

    /// Machine `machine` was reached.
    pub fn on_machine_connected(&mut self, machine: &MachineId) {
        self.catalog_reached(machine);
        self.history_reached(machine);
        self.chat_reached(machine);
        self.access_reached(machine);
    }

    /// Machine `machine`'s pins, as its client says (`None` for a member).
    pub fn on_machine_pins(&mut self, machine: &MachineId, pins: Option<Pins>) {
        if let Some(m) = self.machines.get_mut(machine) {
            m.pins = pins;
            self.cache_writes.insert(machine.clone());
            self.close_unpinned(machine);
        }
    }
}
