//! The closes the last run was asked for and didn't finish. Their panes stay
//! hidden until their machine lists its terminals; then each is finished as
//! it would have been, but nothing is asked: the person isn't closing
//! anything now, so a pane that would have asked is simply back.

use super::super::super::machines::MachineId;
use super::super::super::persist::{Saved, SavedClose};
use super::super::super::structure::{Op, STab};
use super::super::Workspace;
use super::super::effect::Effect;
use super::{AskedClose, EndFor, EndOutcome, Ending, OnRefusal, Removing};
use yori_client::{PaneId as SPaneId, TerminalState};

/// What finishing a close comes to, as its machine lists its terminal now.
#[derive(Debug, PartialEq, Eq)]
enum Finish {
    /// It is done, or it is no longer what was asked: it is forgotten.
    Forget,
    /// Nobody can end it now: it waits for a later listing.
    Wait,
    /// Close its panes and leave the terminal running.
    ClosePanes,
    /// It has ended: close its panes and remove it.
    Remove,
    /// End it if nobody is on it, then the same.
    End,
}

impl Workspace {
    /// Take in the closes `saved` has.
    pub(in super::super) fn restore_closes(&mut self, saved: &Saved) {
        self.strip.endings.waiting = saved.closing.iter().filter_map(AskedClose::read).collect();
    }

    /// The closes not done yet, for the next launch: none of a machine that
    /// is no longer one of this device's.
    pub(in super::super) fn saved_closes(&self) -> Vec<SavedClose> {
        let unfinished = self.strip.endings.unfinished();
        unfinished
            .filter(|c| self.machines.get(c.machine()).is_some() || !self.machines.listed)
            .map(AskedClose::saved)
            .collect()
    }

    /// Whether a close was asked for since this was last called: it is
    /// saved at once, so that a crash can't bring it back.
    pub fn take_close_asked(&mut self) -> bool {
        std::mem::take(&mut self.strip.endings.newly_asked)
    }

    /// `machine` listed its sessions: finish the last run's closes there.
    pub(in super::super) fn finish_last_runs_closes(&mut self, machine: &MachineId) {
        let here: Vec<AskedClose> =
            self.strip.endings.waiting.iter().filter(|c| c.machine() == machine).cloned().collect();
        for close in here {
            self.finish(&close);
        }
    }

    /// Finish `waiting`, one of the last run's closes. It hides its panes
    /// until their closes do, so that none is drawn in between.
    fn finish(&mut self, waiting: &AskedClose) {
        let (still, elsewhere) = self.panes_showing(waiting);
        let what = self.finish_of(waiting, !still.is_empty(), elsewhere);
        let close = AskedClose { panes: still, ..waiting.clone() };
        match what {
            Finish::Wait => return,
            Finish::Forget => self.back_in_its_window(waiting),
            Finish::ClosePanes => {
                self.close_panes_of(&close, None);
            }
            Finish::Remove => match self.close_panes_of(&close, None) {
                Some(op) => self.remove_after(op, close),
                None => self.remove_now(close),
            },
            Finish::End => self.end_last_runs(close),
        }
        self.strip.endings.waiting.retain(|c| c != waiting);
        self.rebuild();
        self.layout_changed = true;
    }

    /// What finishing `close` comes to: whether any of its panes still shows
    /// its terminal (`still`), and whether another does (`elsewhere`).
    fn finish_of(&self, close: &AskedClose, still: bool, elsewhere: bool) -> Finish {
        let Some((session, state)) = self.listed_terminal(close.machine(), &close.terminal) else {
            return Finish::Forget;
        };
        if session != close.place.session {
            return Finish::Forget;
        }
        match state {
            TerminalState::Unreachable => Finish::Wait,
            _ if elsewhere && still => Finish::ClosePanes,
            _ if elsewhere => Finish::Forget,
            TerminalState::Exited { .. } | TerminalState::Lost | TerminalState::LostKept => Finish::Remove,
            TerminalState::Running if !still => Finish::Forget,
            TerminalState::Running if self.checks_ends(close.machine()) => Finish::End,
            // A plain end could end it under someone.
            TerminalState::Running => unended(close),
        }
    }

    /// The panes of `close` that still show its terminal, and whether any
    /// other pane of its session does.
    fn panes_showing(&self, close: &AskedClose) -> (Vec<SPaneId>, bool) {
        let tabs = self.tabs_with_edits(&close.place);
        let showing = tabs.iter().flat_map(|t| t.root.panes()).filter(|(_, t)| *t == Some(&close.terminal));
        let (still, others): (Vec<SPaneId>, Vec<SPaneId>) =
            showing.map(|(pane, _)| pane).partition(|p| close.panes.contains(p));
        (still, !others.is_empty())
    }

    /// Close each pane of `close`, held on end `ending` if there is one: the
    /// last close, if it had a pane.
    fn close_panes_of(&mut self, close: &AskedClose, ending: Option<u64>) -> Option<u64> {
        let mut last = None;
        for pane in &close.panes {
            let (place, op) = (close.place.clone(), Op::ClosePane(*pane));
            last = Some(match ending {
                Some(ending) => self.push_held_op(place, op, ending),
                None => self.push_op(place, op),
            });
        }
        last
    }

    /// Remove the ended terminal of `close` once its last close, `op`, is
    /// done: at once if it is already.
    fn remove_after(&mut self, op: u64, close: AskedClose) {
        if self.strip.pending.iter().any(|p| p.id == op) {
            self.strip.endings.removing.push(Removing { op: Some(op), asked: close });
        } else {
            self.remove_now(close);
        }
    }

    fn remove_now(&mut self, close: AskedClose) {
        self.effects.push(Effect::Remove { machine: close.machine().clone(), terminal: close.terminal.clone() });
        self.strip.endings.removing.push(Removing { op: None, asked: close });
    }

    /// End the terminal of `close`, checked, naming nobody.
    fn end_last_runs(&mut self, close: AskedClose) {
        let id = self.strip.endings.number();
        let Some(op) = self.close_panes_of(&close, Some(id)) else { return };
        let (machine, terminal, on_refusal) = (close.machine().clone(), close.terminal.clone(), close.on_refusal);
        self.strip.endings.list.push(Ending {
            id,
            machine: machine.clone(),
            terminal: terminal.clone(),
            what: EndFor::LastRuns { op, asked: close },
            on_refusal,
            batch: None,
        });
        self.effects.push(Effect::EndChecked { ending: id, machine, terminal, others: Vec::new() });
    }

    /// The end of a close the last run didn't finish was answered.
    pub(super) fn last_runs_close_answered(
        &mut self,
        ending: u64,
        (op, close): (u64, &AskedClose),
        outcome: EndOutcome,
    ) {
        match outcome {
            EndOutcome::Ended => self.close_after_end(ending, op, close),
            EndOutcome::NotAnswered(_) => {
                self.strip.endings.waiting.push(close.clone());
                self.drop_held(ending);
            }
            _ if close.on_refusal == OnRefusal::KeepRunning => self.release_held(ending),
            EndOutcome::Watched(_) => self.bring_back(ending, close),
            EndOutcome::Failed(why) => {
                self.bring_back(ending, close);
                let first = close.panes.first().map(|p| (close.place.clone(), *p));
                if let Some(pane) = first.and_then(|key| self.strip.pane_ids.get(&key).copied()) {
                    self.say_in_bar(pane, why);
                }
            }
        }
        self.open_first_tab_if_due();
    }

    /// The panes of `close`, held on end `ending`, are back.
    fn bring_back(&mut self, ending: u64, close: &AskedClose) {
        self.back_in_its_window(close);
        self.drop_held(ending);
    }

    /// A tab of `close` that isn't drawn goes to the window it was in once
    /// it is, if that is open.
    fn back_in_its_window(&mut self, close: &AskedClose) {
        let Some(window) = close.window.filter(|w| self.layout.windows().contains(w)) else { return };
        let holds = |t: &STab| t.root.panes().iter().any(|(p, _)| close.panes.contains(p));
        for tab in self.kept_tabs(&close.place).iter().filter(|t| holds(t)) {
            let key = (close.place.clone(), tab.id);
            if !self.strip.tab_ids.contains_key(&key) {
                self.strip.windows.insert(key, window);
            }
        }
    }
}

/// What a close whose running terminal can't be ended comes to.
fn unended(close: &AskedClose) -> Finish {
    match close.on_refusal {
        OnRefusal::KeepRunning => Finish::ClosePanes,
        OnRefusal::Ask | OnRefusal::BringBack => Finish::Forget,
    }
}

#[cfg(test)]
mod tests;
