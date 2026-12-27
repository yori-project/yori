//! The bell's sound and the tab's bell mark: a bell in any
//! pane's live output plays the `bell_sound` setting, viewed or not,
//! once per terminal until seen, and marks its tab unless that
//! tab is viewed. All of it is this app's, in memory: nothing is
//! sent to a daemon.
//!
//! An agent's sounds: its status, as its daemon says it
//! changes, plays "needs you" or "finished", viewed or not, for
//! the agents the `notify` setting covers, pane or not (`agent_sound.rs`), and
//! a pane's change marks its tab as a bell does; once per terminal until seen,
//! or at most once every [`AGENT_EVERY`]. While a terminal's program reports a
//! status, its bells mark but don't sound.
//!
//! "Seen" for an agent is its daemon's, per person: a
//! tab viewed here tells each of its panes' daemons that this person has seen
//! their agent's turns (`Seen`), and an agent's sound under "until seen" is
//! armed again, and the mark its status set goes, once the turn that sounded is
//! seen on any of this person's devices (or its tab is viewed here). The bell
//! keeps its own rules, this app's alone.
//!
//! An agent known only from its title (a catalog agent that doesn't
//! report, read by its title's spinner) that rings the bell while its
//! title shows no spinner **needs you** (`bell_asks`) until its tab is
//! viewed here or its title shows a spinner again, with a notification
//! while out of view.
//! Its bell still sounds and marks once, as above. Like the bell mark,
//! it is this app's alone, in memory: never sent to a daemon or shared
//! with another device. The title it is read from is the pane's own
//! screen's, in the order the program wrote it with its bells, never the
//! daemon's listed title (another channel, which can lag the bell).

use super::Workspace;
use super::dropdown::SoundChoices;
use super::notify::Kind;
use crate::model::layout::{PaneId, TabId};
use crate::model::machines::MachineId;
use crate::model::pane::Heard;
use crate::model::settings::{AgentRepeat, Settings};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use yori_client::{AgentState, TerminalId};

/// With `agent_sound_repeat = "every"`, a terminal's agent sounds at most
/// once in this long.
pub const AGENT_EVERY: Duration = Duration::from_secs(2);

/// An agent's sounds and when they repeat: `None`
/// for a sound that's off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentSounds {
    /// When it stops to ask for something, or fails.
    pub needs_you: Option<String>,
    /// When a turn of its ends.
    pub finished: Option<String>,
    /// Once per terminal until seen, or each change.
    pub repeat: AgentRepeat,
}

impl From<&Settings> for AgentSounds {
    fn from(s: &Settings) -> AgentSounds {
        AgentSounds {
            needs_you: s.needs_you_sound.clone().filter(|_| s.sounds),
            finished: s.finished_sound.clone().filter(|_| s.sounds),
            repeat: s.agent_sound_repeat,
        }
    }
}

/// A terminal, wherever its panes are.
type TerminalKey = (MachineId, TerminalId);

/// The sounds the bell made, and the terminals that wait to be seen
/// before they sound again.
#[derive(Debug, Default)]
pub struct Sounds {
    /// How many sounds the app asked the OS for since it opened (`state`'s
    /// `sounds.played`: the harness can't hear).
    pub played: u64,
    /// The last sound's name.
    pub last: Option<String>,
    /// Sounds for the UI to play, oldest first.
    pub pending: Vec<String>,
    /// Each terminal that sounded and is silent until seen, with whether
    /// its tab has been out of view since: it sounds again once its
    /// tab is viewed after that.
    muted: BTreeMap<TerminalKey, bool>,
    /// Each terminal whose agent sounded and is silent until the turn that
    /// sounded (this one) is seen: their own,
    /// so a bell and an agent never silence each other.
    agent_muted: BTreeMap<TerminalKey, u64>,
    /// When each terminal's agent last sounded, for `"every"`.
    agent_last: BTreeMap<TerminalKey, Instant>,
    /// Each terminal's own record as agent sounds last took it, from a
    /// live pane or a listing (`agent_sound.rs`): what a listing's change
    /// is compared with, so one change sounds once.
    agent_heard: BTreeMap<TerminalKey, (AgentState, u64)>,
    /// The machines whose listing agent sounds have taken (a machine's
    /// first listing sounds nothing).
    listened: BTreeSet<MachineId>,
    /// What the sound rows' drop-down lists offer and show.
    pub choices: SoundChoices,
}

impl Sounds {
    /// The terminals silent until seen, for `state`.
    pub fn muted(&self) -> impl Iterator<Item = &TerminalId> {
        self.muted.keys().map(|(_, t)| t)
    }

    /// Take the sounds waiting to be played.
    pub fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending)
    }

    /// Play `name` once, as the settings tab does when one is picked.
    pub fn preview(&mut self, name: &str) {
        self.played += 1;
        self.last = Some(name.to_string());
        self.pending.push(name.to_string());
    }
}

impl Workspace {
    /// A choice `value` clicked in the settings tab's row for `key`: a
    /// sound row's sound plays once, whether or not it was chosen already;
    /// "off", and every other row's choice, play nothing. Whether it played.
    pub fn preview_choice(&mut self, key: &str, value: &str) -> bool {
        if !super::SoundRow::ALL.iter().any(|row| row.key() == key) || value == "off" {
            return false;
        }
        self.sounds.preview(value);
        true
    }

    /// The tab being viewed in the current window: the one shown,
    /// while the window has the focus and isn't minimised or hidden.
    pub fn viewed_tab(&self) -> Option<TabId> {
        (self.win().window_focused && self.win().window_shown).then(|| self.layout.active().map(|t| t.id)).flatten()
    }

    /// The panes of every tab viewed: each shown window's
    /// tab shown, while one of the app's windows has the focus.
    fn viewed_panes(&self) -> Vec<PaneId> {
        self.viewed_tabs().into_iter().filter_map(|t| self.layout.tab(t)).flat_map(|t| t.root.panes()).collect()
    }

    /// Whether `tab` has the bell mark: one of its panes rang while it
    /// wasn't viewed, and it hasn't been viewed since.
    pub fn tab_bell(&self, tab: TabId) -> bool {
        let marked = |p: &crate::model::pane::Pane| p.bell_unseen || p.agent_mark.is_some();
        self.layout.tab(tab).is_some_and(|t| {
            t.root
                .panes()
                .iter()
                .any(|p| self.presentation.open_marks.contains(p) || self.panes.get(p).is_some_and(marked))
        })
    }

    /// `pane`'s program rang the bell in its live output: its sound, unless
    /// its terminal waits to be seen or the sound is off;
    /// and its tab's mark, unless that tab is viewed.
    pub(super) fn on_bell(&mut self, pane: PaneId) {
        self.note_viewed();
        let viewed = self.viewed_panes().contains(&pane);
        let Some(p) = self.panes.get_mut(&pane) else { return };
        if !viewed {
            p.bell_unseen = true;
        }
        let key = p.terminal.clone().map(|t| (p.machine.clone(), t));
        // Its program reports a status: that sounds, not its bells.
        if p.agent.as_ref().is_some_and(|a| a.state.is_some()) {
            return;
        }
        let Some(name) = self.bell_sound.clone() else { return };
        if let Some(key) = &key
            && self.sounds.muted.contains_key(key)
        {
            return;
        }
        self.sounds.played += 1;
        self.sounds.last = Some(name.clone());
        self.sounds.pending.push(name);
        if let Some(key) = key {
            // Sounded in front of them: silent until they look away and back.
            self.sounds.muted.insert(key, !viewed);
        }
    }

    /// `pane`'s agent changed so that it calls for `heard`, at
    /// `now`: its tab's mark, unless that tab is viewed; and its
    /// sound, if it sounds for this person, unless that's
    /// off or it repeats too soon.
    pub(super) fn on_agent(&mut self, pane: PaneId, heard: Heard, now: Instant) {
        self.note_viewed();
        let viewed = self.viewed_panes().contains(&pane);
        // The turn whose being seen anywhere takes the mark away: this one,
        // if its daemon doesn't list it seen yet. One it does (an agent
        // asking again with no turn ended since it was seen) is taken away
        // only by viewing its tab here.
        let Some(p) = self.panes.get(&pane) else { return };
        let seen = p.terminal.as_ref().and_then(|t| self.listed(&p.machine, t)).and_then(|t| t.agent.as_ref());
        let seen = seen.map_or(0, |a| a.seen);
        let Some(p) = self.panes.get_mut(&pane) else { return };
        let turns = p.agent.as_ref().map_or(0, |a| a.turn);
        if !viewed {
            p.agent_mark = Some(if turns > seen { turns } else { u64::MAX });
        }
        let Some(terminal) = p.terminal.clone() else { return };
        let key = (p.machine.clone(), terminal);
        let record = p.agent.as_ref().and_then(|a| Some((a.state?, a.turn)));
        // Another pane of it, or its listing, sounded this change already.
        if !self.record_is_new(&key, record) {
            return;
        }
        let kind = match heard {
            Heard::NeedsYou => Kind::NeedsYou,
            Heard::Finished => Kind::Finished,
        };
        self.sound_if_theirs(key, kind, agent_sound::Turns { ended: turns, seen }, now);
    }

    /// Bring "seen" up to what the window shows now: the viewed tab's
    /// panes lose their marks, and a terminal silent until seen
    /// sounds again once its tab is viewed after being out of view.
    pub(super) fn note_viewed(&mut self) {
        self.clear_seen_opens();
        let viewed: Vec<PaneId> = self.viewed_panes();
        let mut in_view = BTreeSet::new();
        for pane in &viewed {
            if let Some(p) = self.panes.get_mut(pane) {
                p.bell_unseen = false;
                p.agent_mark = None;
                if let Some(t) = &p.terminal {
                    in_view.insert((p.machine.clone(), t.clone()));
                }
            }
        }
        let seen = |key: &TerminalKey, left: &mut bool| {
            if in_view.contains(key) {
                !*left
            } else {
                *left = true;
                true
            }
        };
        self.sounds.muted.retain(seen);
        // Viewed here is seen (and said to its daemon, below).
        self.sounds.agent_muted.retain(|key, _| !in_view.contains(key));
        // A title-read agent that rang needs you no more once viewed.
        self.bell_asks.retain(|key, _| !in_view.contains(key));
        self.tell_seen(&viewed);
        // Viewed here withdraws its notification.
        if !in_view.is_empty() {
            self.withdraw_settled(None);
        }
    }

    /// Each of `viewed`'s panes whose agent has ended a turn its daemon
    /// doesn't know this person has seen: told now, once a
    /// turn, through its attachment.
    fn tell_seen(&mut self, viewed: &[PaneId]) {
        for pane in viewed {
            let Some(p) = self.panes.get(pane) else { continue };
            let (Some(terminal), Some(status)) = (&p.terminal, &p.agent) else { continue };
            let listed = self.listed(&p.machine, terminal).and_then(|t| t.agent.as_ref()).map_or(0, |a| a.seen);
            let turn = status.turn;
            if turn > listed.max(p.told_seen) {
                self.effects.push(super::Effect::Seen { pane: *pane, turn });
                if let Some(p) = self.panes.get_mut(pane) {
                    p.told_seen = turn;
                }
            }
        }
    }

    /// `pane`'s program rang the bell in its live output while its own
    /// screen's title showed no spinner. If its terminal's agent is known
    /// only from its title (a catalog agent with no status record), it needs
    /// you from now until its tab is viewed or its title shows a spinner again,
    /// with a notification while out of view. Its bell's sound and mark are
    /// [`Workspace::on_bell`]'s, as ever: nothing more sounds. A bell in the
    /// tab viewed is seen at once.
    pub(super) fn on_idle_bell(&mut self, pane: PaneId) {
        let Some(p) = self.panes.get(&pane) else { return };
        let Some(terminal) = p.terminal.clone() else { return };
        let machine = p.machine.clone();
        // It reports: its record decides, and its bells only mark.
        if p.agent.as_ref().is_some_and(|a| a.state.is_some()) {
            return;
        }
        let key = (machine, terminal);
        if !self.title_read(&key.0, &key.1) || self.bell_asks.contains_key(&key) {
            return;
        }
        // Viewed in any pane of the tab viewed (the same terminal may be in
        // another pane too): seen at once.
        if self.viewed_terminals().contains(&key) {
            return;
        }
        self.bell_asks.insert(key.clone(), Instant::now());
        self.notify_bell_ask(&key);
    }

    /// `pane`'s screen took a title with a spinner: its title-read agent
    /// works again, so it no longer needs you.
    pub(super) fn on_worked(&mut self, pane: PaneId) {
        let Some(p) = self.panes.get(&pane) else { return };
        let Some(terminal) = p.terminal.clone() else { return };
        let machine = p.machine.clone();
        if self.bell_asks.remove(&(machine.clone(), terminal)).is_some() {
            self.withdraw_settled(Some(&machine));
        }
    }

    /// Whether `terminal` on `machine` is an agent known only from its
    /// title: it runs, a catalog agent leads it, and it has no status
    /// record of its own.
    fn title_read(&self, machine: &MachineId, terminal: &TerminalId) -> bool {
        self.listed(machine, terminal).is_some_and(|t| {
            // Unreachable for a while, it still runs: nothing moved on.
            let runs = matches!(t.state, yori_client::TerminalState::Running | yori_client::TerminalState::Unreachable);
            runs && t.agent.is_none() && self.agent_of(machine, t).is_some()
        })
    }

    /// When `terminal` on `machine`, an agent known only from its title,
    /// rang the bell while not working, if it still needs you for that.
    pub fn bell_ask(&self, machine: &MachineId, terminal: &TerminalId) -> Option<Instant> {
        self.bell_asks.get(&(machine.clone(), terminal.clone())).copied()
    }

    /// Forget each title-read agent's ask that no longer holds: on
    /// `machine` (or anywhere), its terminal ended, gone, reporting now or
    /// no longer a catalog agent; or no pane here shows it any more (its
    /// bells can't be heard, and there is no tab to view). Its notification
    /// goes with it.
    pub(super) fn settle_bell_asks(&mut self, machine: Option<&MachineId>) {
        let stale: Vec<TerminalKey> = self
            .bell_asks
            .keys()
            .filter(|(m, _)| machine.is_none_or(|mm| mm == m))
            .filter(|(m, t)| {
                let shown = self.panes.values().any(|p| &p.machine == m && p.terminal.as_ref() == Some(t));
                !shown || !self.title_read(m, t)
            })
            .cloned()
            .collect();
        if stale.is_empty() {
            return;
        }
        for key in &stale {
            self.bell_asks.remove(key);
        }
        self.withdraw_settled(machine);
    }

    /// `machine` listed its sessions again: the marks its
    /// agents' status set go, and their sounds are armed again, for each
    /// turn its daemon says this person has seen, on any of their devices.
    pub(super) fn seen_listed(&mut self, machine: &MachineId) {
        let seen = |w: &Workspace, terminal: &TerminalId| {
            w.listed(machine, terminal).and_then(|t| t.agent.as_ref()).map_or(0, |a| a.seen)
        };
        let marks: Vec<(PaneId, u64)> = self
            .panes
            .iter()
            .filter(|(_, p)| &p.machine == machine)
            .filter_map(|(id, p)| Some((*id, seen(self, p.terminal.as_ref()?))))
            .collect();
        for (pane, seen) in marks {
            if let Some(p) = self.panes.get_mut(&pane)
                && p.agent_mark.is_some_and(|turn| turn > 0 && turn <= seen)
            {
                p.agent_mark = None;
            }
        }
        let muted: Vec<TerminalKey> = self.sounds.agent_muted.keys().filter(|(m, _)| m == machine).cloned().collect();
        for key in muted {
            let seen = seen(self, &key.1);
            if self.sounds.agent_muted.get(&key).is_some_and(|turn| *turn > 0 && *turn <= seen) {
                self.sounds.agent_muted.remove(&key);
            }
        }
    }
}

mod agent_sound;

#[cfg(test)]
pub(super) mod tests;
