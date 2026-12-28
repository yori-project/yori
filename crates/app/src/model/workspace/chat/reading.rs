//! What the person read: a chat counts as seen while its panel is open on the
//! chat, and drawn beside the panes, on the shown tab's session of a window
//! that can be seen, one of the app's windows having the focus; with its newest
//! entry in view, the chat is read through its newest ordered entry, and
//! the session's machine is told. A message that comes while its chat isn't
//! seen notifies; a chat's notification goes once it is seen, its unread count
//! falls to 0, or it is no longer open here. A count that is still 0 withdraws
//! nothing: the machine tells a message first, and its count after.

use super::super::super::chat::panel::{PanelPlace, View};
use super::super::super::chat::{ChatEffect, ChatKey};
use super::super::super::machines::MachineId;
use super::super::super::settings::Notify;
use super::super::{Effect, Workspace};
use crate::language::Theirs;
use crate::language::messages::notifications;
use crate::model::workspace::notify::Says;
use yori_client::SessionId;
use yori_client::session_chat::{Entry, Happened};

impl Workspace {
    /// Each turn: the chats seen are read as far as their newest entry in
    /// view, and notifications that no longer hold are withdrawn.
    pub(in super::super) fn chat_reads(&mut self) {
        for (key, at_newest) in self.chats_seen() {
            let Some(chat) = self.chats.get_mut(&key) else { continue };
            chat.restart_unseen = false;
            let through = chat.newest_order();
            // Only once the machine says this home is in the chat: a read
            // asked before its status is told would go nowhere.
            if at_newest && chat.can_write() && through > chat.read_said {
                chat.read_said = through;
                self.effects.push(Effect::Chat(ChatEffect::Read { key: key.clone(), through }));
            }
            self.notifications.withdraw_chat(&(key.machine.clone(), key.session.clone()));
        }
        let open = |machine: &MachineId, session: &SessionId| {
            self.chats.get(&ChatKey { machine: machine.clone(), session: session.clone() }).is_some()
        };
        let gone: Vec<_> = self.notifications.chats.keys().filter(|(m, s)| !open(m, s)).cloned().collect();
        for key in gone {
            self.notifications.withdraw_chat(&key);
        }
    }

    /// The chats the person sees now, each with whether its newest entry
    /// is in view.
    pub(in super::super) fn chats_seen(&self) -> Vec<(ChatKey, bool)> {
        if self.focused_window().is_none() {
            return Vec::new();
        }
        let mut seen = Vec::new();
        for (w, v) in self.windows().filter(|(_, v)| v.window_shown) {
            let Some(tab) = self.layout.active_in(w) else { continue };
            let Some(pane) = self.panes.get(&tab.stored_focus()) else { continue };
            let Some(session) = pane.session.clone() else { continue };
            let key = ChatKey { machine: pane.machine.clone(), session };
            let Some(panel) = v.chat.get(&key) else { continue };
            let drawn = matches!(v.geometry.and_then(|g| g.chat), Some(PanelPlace::Beside(..)));
            if !drawn || panel.view != View::Chat {
                continue;
            }
            seen.push((key, panel.at_newest()));
        }
        seen
    }

    /// A message someone else sent came in `key`'s chat: a notification,
    /// unless the person sees that chat or notifications are off.
    pub(super) fn chat_note(&mut self, key: &ChatKey, entry: &Entry) {
        if self.notifications.setting == Notify::Off || self.chats_seen().iter().any(|(k, _)| k == key) {
            return;
        }
        let Happened::Message { number, text, .. } = &entry.what else { return };
        let Some(chat) = self.chats.get(key) else { return };
        let sender = chat.names.as_ref().map(|n| n.of_device(&number.sender));
        let who = sender.as_ref().and_then(super::super::super::chat::words::name_of);
        let who = who.unwrap_or_else(|| sender.map_or_else(String::new, |s| s.fingerprint.short()));
        let first = yori_client::session_chat::shown(text).lines().next().unwrap_or_default().to_string();
        let session = Theirs::name(self.chat_session_name(key));
        let machine = Theirs::name(self.chat_machine_name(key));
        let says = Says {
            title: notifications::message_in(Theirs::name(who), session).into(),
            lines: vec![Theirs::typed(first).into(), notifications::on(machine).into()],
        };
        self.notifications.show_chat(&key.machine, &key.session, &says, &self.languages);
    }
}
