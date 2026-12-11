//! An agent's sound, whichever way the app heard its change:
//! a terminal shown live in a pane sounds from that attachment's live
//! changes (`Workspace::on_agent`), any other from its machine's listing,
//! and a pane's status told on attaching or catching up as a listing's
//! would be, on the changes a notification is shown for. All go through
//! one decision: whether it sounds for this person (`Workspace::sounds_of`,
//! the `notify` setting's agents), then the repeat rule.
//!
//! `agent_heard` keeps, per terminal, the last record sounds took, from any
//! channel, so a change sounds once whichever arrives first, however many
//! panes show it, and whether a pane has closed since.

use super::{Sounds, TerminalKey};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::machines::SessionView;
use crate::model::pane::Status;
use crate::model::settings::AgentRepeat;
use crate::model::workspace::Workspace;
use crate::model::workspace::notify::{Kind, called_for_since};
use std::collections::BTreeSet;
use std::time::Instant;
use yori_client::{AgentState, Terminal, TerminalId, TerminalState};

/// An agent's own record as heard: its state and turns ended.
type Record = (AgentState, u64);

/// An agent's turns, as a sound decides by them: how many have ended, and
/// how many of them this person has seen (on any device).
#[derive(Debug, Clone, Copy)]
pub(super) struct Turns {
    pub(super) ended: u64,
    pub(super) seen: u64,
}

impl Workspace {
    /// `machine` listed its sessions again: each running terminal of it no
    /// pane here shows live sounds for its record's change since sounds
    /// last took it ([`Workspace::hear_record`]); what sounds kept of the
    /// terminals it no longer lists goes.
    pub(in crate::model::workspace) fn sound_listed(&mut self, machine: &MachineId) {
        let known = !self.sounds.listened.insert(machine.clone());
        let Some(m) = self.machines.get(machine) else { return };
        let mut listed = BTreeSet::new();
        let mut records = Vec::new();
        for t in m.sessions.iter().flat_map(|s| &s.terminals) {
            listed.insert(t.id.clone());
            if t.state == TerminalState::Running {
                records.push((t.id.clone(), t.agent.as_ref().map(|a| ((a.state, a.turn), a.seen))));
            }
        }
        self.sounds.forget_unlisted(machine, &listed);
        for (terminal, record) in records {
            let key = (machine.clone(), terminal);
            if !shown_live(self, &key) {
                self.hear_record(key, record, known, Instant::now());
            }
        }
    }

    /// `pane`'s attachment told its agent's status, `live` (a change) or as
    /// it is on attaching or catching up. A live change marks its tab and
    /// sounds (`on_agent`), then is what sounds take of its terminal. One
    /// told on attaching sounds only for a change from a record sounds
    /// already hold (made while no channel heard it, as a pane's link was
    /// down), as a listing's would; with no record it is only taken, so
    /// the status on attaching never sounds.
    pub(in crate::model::workspace) fn on_agent_status(&mut self, pane: PaneId, live: bool, now: Instant) {
        if let Some(heard) = self.panes.get_mut(&pane).and_then(|p| p.heard.take()) {
            self.on_agent(pane, heard, now);
        }
        let Some((key, record)) = pane_record(self, pane) else { return };
        if !live {
            // Only against a record sounds hold: one they have none of is
            // as it was, never a change.
            self.hear_record(key, record, false, now);
            return;
        }
        match record {
            Some((record, _)) => self.sounds.agent_heard.insert(key, record),
            None => self.sounds.agent_heard.remove(&key),
        };
    }

    /// Whether `record` of terminal `key` is new to sounds: a pane's live
    /// change another pane (or the listing) hasn't already taken.
    pub(super) fn record_is_new(&self, key: &TerminalKey, record: Option<Record>) -> bool {
        record.is_none_or(|r| self.sounds.agent_heard.get(key) != Some(&r))
    }

    /// Terminal `key`'s record, as a listing or a pane's catch-up told it
    /// with this person's seen turn, compared with what sounds last took
    /// (`called_for_since`: needs you, or a turn ended unseen; nothing for a
    /// machine not `known` before), then taken; its sound plays if that
    /// calls for one. Never back to a lower turn: a listing older than a
    /// pane's status is left.
    fn hear_record(&mut self, key: TerminalKey, record: Option<(Record, u64)>, known: bool, now: Instant) {
        let Some((record, seen)) = record else {
            self.sounds.agent_heard.remove(&key);
            return;
        };
        let before = self.sounds.agent_heard.get(&key).copied();
        if before.is_some_and(|(_, turn)| turn > record.1) {
            return;
        }
        self.sounds.agent_heard.insert(key.clone(), record);
        if let Some(kind) = called_for_since(before, known, record, seen) {
            self.sound_if_theirs(key, kind, Turns { ended: record.1, seen }, now);
        }
    }

    /// Play `kind`'s sound for terminal `key`, if it sounds for this person
    /// (`sounds_of`). A terminal its machine doesn't list has nothing to
    /// decide by, and stays silent.
    pub(super) fn sound_if_theirs(&mut self, key: TerminalKey, kind: Kind, turns: Turns, now: Instant) {
        let theirs = listed_with_session(self, &key).is_some_and(|(s, t)| self.sounds_of(&key.0, s, t, kind));
        if theirs {
            self.sound_agent(key, kind, turns, now);
        }
    }

    /// `kind`'s sound, unless it is off, by `agent_sound_repeat`: once until
    /// the turn that sounded is seen, or at most once every
    /// [`super::AGENT_EVERY`].
    fn sound_agent(&mut self, key: TerminalKey, kind: Kind, turns: Turns, now: Instant) {
        let name = match kind {
            Kind::NeedsYou => self.agent_sounds.needs_you.clone(),
            Kind::Finished => self.agent_sounds.finished.clone(),
            // Never an agent's status: none is an agent's sound.
            Kind::Program | Kind::BellNeedsYou | Kind::Chat => None,
        };
        let Some(name) = name else { return };
        match self.agent_sounds.repeat {
            AgentRepeat::UntilSeen => {
                if self.sounds.agent_muted.contains_key(&key) {
                    return;
                }
                self.sounds.agent_muted.insert(key, sounded_turn(kind, turns));
            }
            AgentRepeat::Every => {
                if self.sounds.agent_last.get(&key).is_some_and(|at| now.duration_since(*at) < super::AGENT_EVERY) {
                    return;
                }
                self.sounds.agent_last.insert(key, now);
            }
        }
        self.sounds.played += 1;
        self.sounds.last = Some(name.clone());
        self.sounds.pending.push(name);
    }
}

/// The turn whose being seen arms a terminal's sound again:
/// the one that ended, for Finished; for Needs you, the turn that ended
/// into the ask (a turn ends as the agent leaves `working`), unless this
/// person has seen it already (an ask in a first turn, or again in a turn
/// seen), then the one under way, so it is armed again once that is seen,
/// with or without a tab here to view.
fn sounded_turn(kind: Kind, turns: Turns) -> u64 {
    if kind == Kind::Finished || turns.ended > turns.seen { turns.ended } else { turns.ended + 1 }
}

/// A pane here shows terminal `key` with its attachment up.
fn shown_live(w: &Workspace, key: &TerminalKey) -> bool {
    w.panes.values().any(|p| p.machine == key.0 && p.terminal.as_ref() == Some(&key.1) && p.status == Status::Live)
}

/// The terminal live `pane` shows, with its agent's record as the pane was
/// last told it and this person's seen turn, as its machine lists it.
fn pane_record(w: &Workspace, pane: PaneId) -> Option<(TerminalKey, Option<(Record, u64)>)> {
    let p = w.panes.get(&pane).filter(|p| p.status == Status::Live)?;
    let terminal = p.terminal.clone()?;
    let seen = w.listed(&p.machine, &terminal).and_then(|t| t.agent.as_ref()).map_or(0, |a| a.seen);
    let record = p.agent.as_ref().and_then(|a| Some(((a.state?, a.turn), seen)));
    Some(((p.machine.clone(), terminal), record))
}

/// Terminal `key` as its machine lists it, with its session.
fn listed_with_session<'a>(w: &'a Workspace, key: &TerminalKey) -> Option<(&'a SessionView, &'a Terminal)> {
    w.sessions_of(&key.0).iter().find_map(|s| s.terminals.iter().find(|t| t.id == key.1).map(|t| (s, t)))
}

impl Sounds {
    /// What agent sounds keep of `machine`'s terminals not in `listed`.
    fn forget_unlisted(&mut self, machine: &MachineId, listed: &BTreeSet<TerminalId>) {
        let keep = |(m, t): &TerminalKey| m != machine || listed.contains(t);
        self.agent_heard.retain(|k, _| keep(k));
        self.agent_muted.retain(|k, _| keep(k));
        self.agent_last.retain(|k, _| keep(k));
    }

    /// `machine` was let go: what agent sounds kept of it goes.
    pub(in crate::model::workspace) fn forget_machine(&mut self, machine: &MachineId) {
        self.forget_unlisted(machine, &BTreeSet::new());
        self.listened.remove(machine);
    }
}

#[cfg(test)]
mod tests;
