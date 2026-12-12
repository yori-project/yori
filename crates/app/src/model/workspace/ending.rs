//! Ending a terminal before its pane's close: each end is sent first and its
//! pane's close held, drawn at once but sent (or kept, solo) only once the
//! end is answered done, so a running terminal is never left with no pane
//! by a close the daemon refused. A held pane keeps its screen and
//! attachment while it waits, so a refusal brings it back as it was.

use super::super::layout::{PaneId, TabId};
use super::super::machines::{MachineId, Place};
use super::super::structure::Op;
use super::Workspace;
use super::effect::Effect;
use super::end_question::onlooker::Onlooker;
use yori_client::{SessionId, TerminalId};

/// How the daemon answered an end.
#[derive(Debug, Clone, PartialEq)]
pub enum EndOutcome {
    /// It ended.
    Ended,
    /// Nothing ended: these are on it, and weren't named.
    Watched(Vec<Onlooker>),
    /// Nothing ended, or it isn't known that it did: why.
    Failed(String),
}

/// What a refused end does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnRefusal {
    /// Bring the pane back and ask about who is on it.
    Ask,
    /// Close the pane anyway and leave the terminal running: a window's
    /// close never ends a watched terminal and never asks.
    KeepRunning,
}

/// What an end is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum EndFor {
    /// Closing `pane`, and `riders` with it, whose closes are held edits,
    /// `op` the last of them.
    Close {
        /// The pane, hidden until the end is answered.
        pane: PaneId,
        /// The other panes of its tab's close showing its terminal, each
        /// hidden and its close held on this end too, so a refusal brings
        /// them all back as they were.
        riders: Vec<PaneId>,
        /// The tab it was in, kept meanwhile (see [`Endings::hidden_tabs`]).
        tab: TabId,
        /// The last held `ClosePane`: the terminal is removed once it is
        /// done.
        op: u64,
    },
    /// End terminal, asked in `pane`: nothing closes.
    Command {
        /// The pane it was asked in.
        pane: PaneId,
    },
}

/// One end sent and not answered yet.
#[derive(Debug, Clone)]
pub(super) struct Ending {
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
pub(super) struct Refused {
    /// The tab's close.
    pub batch: u64,
    /// The terminal's machine.
    pub machine: MachineId,
    /// The pane that came back.
    pub pane: PaneId,
    /// Who is on its terminal, as the daemon said.
    pub people: Vec<Onlooker>,
}

/// A terminal whose end is done (answered once the client's list shows
/// it ended), removed once its pane's close is. Kept until its machine
/// lists it no more: this app's copy of that list can come after the
/// end's answer, and meanwhile the terminal counts as ended here, so an
/// emptied structure isn't given this device's layout back with it.
#[derive(Debug, Clone)]
pub(super) struct Removing {
    /// The close it waits for; none once that is done and its removal sent.
    pub op: Option<u64>,
    /// The terminal's machine.
    pub machine: MachineId,
    /// The terminal.
    pub terminal: TerminalId,
}

/// Every end in flight, and what waits on them.
#[derive(Debug, Default)]
pub(super) struct Endings {
    /// The ends sent and not answered.
    pub list: Vec<Ending>,
    /// The last end's and batch's number.
    pub next: u64,
    /// Refused ends of a tab's close still waiting for the rest.
    pub refused: Vec<Refused>,
    /// Ended terminals waiting for their pane's close, or for their removal.
    pub removing: Vec<Removing>,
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
        self.removing.retain(|r| &r.machine != machine);
    }

    /// `machine` listed `listed`: a removed terminal it lists no more is
    /// done with.
    pub fn listed(&mut self, machine: &MachineId, listed: &[&TerminalId]) {
        self.removing.retain(|r| &r.machine != machine || r.op.is_some() || listed.contains(&&r.terminal));
    }

    /// Whether this app ended `terminal` on `machine` to remove it.
    pub fn ended_here(&self, machine: &MachineId, terminal: &TerminalId) -> bool {
        self.removing.iter().any(|r| &r.machine == machine && &r.terminal == terminal)
    }

    /// Whether `pane` is hidden while its terminal's end is answered.
    pub fn hides(&self, pane: PaneId) -> bool {
        self.list.iter().any(|e| match &e.what {
            EndFor::Close { pane: p, riders, .. } => *p == pane || riders.contains(&pane),
            EndFor::Command { .. } => false,
        })
    }

    /// The end of `terminal` on `machine` sent for tab close `batch`, if
    /// one is: another pane of that close showing it rides on it.
    fn of_batch(&self, batch: Option<u64>, machine: &MachineId, terminal: &TerminalId) -> Option<u64> {
        let batch = batch?;
        let ending = self.list.iter().find(|e| {
            e.batch == Some(batch)
                && &e.machine == machine
                && &e.terminal == terminal
                && matches!(e.what, EndFor::Close { .. })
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
            .filter_map(|e| match e.what {
                EndFor::Close { tab, .. } => Some(tab),
                EndFor::Command { .. } => None,
            })
            .collect()
    }
}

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
        // Hidden before the close is drawn, so the rebuild keeps the pane.
        self.strip.endings.list.push(Ending {
            id,
            machine: machine.clone(),
            terminal: terminal.clone(),
            what: EndFor::Close { pane, riders: Vec::new(), tab, op: 0 },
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
        if let Some(EndFor::Close { riders, .. }) =
            self.strip.endings.list.iter_mut().find(|e| e.id == ending).map(|e| &mut e.what)
        {
            riders.push(pane);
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
        let id = self.strip.endings.number();
        self.strip.endings.list.push(Ending {
            id,
            machine: machine.clone(),
            terminal: terminal.clone(),
            what: EndFor::Command { pane },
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
            EndFor::Close { pane, riders, op, .. } => self.close_answered(&done, (*pane, riders), *op, outcome),
            EndFor::Command { pane } => self.command_answered(&done, *pane, outcome),
        }
        if let Some(batch) = done.batch {
            self.settle_batch(batch);
        }
        self.layout_changed = true;
    }

    /// A close's end answered: its closes go on (and the terminal is
    /// removed after the last, `op`) once ended; refused, its panes (`pane`
    /// and the riders) come back.
    fn close_answered(&mut self, done: &Ending, (pane, riders): (PaneId, &[PaneId]), op: u64, outcome: EndOutcome) {
        let keep_running = done.on_refusal == OnRefusal::KeepRunning;
        match outcome {
            EndOutcome::Ended => {
                self.strip.endings.removing.push(Removing {
                    op: Some(op),
                    machine: done.machine.clone(),
                    terminal: done.terminal.clone(),
                });
                self.release_held(done.id);
            }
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
            EndOutcome::Failed(why) => {
                self.drop_held(done.id);
                self.say_in_bar(pane, why);
            }
        }
    }

    /// End terminal's end answered: nothing more once ended; asked again
    /// about who is on it; else why not, in the footer.
    fn command_answered(&mut self, done: &Ending, pane: PaneId, outcome: EndOutcome) {
        match outcome {
            EndOutcome::Ended => {}
            EndOutcome::Watched(people) => self.ask_end_again(pane, &done.machine, &done.terminal, people),
            EndOutcome::Failed(why) => self.say(format!("couldn't end the terminal: {why}")),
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
    pub(super) fn say_in_bar(&mut self, pane: PaneId, why: String) {
        match self.panes.get_mut(&pane) {
            Some(p) => p.refused = Some((why, std::time::Instant::now())),
            None => self.say(why),
        }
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
        let (machine, terminal) = (removing[i].machine.clone(), removing[i].terminal.clone());
        self.effects.push(Effect::Remove { machine, terminal });
        true
    }

    /// Whether `session` on `machine` still has a pane hidden while its
    /// terminal's end is answered: it isn't left meanwhile.
    pub(super) fn hides_in(&self, machine: &MachineId, session: &SessionId) -> bool {
        self.strip.endings.list.iter().any(|e| match e.what {
            EndFor::Close { pane, .. } => {
                self.place_of_pane(pane).is_some_and(|p| &p.machine == machine && &p.session == session)
            }
            EndFor::Command { .. } => false,
        })
    }
}

#[cfg(test)]
mod tests;
