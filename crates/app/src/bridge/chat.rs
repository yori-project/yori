//! What the chat panels ask of sessions' chats: each
//! chat the app opened is a `SessionChat` on the client of the session's
//! machine (which relays it), as this home, read by a task of its own that
//! passes every event to the window in order; what the person asks is
//! carried out on a handle of it (`ChatRequests`), each answered back.
//! The client crate does every step of the chat itself; nothing here
//! decides anything.

use super::{Notice, Notify};
use crate::language::Said;
use crate::language::messages::chat as says;
use crate::language::messages::refusals;
use crate::model::chat::{ChatEffect, ChatKey, ChatNotice};
use crate::model::machines::MachineId;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::task::JoinHandle;
use yori_client::Client;
use yori_client::session_chat::{Backlog, ChatEvent, ChatRequests, DeviceNames, Replaced, SessionChat};

/// How many entries an opening tells of what this home kept: as many as
/// the model keeps.
const BACKLOG: usize = crate::model::chat::MOST_ENTRIES;

/// What the bridge carries a chat effect out with: the client of a
/// machine (none while it isn't connected), this machine's, which names
/// devices, the window's notices, and the tasks it owns.
pub(super) struct With<'a> {
    pub of: &'a dyn Fn(&MachineId) -> Option<Arc<Client>>,
    pub here: &'a Arc<Client>,
    pub notify: &'a Notify,
    pub tasks: &'a mut Vec<JoinHandle<()>>,
}

/// The chats open, each read by a task of its own.
#[derive(Default)]
pub(super) struct Chatting {
    open: HashMap<ChatKey, Opened>,
}

struct Opened {
    requests: ChatRequests,
    task: JoinHandle<()>,
}

impl Drop for Chatting {
    fn drop(&mut self) {
        for (_, opened) in self.open.drain() {
            opened.task.abort();
        }
    }
}

impl Chatting {
    /// Carry out `effect`, with `of` the client of a machine (none while
    /// it isn't connected) and `here` this machine's, which names devices.
    pub(super) fn run(&mut self, effect: ChatEffect, with: With) {
        match effect {
            ChatEffect::Open(key) => self.open(key, with),
            ChatEffect::Held(machine) => {
                let (c, notify) = ((with.of)(&machine), with.notify.clone());
                with.tasks.push(tokio::spawn(async move {
                    let sessions = match c {
                        Some(c) => c.chats_held().await.map_err(as_sent),
                        None => Err(refusals::machine_not_connected().into()),
                    };
                    notify.send(Notice::Chat(ChatNotice::Held { machine, sessions })).await;
                }));
            }
            other => self.ask(other, with.notify, with.tasks),
        }
    }

    /// Every effect is answered, as not connected, while this machine's
    /// daemon isn't.
    pub(super) fn not_connected(&mut self, effect: ChatEffect, notify: &Notify, tasks: &mut Vec<JoinHandle<()>>) {
        self.open.clear();
        self.ask(effect, notify, tasks);
    }

    fn open(&mut self, key: ChatKey, with: With) {
        let With { of, here, notify, tasks } = with;
        if let Some(old) = self.open.remove(&key) {
            old.task.abort();
        }
        let opened = match of(&key.machine) {
            None => Err(says::opens_once_connected().into()),
            Some(c) => c.chat(&key.session, Backlog::Last(BACKLOG)).map_err(as_sent),
        };
        let chat = match opened {
            Ok(chat) => chat,
            Err(why) => {
                let notify = notify.clone();
                tasks.push(tokio::spawn(
                    async move { notify.send(Notice::Chat(ChatNotice::NotOpened { key, why })).await },
                ));
                return;
            }
        };
        let requests = chat.requests();
        let task = tokio::spawn(read(chat, key.clone(), here.clone(), notify.clone()));
        self.open.insert(key, Opened { requests, task });
    }

    /// A request of an open chat, answered back; one of a chat that isn't
    /// open is answered so.
    fn ask(&mut self, effect: ChatEffect, notify: &Notify, tasks: &mut Vec<JoinHandle<()>>) {
        let key = match &effect {
            ChatEffect::Send { key, .. }
            | ChatEffect::Add { key, .. }
            | ChatEffect::Accept { key, .. }
            | ChatEffect::Read { key, .. } => key.clone(),
            ChatEffect::Drop(key) | ChatEffect::Open(key) => key.clone(),
            ChatEffect::Held(_) => return,
            // Said in the app's log whether or not the machine answers.
            ChatEffect::Capped(line) => return eprintln!("yori-app: {line}"),
        };
        let requests = self.open.get(&key).map(|o| o.requests.clone());
        let notify = notify.clone();
        tasks.push(tokio::spawn(async move {
            if let Some(notice) = answer(effect, requests).await {
                notify.send(Notice::Chat(notice)).await;
            }
        }));
    }
}

/// Why the client crate or the daemon refused, in its own sentence.
fn as_sent(why: yori_client::Error) -> Said {
    Said::AsSent(why.to_string())
}

/// What a request's answer tells the model (nothing for a read).
async fn answer(effect: ChatEffect, requests: Option<ChatRequests>) -> Option<ChatNotice> {
    Some(match effect {
        ChatEffect::Send { key, id, text } => {
            ChatNotice::Sent { key, id, outcome: asked(requests, |r| async move { r.send(text).await }).await }
        }
        ChatEffect::Add { key, device } => {
            ChatNotice::Added { key, outcome: asked(requests, |r| async move { r.add(device).await }).await }
        }
        ChatEffect::Accept { key, device } => {
            ChatNotice::Accepted { key, outcome: asked(requests, |r| async move { r.accept(device).await }).await }
        }
        ChatEffect::Drop(key) => {
            ChatNotice::Dropped { key, outcome: asked(requests, |r| async move { r.drop_stuck().await }).await }
        }
        ChatEffect::Read { through, .. } => {
            // A read the chat can't take now is said again by the next
            // opening, which starts from nothing said (`Chat::reopen`).
            let _ = asked(requests, |r| async move { r.read(through).await }).await;
            return None;
        }
        ChatEffect::Open(key) => ChatNotice::NotOpened { key, why: says::not_open().into() },
        ChatEffect::Held(_) | ChatEffect::Capped(_) => return None,
    })
}

/// `ask` on the chat's handle, its error in words; a chat that isn't open
/// says so.
async fn asked<T, F>(requests: Option<ChatRequests>, ask: impl FnOnce(ChatRequests) -> F) -> Result<T, Said>
where
    F: std::future::Future<Output = Result<T, yori_client::Error>>,
{
    match requests {
        Some(r) => ask(r).await.map_err(as_sent),
        None => Err(says::not_open().into()),
    }
}

/// Read `chat` until it ends: first what this home calls each device (as
/// `yori chat` names them, from this machine's daemon), then every event.
/// A chat that stops without saying why is said to have stopped.
async fn read(mut chat: SessionChat, key: ChatKey, here: Arc<Client>, notify: Notify) {
    match DeviceNames::of(&here).await {
        Ok(names) => notify.send(Notice::Chat(ChatNotice::Names { key: key.clone(), names })).await,
        Err(e) => {
            let why = says::names_unread(as_sent(e)).into();
            notify.send(Notice::Chat(ChatNotice::NotOpened { key, why })).await;
            return;
        }
    }
    let mut said_why = false;
    while let Some(event) = chat.next().await {
        if let ChatEvent::Replaced(replaced) = &event {
            log_replaced(&key, replaced);
        }
        said_why = matches!(event, ChatEvent::Ended(_) | ChatEvent::Failed(_));
        notify.send(Notice::Chat(ChatNotice::Event { key: key.clone(), event })).await;
    }
    if !said_why {
        let why = says::opens_again().into();
        notify.send(Notice::Chat(ChatNotice::NotOpened { key, why })).await;
    }
}

/// Items a later release kept in the chat's files that this client's own
/// writes replaced: said in the app's log with which they were, as the
/// chat says it in one line (`model::chat::replaced`).
fn log_replaced(key: &ChatKey, replaced: &Replaced) {
    eprintln!(
        "yori-app: the chat of session {} on {} replaced items a later Yori kept in its files: {replaced:?}",
        key.session.as_str(),
        key.machine.as_str()
    );
}
