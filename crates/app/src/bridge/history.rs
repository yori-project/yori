//! What a session's history tab asks of a machine's client: a page of the
//! session's history, read on its machine through the client this app keeps of
//! it, and that machine's history news, heard by a task of its own while a tab
//! of it is open. The daemon there decides who may read and words nothing
//! (D27); the client says when entries may have been missed, never polled.

use super::{Notice, Notify};
use crate::model::history::{HistoryEffect, HistoryNotice, PAGE, Unread};
use crate::model::machines::MachineId;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::task::JoinHandle;
use yori_client::{Client, Feature};

/// The machines whose history news is heard, each by a task of its own.
#[derive(Default)]
pub(super) struct Hearing {
    live: HashMap<MachineId, JoinHandle<()>>,
}

impl Drop for Hearing {
    fn drop(&mut self) {
        for (_, task) in self.live.drain() {
            task.abort();
        }
    }
}

impl Hearing {
    /// Carry out `effect`, with `of` the client of a machine (none while it
    /// isn't connected: a read is answered so, and hearing waits for the
    /// model to ask again once the machine is reached).
    pub(super) fn run(
        &mut self,
        effect: HistoryEffect,
        of: impl Fn(&MachineId) -> Option<Arc<Client>>,
        notify: &Notify,
        tasks: &mut Vec<JoinHandle<()>>,
    ) {
        let notify = notify.clone();
        match effect {
            HistoryEffect::Hear { machine } => {
                if let Some(task) = self.live.remove(&machine) {
                    task.abort();
                }
                let Some(c) = of(&machine) else { return };
                // Subscribed here, before any read this tab asks next is
                // carried out: nothing recorded between them is missed.
                let mut news = c.history_news();
                let key = machine.clone();
                let task = tokio::spawn(async move {
                    while let Some(news) = news.next().await {
                        notify.send(Notice::History(HistoryNotice::News { machine: machine.clone(), news })).await;
                    }
                });
                self.live.insert(key, task);
            }
            HistoryEffect::Unhear { machine } => {
                if let Some(task) = self.live.remove(&machine) {
                    task.abort();
                }
            }
            HistoryEffect::Read { pane, ask, machine, session, before } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let result = match c {
                        Some(c) if !c.can(Feature::SessionHistory) => Err(Unread::Older),
                        Some(c) => {
                            c.session_history(&session, before, PAGE).await.map_err(|e| Unread::Said(e.to_string()))
                        }
                        None => Err(Unread::Said("that machine isn't connected".to_string())),
                    };
                    notify.send(Notice::History(HistoryNotice::Read { pane, ask, result })).await;
                }));
            }
        }
    }
}
