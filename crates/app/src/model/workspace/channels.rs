//! The channels this app holds open on a machine: a connection has the
//! protocol's [`CHANNELS`], shared by attached terminals, file transfers,
//! commands run there, chat watches, invites waited on and pairing. A
//! terminal is counted against them here before it starts or attaches, so
//! one past them is refused in the app's words and never sent.

use super::super::chat::Watch;
use super::super::machines::MachineId;
use super::Workspace;
use super::tabs::MAX_ATTACHED;
use crate::language::Said;

/// The channels one connection has (the protocol's).
const CHANNELS: usize = yori_proto::MAX_CHANNELS as usize;

impl Workspace {
    /// Whether a new terminal may start on `machine`: its attach would be
    /// refused otherwise ([`Workspace::attach_refused`]), so none starts
    /// that its pane couldn't then show.
    pub(super) fn room_for_a_terminal(&self, machine: &MachineId) -> Result<(), Said> {
        self.attach_refused(machine).map_or(Ok(()), |why| Err(why.into()))
    }

    /// Why one more terminal can't attach on `machine` now, in the app's
    /// words: every channel there is held, or [`MAX_ATTACHED`] terminals
    /// are held in all. `None` when it can.
    pub(super) fn attach_refused(&self, machine: &MachineId) -> Option<String> {
        (self.channels_held(machine) >= CHANNELS || self.terminals_held(|_| true) >= MAX_ATTACHED).then(|| {
            format!(
                "close some panes first: at most {CHANNELS} channels are open to one machine (its terminals, chats, \
                 invites and pairing), and {MAX_ATTACHED} terminals in all"
            )
        })
    }

    /// How many channels this app holds open on `machine` for longer than
    /// a request: its terminals ([`Workspace::terminals_held`]), its chat
    /// watches opening or open, the invites the Share dialog waits on or is
    /// making there, and on this machine the nearby watch and a pairing
    /// under way. A request
    /// that holds one only while it runs (a file read or saved, a command
    /// run there) isn't counted.
    fn channels_held(&self, machine: &MachineId) -> usize {
        let terminals = self.terminals_held(|m| m == machine);
        let watching = |w: &Watch| matches!(w, Watch::Opening | Watch::Open);
        let chats = self.chats.iter().filter(|(k, c)| &k.machine == machine && watching(&c.watch)).count();
        let invites = self.invitations.values().filter(|i| &i.machine == machine).count();
        let making = self
            .windows()
            .filter_map(|(_, w)| w.share.as_ref())
            .filter(|s| &s.machine == machine && s.making.is_some())
            .count();
        terminals + chats + invites + making + self.pairing_channels(machine)
    }

    /// How many terminals this app holds on the machines `on` picks:
    /// attached, or started at its asking and not answered yet (each
    /// attaches once it has started).
    fn terminals_held(&self, on: impl Fn(&MachineId) -> bool) -> usize {
        let attached = self.panes.values().filter(|p| on(&p.machine) && p.attach_sent).count();
        let starting = self
            .strip
            .pending
            .iter()
            .filter(|p| on(&p.place.machine) && !p.failed && p.op.waits_for().is_some())
            .count();
        attached + starting
    }

    /// The channels pairing holds on `machine`: this machine's nearby watch
    /// while it looks, and a pairing under way.
    fn pairing_channels(&self, machine: &MachineId) -> usize {
        if machine != self.machines.local_id() {
            return 0;
        }
        let looking = usize::from(self.connect.nearby.looking);
        let pairing = usize::from(self.connect.pairing.as_ref().is_some_and(|p| !p.is_over()));
        looking + pairing
    }
}

#[cfg(test)]
mod tests;
