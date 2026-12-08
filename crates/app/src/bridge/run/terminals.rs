//! The effects on terminals: one started, ended, kept, moved or removed,
//! a pane attached to one or detached, a session left, and a pane's calls
//! to its attachment.

use super::Carrier;
use crate::bridge::attached::attached;
use crate::bridge::notice::Notice;
use crate::bridge::{CALLS, PaneCall, call};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::Effect;
use bytes::Bytes;
use tokio::sync::{mpsc, watch};
use yori_client::{SessionId, StartTerminal, TerminalId};

impl Carrier {
    /// A terminal started, ended, kept, moved, removed or read.
    pub(super) fn terminal_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Start { machine, pane, what } => self.start(machine, pane, what),
            Effect::End { machine, terminal } => self.end_terminal(machine, terminal),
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
            Effect::EndAndRemove { machine, terminal } => self.end_and_remove(machine, terminal),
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
                    let why = "that machine isn't connected".to_string();
                    self.tasks.push(tokio::spawn(async move { notify.send(Notice::AttachFailed { pane, why }).await }));
                    return;
                };
                let (tx, rx) = mpsc::channel(CALLS);
                self.panes.insert(pane, tx);
                let after = session.and_then(|s| self.leaving.get(&s).cloned());
                self.tasks.push(tokio::spawn(attached(c, pane, terminal, size, rx, self.notify.clone(), after)));
            }
            Effect::Detach { pane } => {
                self.panes.remove(&pane);
            }
            Effect::Leave { machine, session } => self.leave(machine, session),
            _ => unreachable!("only the effects `carry_out_connected` routes to `attachment_effect` reach it"),
        }
    }

    /// What a pane's screen tells its attachment.
    pub(super) async fn pane_screen_call(&mut self, effect: Effect) {
        match effect {
            Effect::Input { pane, bytes } => call(&self.panes, pane, PaneCall::Input(Bytes::from(bytes))).await,
            Effect::Resize { pane, size } => call(&self.panes, pane, PaneCall::Resize(size)).await,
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
        self.leaving.insert(session.clone(), left);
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
                Some(c) => c.start(what).await.map_err(|e| e.to_string()),
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::Started { pane, result }).await;
        }));
    }

    fn end_terminal(&mut self, machine: MachineId, terminal: TerminalId) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.end(&terminal).await.map_err(|e| e.to_string()),
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::Ended(result)).await;
        }));
    }

    fn move_private(&mut self, machine: MachineId, terminal: TerminalId, op: u64) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.move_to_private(&terminal).await.map_err(|e| e.to_string()),
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::MovedPrivate { op, result }).await;
        }));
    }

    fn keep_terminal(&mut self, machine: MachineId, terminal: TerminalId, keep: bool) {
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.keep(&terminal, keep).await.map_err(|e| e.to_string()),
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::Kept(keep, result)).await;
        }));
    }

    fn end_and_remove(&mut self, machine: MachineId, terminal: TerminalId) {
        // One after the other: a terminal still running can't be removed.
        let notify = self.notify.clone();
        let c = self.clients.of(&machine);
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => match c.end(&terminal).await {
                    Ok(()) => c.remove(&terminal).await.map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                },
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::Ended(result)).await;
        }));
    }
}
