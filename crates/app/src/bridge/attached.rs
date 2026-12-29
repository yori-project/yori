//! One pane's attachment task: its events to the model and the model's
//! calls to it, holding one event while the window's queue is full so
//! backpressure reaches the daemon. Its own module as the task each
//! attached pane has.

use super::answers::as_sent;
use super::notice::Notice;
use super::{Notify, PANE_NOTICES, PaneCall};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot, watch};
use yori_client::{Attachment, Client, Event, Size, TerminalId};

type Handoff = oneshot::Sender<(Arc<Client>, Attachment, Size)>;

/// Register successors in effect order, before spawning their tasks.
#[derive(Default)]
pub(super) struct Attachments(HashMap<(MachineId, TerminalId), oneshot::Sender<Handoff>>);

pub(super) struct Turn {
    terminal: TerminalId,
    size: Size,
    previous: Option<oneshot::Receiver<(Arc<Client>, Attachment, Size)>>,
    next: oneshot::Receiver<Handoff>,
    leaving: Option<watch::Receiver<bool>>,
}

impl Attachments {
    pub(super) fn reserve(
        &mut self,
        machine: MachineId,
        terminal: TerminalId,
        size: Size,
        leaving: Option<watch::Receiver<bool>>,
    ) -> Turn {
        self.0.retain(|_, task| !task.is_closed());
        let (task, next) = oneshot::channel();
        let previous = self.0.insert((machine, terminal.clone()), task).and_then(|task| {
            let (send, receive) = oneshot::channel();
            task.send(send).ok().map(|()| receive)
        });
        Turn { terminal, size, previous, next, leaving }
    }
}

impl Turn {
    /// A channel that has delivered events cannot be handed over: the new
    /// screen needs its own redraw. Keep `next` alive until the old channel
    /// drops, when the client marks it closing and serializes the next open.
    pub(super) async fn run(
        mut self,
        client: Arc<Client>,
        pane: PaneId,
        calls: mpsc::Receiver<PaneCall>,
        shared: Notify,
    ) {
        let (own, notices) = mpsc::channel(PANE_NOTICES);
        shared.send(Notice::Queue { pane, notices }).await;
        let notify = Notify { tx: own, waker: shared.waker.clone() };
        let attachment = match self.open(&client).await {
            Ok(a) => a,
            Err(e) => {
                shared.send(Notice::AttachFailed { pane, why: as_sent(e) }).await;
                return;
            }
        };
        if calls.is_closed()
            && let Ok(send) = self.next.try_recv()
        {
            let _ = send.send((client, attachment, self.size));
            return;
        }
        serve(pane, attachment, calls, notify).await;
    }

    async fn open(&mut self, client: &Arc<Client>) -> Result<Attachment, yori_client::Error> {
        if let Some(previous) = self.previous.take()
            && let Ok((owner, attachment, previous_size)) = previous.await
            && Arc::ptr_eq(&owner, client)
            && self.leaving.is_none()
        {
            if previous_size != self.size {
                attachment.resize(self.size)?;
            }
            return Ok(attachment);
        }
        if let Some(mut left) = self.leaving.take() {
            let _ = left.wait_for(|done| *done).await;
        }
        client.attach_with_history(&self.terminal, self.size).await
    }
}

/// Keep taking calls while a full window queue holds up the next event.
async fn serve(pane: PaneId, mut attachment: Attachment, mut calls: mpsc::Receiver<PaneCall>, notify: Notify) {
    let mut held: Option<Notice> = None;
    loop {
        tokio::select! {
            what = calls.recv() => {
                let Some(call) = what else { break };
                if let Err(e) = dispatch_call(&mut attachment, call).await {
                    if let Some(first) = held.take() {
                        notify.send(first).await;
                    }
                    held = Some(Notice::Pane { pane, event: Event::Error(e.to_string()) });
                }
            }
            event = attachment.next(), if held.is_none() => match event {
                Some(event) => held = Some(Notice::Pane { pane, event }),
                None => break,
            },
            permit = notify.tx.reserve(), if held.is_some() => match permit {
                Ok(permit) => {
                    if let Some(notice) = held.take() {
                        permit.send(notice);
                        notify.waker.wake();
                    }
                }
                Err(_) => break,
            },
        }
    }
    if let Some(notice) = held.take() {
        notify.send(notice).await;
    }
}

async fn dispatch_call(attachment: &mut Attachment, call: PaneCall) -> Result<(), yori_client::Error> {
    match call {
        PaneCall::Input(bytes) => attachment.input(bytes),
        PaneCall::Resize(size) => attachment.resize(size),
        PaneCall::Take => attachment.take(),
        PaneCall::HandBack => attachment.hand_back(),
        PaneCall::Give(to) => attachment.give(to),
        PaneCall::Ask => attachment.ask_to_drive(),
        PaneCall::CancelAsk => attachment.cancel_ask(),
        PaneCall::NotNow(by) => attachment.not_now(by),
        PaneCall::Look(looking) => attachment.look(looking),
        PaneCall::Seen(turn) => attachment.seen(turn),
        PaneCall::Fed(bytes) => {
            attachment.fed(bytes);
            Ok(())
        }
        PaneCall::MicStart(reply) => {
            match attachment.begin_mic_start() {
                Ok(fut) => {
                    tokio::spawn(async move {
                        let _ = reply.send(fut.await);
                    });
                }
                Err(err) => {
                    let _ = reply.send(Err(err));
                }
            }
            Ok(())
        }
        PaneCall::MicStop => attachment.mic_stop(),
    }
}
