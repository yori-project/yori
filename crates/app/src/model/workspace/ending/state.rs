//! In-flight terminal ends and what waits on them: ends awaiting the daemon's
//! answer, refused ends of a tab close waiting on sibling ends, and ended
//! terminals waiting for their pane's close before removal.

use super::super::super::layout::{PaneId, TabId};
use super::super::super::machines::{MachineId, Place};
use super::asked::AskedClose;
use crate::language::Said;
use std::collections::BTreeSet;
use yori_client::TerminalId;

/// How the daemon answered an end.
#[derive(Debug, Clone, PartialEq)]
pub enum EndOutcome {
    /// It ended.
    Ended,
    /// Nothing ended: these are on it, and weren't named.
    Watched(Vec<super::super::end_question::onlooker::Onlooker>),
    /// It couldn't be ended: why.
    Failed(Said),
    /// The machine gave no answer, so whether it ended isn't known: why.
    NotAnswered(Said),
}

/// What a refused end does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum OnRefusal {
    /// Bring the pane back and ask about who is on it.
    Ask,
    /// Close the pane anyway and leave the terminal running: a window's
    /// close never ends a watched terminal and never asks.
    KeepRunning,
    /// Bring the pane back and ask nothing: a pane's or tab's close the last
    /// run was asked for, whose person isn't closing anything now.
    BringBack,
}

/// Identifies a helper shell being ended from the shells panel, along with the
/// display names shown in confirmation prompts and error messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct ShellTarget {
    /// The helper's machine.
    pub machine: MachineId,
    /// The helper's session, as it is called.
    pub session: Said,
    /// The helper terminal id.
    pub terminal: TerminalId,
    /// The helper's display name.
    pub what: String,
}

/// A close asked for whose panes' closes are edits held on its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct HeldClose {
    /// The last held `ClosePane`: the terminal is removed once it is done.
    pub op: u64,
    /// What the person asked for, for the next launch if this app goes
    /// before it is done.
    pub asked: AskedClose,
}

/// The close of `pane`, and of `riders` with it, of this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct PaneClose {
    /// The pane, hidden until the end is answered.
    pub pane: PaneId,
    /// The other panes of its tab's close showing its terminal, each
    /// hidden and its close held on this end too, so a refusal brings
    /// them all back as they were.
    pub riders: Vec<PaneId>,
    /// The tab it was in, kept meanwhile (see [`Endings::hidden_tabs`]).
    pub tab: TabId,
    /// Its held closes, the riders' among them.
    pub held: HeldClose,
}

impl PaneClose {
    /// Every pane it closes.
    pub fn panes(&self) -> impl Iterator<Item = PaneId> {
        std::iter::once(self.pane).chain(self.riders.iter().copied())
    }
}

/// What an end is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) enum EndFor {
    /// Closing a pane.
    Close(PaneClose),
    /// Finishing a close the last run didn't. Nothing of it was ever drawn
    /// in this run.
    LastRuns(HeldClose),
    /// End terminal, asked in `pane`: nothing closes.
    Command {
        /// The pane it was asked in.
        pane: PaneId,
    },
    /// End a helper shell from the shells panel: nothing closes.
    Shell {
        /// The helper's session, as it is called, for a refusal prompt.
        session: Said,
        /// The helper's display name, for a refusal prompt or error.
        what: String,
    },
}

impl EndFor {
    /// The close it is for, if it is for one.
    pub fn asked(&self) -> Option<&AskedClose> {
        match self {
            EndFor::Close(PaneClose { held, .. }) | EndFor::LastRuns(held) => Some(&held.asked),
            EndFor::Command { .. } | EndFor::Shell { .. } => None,
        }
    }
}

/// One end sent and not answered yet.
#[derive(Debug, Clone)]
pub(in super::super) struct Ending {
    /// Which end, for its answer.
    pub id: u64,
    /// The terminal's machine.
    pub machine: MachineId,
    /// The terminal.
    pub terminal: TerminalId,
    /// What it is for.
    pub what: EndFor,
    /// What a refusal does.
    pub on_refusal: OnRefusal,
    /// The ends of one tab's close, whose refusals are asked about together.
    pub batch: Option<u64>,
}

/// An end refused while others of its tab's close are still waiting.
#[derive(Debug, Clone)]
pub(in super::super) struct Refused {
    /// The tab's close.
    pub batch: u64,
    /// The terminal's machine.
    pub machine: MachineId,
    /// The pane that came back.
    pub pane: PaneId,
    /// Who is on its terminal, as the daemon said.
    pub people: Vec<super::super::end_question::onlooker::Onlooker>,
}

/// A terminal whose end is done (answered once the client's list shows
/// it ended), removed once its pane's close is. Kept until its machine
/// lists it no more: this app's copy of that list can come after the
/// end's answer, and meanwhile the terminal counts as ended here, so an
/// emptied structure isn't given this device's layout back with it.
#[derive(Debug, Clone)]
pub(in super::super) struct Removing {
    /// The close it waits for; none once that is done and its removal sent.
    pub op: Option<u64>,
    /// The close that ended it.
    pub asked: AskedClose,
}

/// Every end in flight, and what waits on them.
#[derive(Debug, Default)]
pub(in super::super) struct Endings {
    /// The ends sent and not answered.
    pub list: Vec<Ending>,
    /// The last end's and batch's number.
    pub next: u64,
    /// Refused ends of a tab's close still waiting for the rest.
    pub refused: Vec<Refused>,
    /// Ended terminals waiting for their pane's close, or for their removal.
    pub removing: Vec<Removing>,
    /// The closes the last run didn't finish, until their machines list
    /// their terminals.
    pub waiting: Vec<AskedClose>,
    /// A close was asked for since [`Workspace::take_close_asked`] last
    /// said so.
    ///
    /// [`Workspace::take_close_asked`]: super::super::Workspace::take_close_asked
    pub newly_asked: bool,
    /// Whether the launch has yet to see that there is a tab: not while one
    /// may still come back.
    pub first_tab_due: bool,
}

impl Endings {
    /// A fresh number for an end or a batch.
    pub fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Machine `machine` was forgotten: its ends are never answered now.
    pub fn forget_machine(&mut self, machine: &MachineId) {
        self.list.retain(|e| &e.machine != machine);
        self.refused.retain(|r| &r.machine != machine);
        self.removing.retain(|r| r.asked.machine() != machine);
        self.waiting.retain(|c| c.machine() != machine);
    }

    /// Whether an end sent for one of the last run's closes may still bring
    /// its panes back.
    pub fn may_bring_back(&self) -> bool {
        self.list.iter().any(|e| e.on_refusal == OnRefusal::BringBack)
    }

    /// The last run's closes in `place` whose panes may still come back.
    pub fn returning(&self, place: &Place) -> impl Iterator<Item = &AskedClose> {
        let sent = self.list.iter().filter_map(|e| match &e.what {
            EndFor::LastRuns(held) => Some(&held.asked),
            EndFor::Close(_) | EndFor::Command { .. } | EndFor::Shell { .. } => None,
        });
        let last_runs = self.waiting.iter().chain(sent);
        last_runs.filter(move |c| &c.place == place && c.on_refusal != OnRefusal::KeepRunning)
    }

    /// The tabs a refusal brings back, of [`Endings::hidden_tabs`].
    pub fn returning_tabs(&self) -> BTreeSet<TabId> {
        let asks = self.list.iter().filter(|e| e.on_refusal == OnRefusal::Ask);
        asks.filter_map(|e| match &e.what {
            EndFor::Close(close) => Some(close.tab),
            EndFor::LastRuns(_) | EndFor::Command { .. } | EndFor::Shell { .. } => None,
        })
        .collect()
    }

    /// Every close asked for and not done yet, the last run's included.
    pub fn unfinished(&self) -> impl Iterator<Item = &AskedClose> {
        let ending = self.list.iter().filter_map(|e| e.what.asked());
        self.waiting.iter().chain(ending).chain(self.removing.iter().map(|r| &r.asked))
    }

    /// `machine` listed `listed`: a removed terminal it lists no more is
    /// done with. Whether any was.
    pub fn listed(&mut self, machine: &MachineId, listed: &[&TerminalId]) -> bool {
        let before = self.removing.len();
        self.removing.retain(|r| r.asked.machine() != machine || r.op.is_some() || listed.contains(&&r.asked.terminal));
        self.removing.len() != before
    }

    /// Whether this app ended `terminal` on `machine` to remove it.
    pub fn ended_here(&self, machine: &MachineId, terminal: &TerminalId) -> bool {
        self.removing.iter().any(|r| r.asked.machine() == machine && &r.asked.terminal == terminal)
    }

    /// Whether `pane` is hidden while its terminal's end is answered.
    pub fn hides(&self, pane: PaneId) -> bool {
        self.list.iter().any(|e| match &e.what {
            EndFor::Close(close) => close.panes().any(|p| p == pane),
            EndFor::LastRuns(_) | EndFor::Command { .. } | EndFor::Shell { .. } => false,
        })
    }

    /// The end of `terminal` on `machine` sent for tab close `batch`, if
    /// one is: another pane of that close showing it rides on it.
    pub(super) fn of_batch(&self, batch: Option<u64>, machine: &MachineId, terminal: &TerminalId) -> Option<u64> {
        let batch = batch?;
        let ending = self.list.iter().find(|e| {
            e.batch == Some(batch)
                && &e.machine == machine
                && &e.terminal == terminal
                && matches!(e.what, EndFor::Close(_))
        });
        ending.map(|e| e.id)
    }

    /// The tabs of the panes hidden while their terminals' ends are
    /// answered. Each keeps its id and window even while none of its panes
    /// is drawn: a refusal brings it back where it was, and its window
    /// stays open for it.
    pub fn hidden_tabs(&self) -> Vec<TabId> {
        self.list
            .iter()
            .filter_map(|e| match &e.what {
                EndFor::Close(close) => Some(close.tab),
                EndFor::LastRuns(_) | EndFor::Command { .. } | EndFor::Shell { .. } => None,
            })
            .collect()
    }
}
