//! The chat button on a pane's bar (the chat closed): on every pane
//! of a session whose chat told where this home stands, or that its
//! listing gives this app a role in (an owner's every session there, a
//! member's before the chat opens too), once the app has reached that
//! machine.
//! Every pane of the session shows the same unread count; the button is
//! pressed while the session's panel is open in the window.

use super::super::super::chat::ChatKey;
use super::super::super::chat::panel::{Button, Shows};
use super::super::super::layout::PaneId;
use super::super::super::pane::Pane;
use super::super::Workspace;

impl Workspace {
    /// `pane`'s chat button, if its bar shows one.
    pub fn chat_button(&self, pane: &Pane) -> Option<Button> {
        let key = chat_key_of(pane)?;
        let told = self.chats.get(&key).is_some_and(|c| c.standing().is_some());
        let has_role = self.chat_role(&key).is_some() && self.chats.relaying.contains(&key.machine);
        if !told && !has_role {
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
