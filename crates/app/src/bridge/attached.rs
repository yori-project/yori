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
use yori_client::{Client, Event, Size};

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
    // A `Leave` of its session sent before goes first (its task may have
    // ended without saying: then there's nothing to wait for).
    if let Some(mut left) = after {
        let _ = left.wait_for(|done| *done).await;
    }
    // What the attachment hears goes to the window in a queue of the
    // pane's own, so another pane's flood never holds it up.
    let (own, notices) = mpsc::channel(PANE_NOTICES);
    notify.send(Notice::Queue { pane, notices }).await;
    let shared = notify;
    let notify = Notify { tx: own, waker: shared.waker.clone() };
    // A pane shows its terminal for the first time (a reconnect is the
    // attachment's own, never this): with what it printed before.
    let mut attachment = match client.attach_with_history(&terminal, size).await {
        Ok(a) => a,
        Err(e) => {
            shared.send(Notice::AttachFailed { pane, why: as_sent(e) }).await;
            return;
        }
    };
    let mut held: Option<Notice> = None;
    loop {
        // Every arm is cancel-safe: two channels' `recv`, and `reserve`,
        // which only loses its place in the queue.
        tokio::select! {
            what = calls.recv() => {
                let sent = match what {
                    Some(PaneCall::Input(bytes)) => attachment.input(bytes),
                    Some(PaneCall::Resize(size)) => attachment.resize(size),
                    Some(PaneCall::Take) => attachment.take(),
                    Some(PaneCall::HandBack) => attachment.hand_back(),
                    Some(PaneCall::Give(to)) => attachment.give(to),
                    Some(PaneCall::Ask) => attachment.ask_to_drive(),
                    Some(PaneCall::CancelAsk) => attachment.cancel_ask(),
                    Some(PaneCall::NotNow(by)) => attachment.not_now(by),
                    Some(PaneCall::Look(looking)) => attachment.look(looking),
                    Some(PaneCall::Seen(turn)) => attachment.seen(turn),
                    Some(PaneCall::Fed(bytes)) => {
                        attachment.fed(bytes);
                        Ok(())
                    }
                    None => break,
                };
                if let Err(e) = sent {
                    // Said in the pane, after what's already on its way.
                    held = match held.take() {
                        Some(first) => {
                            notify.send(first).await;
                            Some(Notice::Pane { pane, event: Event::Error(e.to_string()) })
                        }
                        None => Some(Notice::Pane { pane, event: Event::Error(e.to_string()) }),
                    };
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
