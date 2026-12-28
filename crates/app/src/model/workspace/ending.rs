//! Ending a terminal before its pane's close: each end is sent first and its
//! pane's close held, drawn at once but sent (or kept, solo) only once the
//! end is answered done, so a running terminal is never left with no pane
//! by a close the daemon refused. A held pane keeps its screen and
//! attachment while it waits, so a refusal brings it back as it was.

mod asked;
mod last_run;
mod state;

use super::super::layout::{PaneId, TabId};
use super::super::machines::{MachineId, Place};
use super::super::structure::Op;
use super::Workspace;
use super::effect::Effect;
use super::end_question::onlooker::Onlooker;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
pub(super) use asked::AskedClose;
pub use state::EndOutcome;
pub(super) use state::{EndFor, Ending, Endings, OnRefusal, Refused, Removing, ShellTarget};
use std::time::{Duration, Instant};
use yori_client::{SessionId, TerminalId};

/// The longest a quit waits for the closes under way: many times what an
/// end takes (about 0.2 s), and short enough that quitting never seems stuck
/// on a program that is slow to stop.
pub const QUIT_WAITS: Duration = Duration::from_secs(2);

/// What a close that ends its terminal names: who it asked about, and the
/// tab's close it is part of.
pub(super) struct EndAsked {
    /// The people the question named (none for a close with nobody else on it).
    pub named: Vec<Onlooker>,
    /// What a refusal does.
    pub on_refusal: OnRefusal,
    /// The tab's close it is part of.
    pub batch: Option<u64>,
}

impl Workspace {
    /// End `terminal` and close `pane` of `tab` (`sp` in `place`) once it
    /// has ended: the pane is hidden now, its close held. A pane of a tab's
    /// close whose terminal that close is ending already rides on that end.
    pub(super) fn end_then_close(
        &mut self,
        (pane, tab): (PaneId, TabId),
        (place, sp): (Place, yori_client::PaneId),
        terminal: TerminalId,
        asked: EndAsked,
    ) {
        if let Some(ending) = self.strip.endings.of_batch(asked.batch, &place.machine, &terminal) {
            return self.hold_on(ending, pane, (place, sp));
        }
        let id = self.strip.endings.number();
        let machine = place.machine.clone();
        let close = AskedClose {
            place: place.clone(),
            terminal: terminal.clone(),
            panes: vec![sp],
            window: self.layout.window_of(tab),
            on_refusal: asked.on_refusal,
        };
        self.strip.endings.newly_asked = true;
        // Hidden before the close is drawn, so the rebuild keeps the pane.
        self.strip.endings.list.push(Ending {
            id,
            machine: machine.clone(),
            terminal: terminal.clone(),
            what: EndFor::Close { pane, riders: Vec::new(), tab, op: 0, asked: close },
            on_refusal: asked.on_refusal,
            batch: asked.batch,
        });
        let op = self.push_held_op(place, Op::ClosePane(sp), id);
        self.last_held_close(id, op);
        self.effects.push(Effect::EndChecked { ending: id, machine, terminal, others: asked.named });
    }

    /// Hide `pane` (`sp` in `place`) and hold its close on end `ending`.
    fn hold_on(&mut self, ending: u64, pane: PaneId, (place, sp): (Place, yori_client::PaneId)) {
        // Hidden before the close is drawn, so the rebuild keeps the pane.
        if let Some(EndFor::Close { riders, asked, .. }) =
            self.strip.endings.list.iter_mut().find(|e| e.id == ending).map(|e| &mut e.what)
        {
            riders.push(pane);
            asked.panes.push(sp);
        }
        let op = self.push_held_op(place, Op::ClosePane(sp), ending);
        self.last_held_close(ending, op);
    }

    /// `op` is the last close held on end `ending`.
    fn last_held_close(&mut self, ending: u64, op: u64) {
        if let Some(EndFor::Close { op: last, .. }) =
            self.strip.endings.list.iter_mut().find(|e| e.id == ending).map(|e| &mut e.what)
        {
            *last = op;
        }
    }

    /// End `terminal` for End terminal, asked in `pane`: nothing closes.
    pub(super) fn end_from_command(
        &mut self,
        pane: PaneId,
        machine: MachineId,
        terminal: TerminalId,
        named: Vec<Onlooker>,
    ) {
        self.start_ending(machine, terminal, EndFor::Command { pane }, named);
    }

    /// End `terminal` without closing a pane (from End terminal or the shells
    /// panel), naming `named` as expected onlookers.
    pub(super) fn start_ending(
        &mut self,
        machine: MachineId,
        terminal: TerminalId,
        what: EndFor,
        named: Vec<Onlooker>,
    ) {
        let id = self.strip.endings.number();
        self.strip.endings.list.push(Ending {
            id,
            machine: machine.clone(),
            terminal: terminal.clone(),
            what,
            on_refusal: OnRefusal::Ask,
            batch: None,
        });
        self.effects.push(Effect::EndChecked { ending: id, machine, terminal, others: named });
    }

    /// The daemon answered end `ending`.
    pub fn on_end_checked(&mut self, ending: u64, outcome: EndOutcome) {
        let Some(i) = self.strip.endings.list.iter().position(|e| e.id == ending) else { return };
        let done = self.strip.endings.list.remove(i);
        match &done.what {
            EndFor::Close { pane, riders, op, asked, .. } => {
                self.close_answered(&done, (*pane, riders), (*op, asked), outcome);
            }
            EndFor::LastRuns { op, asked } => self.last_runs_close_answered(done.id, (*op, asked), outcome),
            EndFor::Command { pane } => self.command_answered(&done, *pane, outcome),
            EndFor::Shell { session, what } => self.shell_end_answered(&done, session, what, outcome),
        }
        if let Some(batch) = done.batch {
            self.settle_batch(batch);
        }
        self.layout_changed = true;
    }

    /// A close's end answered: its closes go on (and the terminal is
    /// removed after the last, `op`) once ended; refused, its panes (`pane`
    /// and the riders) come back.
    fn close_answered(
        &mut self,
        done: &Ending,
        (pane, riders): (PaneId, &[PaneId]),
        (op, asked): (u64, &AskedClose),
        outcome: EndOutcome,
    ) {
        let keep_running = done.on_refusal == OnRefusal::KeepRunning;
        match outcome {
            EndOutcome::Ended => self.close_after_end(done.id, op, asked),
            _ if keep_running => self.release_held(done.id),
            EndOutcome::Watched(people) => {
                self.drop_held(done.id);
                match done.batch {
                    Some(batch) => {
                        for pane in std::iter::once(pane).chain(riders.iter().copied()) {
                            let (machine, people) = (done.machine.clone(), people.clone());
                            self.strip.endings.refused.push(Refused { batch, machine, pane, people });
                        }
                    }
                    None => self.ask_refused(pane, &done.terminal, people),
                }
            }
            EndOutcome::Failed(why) | EndOutcome::NotAnswered(why) => {
                self.drop_held(done.id);
                self.say_in_bar(pane, why);
            }
        }
    }

    /// The terminal of `asked`, whose end was `ending`, has ended: its closes
    /// go on, `op` the last, and it is removed after that.
    fn close_after_end(&mut self, ending: u64, op: u64, asked: &AskedClose) {
        self.strip.endings.removing.push(Removing { op: Some(op), asked: asked.clone() });
        self.release_held(ending);
    }

    /// End terminal's end answered: nothing more once ended; asked again
    /// about who is on it; else why not, in the footer.
    fn command_answered(&mut self, done: &Ending, pane: PaneId, outcome: EndOutcome) {
        match outcome {
            EndOutcome::Ended => {}
            EndOutcome::Watched(people) => self.ask_end_again(pane, &done.machine, &done.terminal, people),
            EndOutcome::Failed(why) | EndOutcome::NotAnswered(why) => self.say(refusals::ending_terminal(why)),
        }
    }

    fn shell_end_answered(&mut self, done: &Ending, session: &Said, what: &str, outcome: EndOutcome) {
        match outcome {
            EndOutcome::Ended => {}
            EndOutcome::Watched(people) => {
                let target = ShellTarget {
                    machine: done.machine.clone(),
                    session: session.clone(),
                    terminal: done.terminal.clone(),
                    what: what.into(),
                };
                self.ask_end_shell_again(target, people);
            }
            EndOutcome::Failed(why) | EndOutcome::NotAnswered(why) => {
                self.say(refusals::ending(Theirs::name(what), why));
            }
        }
    }

    /// Once every end of a tab's close has answered, its refused ones are
    /// asked about together.
    fn settle_batch(&mut self, batch: u64) {
        if self.strip.endings.list.iter().any(|e| e.batch == Some(batch)) {
            return;
        }
        let (refused, rest): (Vec<Refused>, Vec<Refused>) =
            std::mem::take(&mut self.strip.endings.refused).into_iter().partition(|r| r.batch == batch);
        self.strip.endings.refused = rest;
        self.ask_refused_together(refused);
    }

    /// The closes held on end `ending` go on now: sent, or kept for a solo
    /// session.
    fn release_held(&mut self, ending: u64) {
        for p in self.strip.pending.iter_mut().filter(|p| p.held_by == Some(ending)) {
            p.held_by = None;
        }
        self.rebuild();
        self.send_ops();
    }

    /// The closes held on end `ending` are dropped: their panes are drawn
    /// again, as they were.
    fn drop_held(&mut self, ending: u64) {
        self.strip.pending.retain(|p| p.held_by != Some(ending));
        self.rebuild();
        self.send_ops();
    }

    /// Say `why` in `pane`'s bar, as a refused edit's reason is said.
    pub(super) fn say_in_bar(&mut self, pane: PaneId, why: impl Into<Said>) {
        self.say_on(pane, why.into());
    }

    /// Edit `op` kept or answered (`ok`): an ended terminal waiting for it
    /// is removed now; refused, it stays listed, exited, its pane back.
    /// Whether `op` was a close after its terminal's end.
    pub(super) fn close_settled(&mut self, op: u64, ok: bool) -> bool {
        let removing = &mut self.strip.endings.removing;
        let Some(i) = removing.iter().position(|r| r.op == Some(op)) else { return false };
        if !ok {
            removing.remove(i);
            return true;
        }
        removing[i].op = None;
        let (machine, terminal) = (removing[i].asked.machine().clone(), removing[i].asked.terminal.clone());
        self.effects.push(Effect::Remove { machine, terminal });
        true
    }

    /// Until when a quit asked for at `asked` waits, at `now`, for the closes
    /// under way: none once it may go. What isn't done by then the next
    /// launch finishes ([`last_run`]).
    pub fn quit_waits_until(&self, asked: Instant, now: Instant) -> Option<Instant> {
        let until = asked + QUIT_WAITS;
        (now < until && self.is_closing()).then_some(until)
    }

    /// Whether an end or a removal is still to be answered by a machine that
    /// is answering.
    fn is_closing(&self) -> bool {
        let endings = &self.strip.endings;
        let ending = endings.list.iter().map(|e| &e.machine);
        ending.chain(endings.removing.iter().map(|r| r.asked.machine())).any(|machine| !self.dulled(machine))
    }

    /// Whether `session` on `machine` still has a pane hidden while its
    /// terminal's end is answered: it isn't left meanwhile.
    pub(super) fn hides_in(&self, machine: &MachineId, session: &SessionId) -> bool {
        let mut asked = self.strip.endings.list.iter().filter_map(|e| e.what.asked());
        asked.any(|a| a.machine() == machine && &a.place.session == session)
    }
}

#[cfg(test)]
mod tests;
