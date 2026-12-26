//! What the chats say back (`ChatNotice`): each chat's events, the names
//! of its devices, and the answers to what the person asked, put in words.

use super::super::super::chat::{ChatKey, ChatNotice, Watch, words};
use super::super::super::machines::MachineId;
use super::super::Workspace;
use crate::language::messages::chat as says;
use crate::language::{Message, Said};
use yori_client::SessionId;

impl Workspace {
    /// What a chat said.
    pub fn on_chat(&mut self, notice: ChatNotice) {
        self.version += 1;
        match notice {
            ChatNotice::Event { key, event } => {
                let Some(chat) = self.chats.get_mut(&key) else { return };
                let unread = chat.unread();
                let new = chat.heard(event);
                chat.settle_dismissed();
                if unread > 0 && chat.unread() == 0 {
                    self.notifications.withdraw_chat(&(key.machine.clone(), key.session.clone()));
                }
                if let Some(entry) = new {
                    self.chat_note(&key, &entry);
                }
            }
            ChatNotice::NotOpened { key, why } => self.with_chat(&key, |c| c.watch = Watch::Over(why)),
            ChatNotice::Names { key, names } => self.with_chat(&key, |c| c.names = Some(names)),
            ChatNotice::Sent { key, id, outcome } => {
                let outcome = outcome.and_then(|said| said.map(|_| ()).map_err(|n| words::not_sent(&n).into()));
                self.with_chat(&key, |c| c.sent(id, outcome));
            }
            ChatNotice::Added { .. } | ChatNotice::Accepted { .. } | ChatNotice::Dropped { .. } => {
                self.chat_answered(notice)
            }
            ChatNotice::Held { machine, sessions } => self.chats_held(&machine, sessions),
        }
    }

    /// The chats this home holds on `machine` (none, and why said, when
    /// they couldn't be read): kept, and watched first among the app's own.
    fn chats_held(&mut self, machine: &MachineId, sessions: Result<Vec<SessionId>, Said>) {
        let held = sessions.unwrap_or_else(|why| {
            self.say(says::held_unread(why));
            Vec::new()
        });
        self.chats.held.insert(machine.clone(), held);
        self.chat_listed(machine);
    }

    /// What the person asked was answered: done, or why not in words.
    fn chat_answered(&mut self, notice: ChatNotice) {
        let (key, outcome) = match notice {
            ChatNotice::Added { key, outcome } => (key, flatten(outcome, |n| words::not_added(&n))),
            ChatNotice::Accepted { key, outcome } => (key, flatten(outcome, |n| words::not_accepted(&n))),
            ChatNotice::Dropped { key, outcome } => (key, flatten(outcome, |r| words::refused(&r))),
            _ => return,
        };
        self.with_chat(&key, |c| c.answered(outcome));
    }

    fn with_chat(&mut self, key: &ChatKey, f: impl FnOnce(&mut super::super::super::chat::Chat)) {
        if let Some(chat) = self.chats.get_mut(key) {
            f(chat);
        }
    }
}

/// A request's answer as the panel says it: done, or why not in words.
fn flatten<E>(outcome: Result<Result<(), E>, Said>, words: impl FnOnce(E) -> Message) -> Result<(), Said> {
    match outcome {
        Ok(Ok(())) => Ok(()),
        Ok(Err(why)) => Err(words(why).into()),
        Err(why) => Err(why),
    }
}
