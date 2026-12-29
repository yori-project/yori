//! The effects on terminals: one started, ended, kept, moved or removed,
//! a pane attached to one or detached, a session left, and a pane's calls
//! to its attachment.

use super::Carrier;
use crate::bridge::answers::{as_sent, unconnected};
use crate::bridge::notice::Notice;
use crate::bridge::{CALLS, PaneCall, call};
use crate::language::messages::refusals;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::{Effect, EndOutcome, Onlooker};
use bytes::Bytes;
use tokio::sync::{mpsc, watch};
use yori_client::{Client, Feature, ForkError, SessionId, Size, StartTerminal, Started, TerminalId};

impl Carrier {
    /// A terminal started, ended, kept, moved, removed or read.
    pub(super) fn terminal_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Start { machine, pane, what } => self.start(machine, pane, what),
            Effect::ForkConversation(fork) => {
                let client = self.clients.of(&fork.machine);
                let notify = self.notify.clone();
                self.tasks.push(tokio::spawn(async move {
                    let answer =
                        fork_conversation(client.as_deref(), fork.pane, &fork.terminal, fork.size, fork.keep).await;
                    notify.send(answer).await;
                }));
            }
            Effect::EndChecked { ending, machine, terminal, others } => {
                self.end_checked(ending, machine, terminal, others)
            }
            Effect::ReadShell { machine, terminal, history } => {
                self.tasks.push(tokio::spawn(crate::bridge::shells::read(
                    self.clients.of(&machine),
                    machine,
                    terminal,
                    history,
                    self.notify.clone(),
                )));
            }
            Effect::MovePrivate { machine, terminal, op } => self.move_private(machine, terminal, op),
            Effect::KeepTerminal { machine, terminal, keep } => self.keep_terminal(machine, terminal, keep),
            Effect::Remove { machine, terminal } => {
                // A lost terminal has already left the list; a refusal is expected there.
                if let Some(c) = self.clients.of(&machine) {
                    self.tasks.push(tokio::spawn(async move {
                        let _ = c.remove(&terminal).await;
                    }));
                }
            }
            _ => unreachable!("only the effects `carry_out_connected` routes to `terminal_effect` reach it"),
        }
    }

    /// A pane attached to a terminal or detached, or a session left.
    pub(super) fn attachment_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Attach { machine, pane, terminal, session, size } => {
                let Some(c) = self.clients.of(&machine) else {
                    let notify = self.notify.clone();
                    let why = refusals::machine_not_connected().into();
                    self.tasks.push(tokio::spawn(async move { notify.send(Notice::AttachFailed { pane, why }).await }));
                    return;
                };
                let (tx, rx) = mpsc::channel(CALLS);
                self.panes.insert(pane, tx);
                let after = session.and_then(|s| self.leaving.get(&(machine.clone(), s)).cloned());
                let turn = self.attachments.reserve(machine, terminal, size, after);
                self.tasks.push(tokio::spawn(turn.run(c, pane, rx, self.notify.clone())));
            }
            Effect::Detach { pane } => {
                self.mic.clear_pane(pane);
                self.panes.remove(&pane);
            }
            Effect::Leave { machine, session } => self.leave(machine, session),
            _ => unreachable!("only the effects `carry_out_connected` routes to `attachment_effect` reach it"),
        }
    }

    /// What a pane's screen tells its attachment.
    pub(super) async fn pane_screen_call(&mut self, effect: Effect) {
        match effect {
            Effect::Input { pane, bytes } => {
                call(&self.panes, pane, PaneCall::Input(Bytes::from(bytes.into_bytes()))).await
            }
            Effect::Resize { pane, size, .. } => call(&self.panes, pane, PaneCall::Resize(size)).await,
            Effect::LookingAt { pane, looking } => call(&self.panes, pane, PaneCall::Look(looking)).await,
            Effect::Seen { pane, turn } => call(&self.panes, pane, PaneCall::Seen(turn)).await,
            Effect::Fed { pane, bytes } => call(&self.panes, pane, PaneCall::Fed(bytes)).await,
            _ => unreachable!("only the effects `carry_out_connected` routes to `pane_screen_call` reach it"),
        }
    }

    /// Who drives a pane, asked of its attachment.
    pub(super) async fn pane_driving_call(&mut self, effect: Effect) {
        match effect {
            Effect::Take { pane } => call(&self.panes, pane, PaneCall::Take).await,
            Effect::HandBack { pane } => call(&self.panes, pane, PaneCall::HandBack).await,
            Effect::Give { pane, to } => call(&self.panes, pane, PaneCall::Give(to)).await,
            Effect::Ask { pane } => call(&self.panes, pane, PaneCall::Ask).await,
            Effect::CancelAsk { pane } => call(&self.panes, pane, PaneCall::CancelAsk).await,
            Effect::NotNow { pane, by } => call(&self.panes, pane, PaneCall::NotNow(by)).await,
            _ => unreachable!("only the effects `carry_out_connected` routes to `pane_driving_call` reach it"),
        }
    }

    fn leave(&mut self, machine: MachineId, session: SessionId) {
        let Some(c) = self.clients.of(&machine) else { return };
        let (done, left) = watch::channel(false);
        self.leaving.insert((machine, session.clone()), left);
        self.tasks.push(tokio::spawn(async move {
            let _ = c.leave(&session).await;
            let _ = done.send(true);
        }));
    }

    fn start(&mut self, machine: MachineId, pane: PaneId, what: StartTerminal) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.start(what).await.map_err(as_sent),
                None => unconnected(),
            };
            notify.send(Notice::Started { pane, result }).await;
        }));
    }

    /// End `terminal` for end `ending`, naming `others`, and say how it
    /// was answered.
    fn end_checked(&mut self, ending: u64, machine: MachineId, terminal: TerminalId, others: Vec<Onlooker>) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let outcome = match c {
                Some(c) => crate::bridge::ending::end_checked(&c, &terminal, &others).await,
                None => EndOutcome::NotAnswered(refusals::machine_not_connected().into()),
            };
            notify.send(Notice::EndChecked { ending, outcome }).await;
        }));
    }

    fn move_private(&mut self, machine: MachineId, terminal: TerminalId, op: u64) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.move_to_private(&terminal).await.map_err(as_sent),
                None => unconnected(),
            };
            notify.send(Notice::MovedPrivate { op, result }).await;
        }));
    }

    fn keep_terminal(&mut self, machine: MachineId, terminal: TerminalId, keep: bool) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.keep(&terminal, keep).await.map_err(as_sent),
                None => unconnected(),
            };
            notify.send(Notice::Kept(keep, result)).await;
        }));
    }
}

/// Give an older peer's update advice before asking. The client still
/// checks the capability on the link that actually carries the request.
async fn fork_conversation(
    client: Option<&Client>,
    pane: PaneId,
    terminal: &TerminalId,
    size: Size,
    keep: bool,
) -> Notice {
    let Some(client) = client else {
        return Notice::ForkRefused { pane, why: crate::language::Said::AsSent("that machine isn't connected".into()) };
    };
    if !client.can(Feature::ForkConversation) {
        return Notice::ForkRefused {
            pane,
            why: crate::language::Said::AsSent("update Yori on that machine to fork conversations".into()),
        };
    }
    fork_answer(pane, client.fork_conversation(terminal, size, keep).await)
}

fn fork_answer(pane: PaneId, result: Result<Started, ForkError>) -> Notice {
    match result {
        Ok(started) => Notice::Started { pane, result: Ok(started) },
        Err(ForkError::Refused(why)) => Notice::ForkRefused { pane, why: crate::language::Said::AsSent(why) },
        Err(ForkError::Unknown(_)) => Notice::ForkUnknown { pane },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_client::Error;

    #[test]
    fn lost_fork_answers_and_failures_after_creation_are_uncertain() {
        for error in [
            Error::Disconnected,
            Error::Closed,
            Error::NoAnswer("connection lost".into()),
            Error::NotAnswered("the new terminal disappeared from the listing".into()),
        ] {
            assert!(matches!(
                fork_answer(PaneId(7), Err(ForkError::Unknown(error))),
                Notice::ForkUnknown { pane: PaneId(7) }
            ));
        }
    }

    #[test]
    fn definite_fork_refusals_keep_the_daemons_reason() {
        for why in ["no saved conversation", "this agent cannot fork conversations", "only private sessions"] {
            let answer = fork_answer(PaneId(7), Err(ForkError::Refused(why.into())));
            assert!(
                matches!(answer, Notice::ForkRefused { pane: PaneId(7), why: reason } if reason.in_english() == why)
            );
        }
    }

    #[test]
    fn confirmed_fork_ids_do_not_wait_for_a_listing() {
        let started = Started { session: SessionId::new("#7"), terminal: TerminalId::new("#42") };
        let answer = fork_answer(PaneId(7), Ok(started));
        assert!(matches!(answer, Notice::Started { pane: PaneId(7), result: Ok(started) }
            if started.session.as_str() == "#7" && started.terminal.as_str() == "#42"));
    }

    #[tokio::test]
    async fn no_machine_client_means_no_fork_was_sent() {
        let answer = fork_conversation(None, PaneId(7), &TerminalId::new("source"), Size::new(80, 24), true).await;
        assert!(matches!(answer, Notice::ForkRefused { pane: PaneId(7), .. }));
    }
}
