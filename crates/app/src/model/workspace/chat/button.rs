//! The chat button on a pane's bar (the chat closed): on every pane
//! of a session whose chat this home is in, waits for or is offered, as
//! the chat's status says, or whose machine this home is an owner of, as
//! the session's listing says, while that machine's daemon relays chat.
//! Every pane of the session shows the same unread count; the button is
//! pressed while the session's panel is open in the window.

use super::super::super::chat::panel::{Button, Shows};
use super::super::super::chat::{Chat, ChatKey};
use super::super::super::layout::PaneId;
use super::super::super::pane::Pane;
use super::super::Workspace;
use yori_client::session_chat::Standing;

impl Workspace {
    /// `pane`'s chat button, if its bar shows one.
    pub fn chat_button(&self, pane: &Pane) -> Option<Button> {
        let key = chat_key_of(pane)?;
        let in_chat = self.chats.get(&key).is_some_and(this_home_has_a_chat);
        let may_open = self.chat_owner(&key) && self.chats.relaying.contains(&key.machine);
        if !in_chat && !may_open {
            return None;
        }
        let unread = self.chat_unread(&key.machine, &key.session);
        Some(Button { unread, pressed: self.chat_pressed(&key) })
    }

    /// A click on `pane`'s chat button: pressed, its session's panel
    /// closes; else the pane is focused and its session's panel shows with
    /// the composer taking the keyboard (beside the panes, or expanded if
    /// it was open expanded while another session's pane had the focus).
    pub fn chat_button_click(&mut self, pane: PaneId) {
        let Some(key) = self.panes.get(&pane).and_then(chat_key_of) else { return };
        if self.chat_pressed(&key) {
            self.win_mut().chat.close(&key);
        } else {
            self.focus(pane);
            let shows = self.win().chat.get(&key).map_or(Shows::Open, |p| p.shows);
            self.show_chat(&key, shows);
        }
        self.relayout();
    }

    /// `key`'s panel is the one this window shows.
    fn chat_pressed(&self, key: &ChatKey) -> bool {
        self.chat_shown().is_some_and(|(shown, _)| &shown == key)
    }
}

/// The chat of `pane`'s session, if it is a session's pane.
fn chat_key_of(pane: &Pane) -> Option<ChatKey> {
    Some(ChatKey { machine: pane.machine.clone(), session: pane.session.clone()? })
}

/// Where the chat's status says this home stands (D27: never guessed
/// before it is told): in the chat, waiting for it or offered it, which
/// every standing but a session with no chat yet is.
fn this_home_has_a_chat(chat: &Chat) -> bool {
    match chat.standing() {
        None | Some(Standing::Unopened) => false,
        Some(
            Standing::Inside
            | Standing::Waiting
            | Standing::Behind
            | Standing::Joining
            | Standing::Offered { .. }
            | Standing::NeedsUpdate
            | Standing::MachineWaits { .. },
        ) => true,
    }
}
