//! The chat panels: a
//! session's chat beside its panes in a window, opened by `chat.toggle`,
//! its panes' chat button or the session's unread count in the sidebar,
//! expanded to take the room, or closed; the chats themselves
//! (`model::chat`), opened through the bridge, and the facts the panel
//! shows. [`heard`] takes what the chats say; [`reading`] says what the
//! person read and notifies of what they can't see; [`acting`] is what the
//! person does in a panel; [`button`] is the chat button on its panes;
//! [`own`] the chats the app watches by itself.

mod acting;
mod button;
mod heard;
mod own;
mod reading;
mod shown;
pub(super) use shown::face_of;
#[cfg(test)]
mod tests;

use super::super::chat::panel::{Panel, Shows};
use super::super::chat::{ChatEffect, ChatKey, Watch};
use super::super::commands::Command;
use super::super::layout::WindowId;
use super::super::machines::MachineId;
use super::{Effect, Workspace};
use crate::language::messages::{chat as says, refusals};
use crate::language::{Said, Theirs};
use crate::model::layout_card::Asked;
use yori_client::{Role, SessionId};

impl Workspace {
    /// The chat of the focused pane's session in this window, if it is a
    /// session's pane.
    pub fn chat_key_here(&self) -> Option<ChatKey> {
        self.chat_key_in(self.layout.current())
    }

    fn chat_key_in(&self, window: WindowId) -> Option<ChatKey> {
        let pane = self.panes.get(&self.layout.active_in(window)?.stored_focus())?;
        Some(ChatKey { machine: pane.machine.clone(), session: pane.session.clone()? })
    }

    /// The chat panel this window shows (the focused pane's session's, if
    /// the person opened it here), and its chat.
    pub fn chat_shown(&self) -> Option<(ChatKey, Panel)> {
        self.chat_shown_in(self.layout.current())
    }

    /// As [`Workspace::chat_shown`], in window `window`.
    pub(super) fn chat_shown_in(&self, window: WindowId) -> Option<(ChatKey, Panel)> {
        let key = self.chat_key_in(window)?;
        let panel = *self.view_of(window)?.chat.get(&key)?;
        Some((key, panel))
    }

    /// `chat.toggle`, `chat.expand` and `chat.collapse`, for the focused
    /// pane's session.
    pub fn chat_command(&mut self, command: Command) -> Result<(), Said> {
        let key = self.chat_key_here().ok_or_else(says::no_session)?;
        let panel = self.win().chat.get(&key).copied();
        match command {
            Command::Chat => match panel {
                Some(_) if self.win().chat.typing => self.win_mut().chat.close(&key),
                _ => self.show_chat(&key, panel.map_or(Shows::Open, |p| p.shows)),
            },
            Command::ExpandChat => {
                let expanded = panel.is_some_and(|p| p.shows == Shows::Expanded);
                self.show_chat(&key, if expanded { Shows::Open } else { Shows::Expanded });
            }
            Command::CollapseChat => self.win_mut().chat.close(&key),
            _ => return Err(refusals::not_here(Theirs::code(command.id())).into()),
        }
        self.relayout();
        Ok(())
    }

    /// Show `key`'s panel in this window as `shows`, the composer taking
    /// the keyboard, opening its chat if the app hadn't: a person opened
    /// it, so it is always watched.
    pub(super) fn show_chat(&mut self, key: &ChatKey, shows: Shows) {
        if self.place_for(Asked::chat()).is_err() {
            return;
        }
        self.close_shells_in_window();
        self.chats.by_person.insert(key.clone());
        self.open_chat(key);
        self.win_mut().chat.show(key, shows);
        self.win_mut().chat.typing = true;
        self.version += 1;
    }

    /// The UI found no room in this window for the panel shown beside
    /// 360 px of panes: it closes, the footer says why, and its session's panes
    /// keep their chat button and count.
    pub(super) fn chat_without_room(&mut self) {
        if let Some((key, _)) = self.chat_shown() {
            self.win_mut().chat.close(&key);
            self.say_short(says::no_room(), says::too_narrow());
        }
    }

    /// Go to session `session` on `machine` and show its chat panel open
    /// (its unread count in the sidebar, a notification's click).
    pub fn chat_go(&mut self, machine: &MachineId, session: &SessionId) -> Result<(), Said> {
        self.open_session(session.as_str(), Some(machine))?;
        let key = ChatKey { machine: machine.clone(), session: session.clone() };
        self.show_chat(&key, Shows::Open);
        self.relayout();
        Ok(())
    }

    /// Open `key`'s chat through the bridge, unless it is open or opening.
    pub(super) fn open_chat(&mut self, key: &ChatKey) {
        let made = self.chats.get(key).is_none();
        let chat = self.chats.entry(key);
        if !made && !matches!(chat.watch, Watch::Over(_)) {
            return;
        }
        chat.reopen();
        self.effects.push(Effect::Chat(ChatEffect::Open(key.clone())));
    }

    /// The count on a session's row: its chat's unread messages, as the
    /// machine counts them, and a restart not seen yet.
    pub fn chat_unread(&self, machine: &MachineId, session: &SessionId) -> u64 {
        let key = ChatKey { machine: machine.clone(), session: session.clone() };
        self.chats.get(&key).map_or(0, |c| c.unread())
    }

    /// Machine `machine` was reached (kept for its panes' chat buttons):
    /// the chats this home holds there are asked for, to be opened, and
    /// its chats whose watch ended open again while their session is
    /// still listed: every one a person opened, and the app's own within
    /// their bound.
    pub(super) fn chat_reached(&mut self, machine: &MachineId) {
        self.chats.relaying.insert(machine.clone());
        if self.chats.held_asked.insert(machine.clone()) {
            self.effects.push(Effect::Chat(ChatEffect::Held(machine.clone())));
        }
        let listed: Vec<SessionId> = self.sessions_of(machine).iter().map(|s| s.id.clone()).collect();
        let over: Vec<ChatKey> = self
            .chats
            .iter()
            .filter(|(k, c)| &k.machine == machine && matches!(c.watch, Watch::Over(_)) && listed.contains(&k.session))
            .map(|(k, _)| k.clone())
            .filter(|k| self.chats.by_person.contains(k))
            .collect();
        for key in over {
            self.open_chat(&key);
        }
        self.own_chats_reached(machine);
    }

    /// `key`'s session's name as last listed (its id's short form if it
    /// isn't listed).
    pub fn chat_session_name(&self, key: &ChatKey) -> String {
        let listed = self.sessions_of(&key.machine).iter().find(|s| s.id == key.session);
        listed.map_or_else(|| key.session.to_string(), |s| s.name.clone())
    }

    /// `key`'s machine's name.
    pub fn chat_machine_name(&self, key: &ChatKey) -> String {
        self.machine_view(&key.machine).map_or_else(|| key.machine.to_string(), |m| m.name.clone())
    }

    /// Whether this home is an owner of `key`'s session's machine, as the
    /// session's listing says (its role there).
    pub fn chat_owner(&self, key: &ChatKey) -> bool {
        self.chat_role(key) == Some(Role::Owner)
    }

    /// This home's role in `key`'s session, as its listing says (none for
    /// one not listed, or kept only by the launch cache).
    pub fn chat_role(&self, key: &ChatKey) -> Option<Role> {
        let listed = self.sessions_of(&key.machine).iter().find(|s| s.id == key.session);
        listed.and_then(|s| s.listed_role())
    }
}
