//! Who has access to each machine a Share dialog or a person card wants,
//! read for all of them at once: made and dropped by the turn as they
//! open and close, heard as its machine says it changed, one numbered
//! read at a time, at most one a second, none while the machine can't be
//! asked.

use super::super::super::machines::{MachineId, Unreachable};
use super::super::super::person_card::Open;
use super::super::super::share::{Access, AccessRead, ShareEffect, Told};
use super::super::{Effect, Workspace};
use crate::language::Said;
use std::collections::BTreeSet;
use std::time::Instant;

impl Workspace {
    /// Who has access to `machine`, as last read; `None` until read or
    /// while nothing wants it.
    pub fn access_of(&self, machine: &MachineId) -> Option<&Access> {
        self.access_reads.get(machine)?.access.as_ref()
    }

    /// Each turn: an entry for every machine wanted now, heard and read
    /// from when it is made, and none for the rest; each read held back
    /// goes once due. When the next is due, for the window's timer.
    pub(in super::super) fn access_turn(&mut self, now: Instant) -> Option<Instant> {
        let wanted = self.access_wanted();
        let gone: Vec<MachineId> = self.access_reads.keys().filter(|m| !wanted.contains(*m)).cloned().collect();
        for machine in gone {
            self.access_reads.remove(&machine);
            self.effects.push(Effect::Share(ShareEffect::StopHearing { machine }));
        }
        for machine in wanted {
            if self.access_reads.contains_key(&machine) {
                continue;
            }
            self.access_reads.insert(machine.clone(), AccessRead::default());
            self.effects.push(Effect::Share(ShareEffect::Hear { machine: machine.clone() }));
            self.access_read_now(&machine);
        }
        let due: Vec<MachineId> = self
            .access_reads
            .iter()
            .filter(|(m, r)| r.read_again && r.read_due(now) && self.access_unreachable(m).is_none())
            .map(|(m, _)| m.clone())
            .collect();
        for machine in due {
            self.access_read_now(&machine);
        }
        let reachable = |m: &MachineId| self.access_unreachable(m).is_none();
        self.access_reads.iter().filter(|(m, _)| reachable(m)).filter_map(|(_, r)| r.due_at()).min()
    }

    /// The machines who has access is wanted for: every window's Share
    /// dialog's, and every window's person card's on a machine this home
    /// is an Owner of (members can't read it).
    fn access_wanted(&self) -> BTreeSet<MachineId> {
        let mut wanted = BTreeSet::new();
        for view in self.windows.values() {
            if let Some(share) = &view.share {
                wanted.insert(share.machine.clone());
            }
            let Some(Open::Card(card)) = &view.person_card else { continue };
            let Some(machine) = self.place_machine(&card.of) else { continue };
            if self.machines.get(&machine).is_some_and(|m| !m.is_shared()) {
                wanted.insert(machine);
            }
        }
        wanted
    }

    /// Why `machine` can't be asked now, if it can't.
    fn access_unreachable(&self, machine: &MachineId) -> Option<Unreachable> {
        self.machines.get(machine).map_or(Some(Unreachable::NotReached), |m| Unreachable::of(&m.reach))
    }

    /// Read who has access to `machine` now: after one awaited, if one is;
    /// while it can't be asked, once it can (the turn reads it then, as
    /// when a machine not answering answers again on the same client).
    pub(in super::super) fn access_read_now(&mut self, machine: &MachineId) {
        let unreachable = self.access_unreachable(machine).is_some();
        let read = self.next_read + 1;
        let Some(entry) = self.access_reads.get_mut(machine) else { return };
        if unreachable || entry.reading.is_some() {
            entry.read_again = true;
            return;
        }
        self.next_read = read;
        entry.reading = Some(read);
        entry.read_again = false;
        entry.read_at = Some(Instant::now());
        self.effects.push(Effect::Share(ShareEffect::Read { machine: machine.clone(), read }));
    }

    /// Read who has access to `machine` again: now, or once
    /// [`READ_EVERY`](super::super::super::share::READ_EVERY) has passed
    /// since the last read.
    pub(in super::super) fn access_read_soon(&mut self, machine: &MachineId) {
        let Some(entry) = self.access_reads.get_mut(machine) else { return };
        if entry.read_due(Instant::now()) {
            self.access_read_now(machine);
        } else {
            entry.read_again = true;
        }
    }

    /// `machine` was reached by a new client: heard through it, and read
    /// once, where something wants it.
    pub(in super::super) fn access_reached(&mut self, machine: &MachineId) {
        if !self.access_reads.contains_key(machine) {
            return;
        }
        self.effects.push(Effect::Share(ShareEffect::Hear { machine: machine.clone() }));
        self.access_read_now(machine);
    }

    /// Read `read` of `machine` answered: taken only if it is the one
    /// awaited; a failure is said by every dialog and card on it.
    pub(in super::super) fn on_access_read(&mut self, machine: &MachineId, read: u64, result: Result<Access, Said>) {
        let Some(entry) = self.access_reads.get_mut(machine).filter(|e| e.reading == Some(read)) else { return };
        entry.reading = None;
        match result {
            Ok(access) => entry.access = Some(access),
            Err(why) => self.access_failed(machine, why),
        }
        if self.access_reads.get(machine).is_some_and(|e| e.read_again) {
            self.access_read_soon(machine);
        }
    }

    /// Who has access to `machine` couldn't be read: said by every window's
    /// dialog and card on it.
    fn access_failed(&mut self, machine: &MachineId, why: Said) {
        let on_it: Vec<_> = self
            .windows
            .iter()
            .filter(|(_, v)| match &v.person_card {
                Some(Open::Card(card)) => self.place_machine(&card.of).as_ref() == Some(machine),
                _ => false,
            })
            .map(|(w, _)| *w)
            .collect();
        for view in self.windows.values_mut() {
            if let Some(share) = view.share.as_mut().filter(|s| &s.machine == machine) {
                share.said = Some(Told::Refused(why.clone()));
            }
        }
        for window in on_it {
            if let Some(Some(Open::Card(card))) = self.windows.get_mut(&window).map(|v| v.person_card.as_mut()) {
                card.said = Some(why.clone());
            }
        }
    }
}
