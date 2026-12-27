//! One pane's attachment task: its events to the model and the model's
//! calls to it, holding one event while the window's queue is full so
//! backpressure reaches the daemon. Its own module as the task each
//! attached pane has.

use super::answers::as_sent;
use super::notice::Notice;
use super::{Notify, PANE_NOTICES, PaneCall};
use crate::model::layout::PaneId;
use std::sync::Arc;
use tokio::sync::{mpsc, watch};
use yori_client::{Attachment, Client, Event, Size};

/// One pane's attachment: its events to the model, the model's calls to
/// it. While the window's queue is full it holds one event and reads no
/// more (so backpressure reaches the client crate and the daemon), but it
/// keeps taking the model's calls.
pub(super) async fn attached(
    client: Arc<Client>,
    pane: PaneId,
    terminal: yori_client::TerminalId,
    size: Size,
    mut calls: mpsc::Receiver<PaneCall>,
    notify: Notify,
    after: Option<watch::Receiver<bool>>,
) {
    if let Some(mut left) = after {
        let _ = left.wait_for(|done| *done).await;
    }
    let (own, notices) = mpsc::channel(PANE_NOTICES);
    notify.send(Notice::Queue { pane, notices }).await;
    let shared = notify;
    let notify = Notify { tx: own, waker: shared.waker.clone() };
    let mut attachment = match client.attach_with_history(&terminal, size).await {
        Ok(a) => a,
        Err(e) => {
            shared.send(Notice::AttachFailed { pane, why: as_sent(e) }).await;
            return;
        }
    };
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
