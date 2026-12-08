//! The chat panel's clicks, and the composer's keys: while it has the keyboard,
//! every key that isn't one of the app's chords is its own and never reaches a
//! program, released either; ⌘V pastes into it; the app's chords (`chat.toggle`
//! among them) still run.

use super::super::App;
use super::super::input::KeyPress;
use super::super::scene::Target;
use crate::model::commands::Command;
use yori_vt::KeyAction;

/// How far the page keys scroll the list when it hasn't been drawn yet.
const PAGE: f32 = 300.0;

impl App {
    /// A click: one in the chat panel, on a pane's chat
    /// button or on a session's unread count is the chat's (whether it
    /// was); anywhere else gives the keyboard back to the panes.
    pub(in super::super) fn chat_clicked(&mut self, target: &Target) -> bool {
        let done = match target {
            Target::Chat(hit) => self.workspace.chat_click(*hit),
            Target::ChatButton(pane) => {
                self.workspace.chat_button_click(*pane);
                Ok(())
            }
            Target::ChatUnread { machine, session } => self.workspace.chat_go(machine, session),
            Target::ChatLink(target) => {
                self.chat_link_pressed(target);
                Ok(())
            }
            _ => {
                self.workspace.win_mut().chat.typing = false;
                return false;
            }
        };
        if let Err(why) = done {
            self.workspace.say(why);
        }
        true
    }

    /// A key, while the chat composer has the keyboard: whether it took it.
    pub(in super::super) fn chat_took_key(&mut self, press: &KeyPress) -> bool {
        if press.action == KeyAction::Release || !self.workspace.chat_typing() {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        match bound {
            Some(Command::Paste) => {
                self.app_keys.insert(press.code);
                if let Err(why) = self.paste_into_chat() {
                    self.workspace.say(why);
                }
            }
            Some(_) => return false,
            None => {
                self.app_keys.insert(press.code);
                let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
                let text = if plain { press.text.clone() } else { String::new() };
                let page = self.ui().scene.chat_most.map_or(PAGE, |(_, room)| room * 0.9);
                self.workspace.chat_key(press.chord_key(), &text, press.mods.shift.is_some(), page);
            }
        }
        self.redraw();
        true
    }
}
