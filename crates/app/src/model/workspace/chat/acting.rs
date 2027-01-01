//! What the person does in the chat panel shown: its buttons and cards,
//! the composer's keys and paste, and scrolling its list. Each request goes to
//! the bridge once, at the person's word, never again by itself.

use super::super::super::chat::panel::{Hit, Shows, View};
use super::super::super::chat::{Asking, ChatEffect, ChatKey};
use super::super::{Effect, Workspace};
use crate::language::Said;
use crate::model::blocks::Block;

impl Workspace {
    /// A click on `hit` in the panel shown.
    pub fn chat_click(&mut self, hit: Hit) -> Result<(), Said> {
        let Some((key, panel)) = self.chat_shown() else { return Ok(()) };
        self.version += 1;
        match hit {
            Hit::Expand => self.chat_expand(&key, panel.shows),
            Hit::Collapse => {
                self.win_mut().chat.close(&key);
                self.relayout();
            }
            Hit::People => self.chat_view(&key, View::People),
            Hit::Back => self.chat_view(&key, View::Chat),
            Hit::Composer | Hit::List => self.win_mut().chat.typing = hit == Hit::Composer,
            Hit::Send => self.chat_send(&key),
            Hit::Add(device) => self.chat_ask(&key, Asking::Add(device)),
            Hit::Accept(device) => self.chat_ask(&key, Asking::Accept(device)),
            Hit::Drop => self.chat_ask(&key, Asking::Drop),
            Hit::NotNow(device) => {
                if let Some(chat) = self.chats.get_mut(&key) {
                    chat.not_now(device);
                }
            }
        }
        Ok(())
    }

    /// Expand the panel of `key`, shown as `shows` now, or put it back
    /// beside the panes.
    fn chat_expand(&mut self, key: &ChatKey, shows: Shows) {
        let next = if shows == Shows::Expanded { Shows::Open } else { Shows::Expanded };
        self.show_chat(key, next);
        self.relayout();
    }

    fn chat_view(&mut self, key: &ChatKey, view: View) {
        if let Some(panel) = self.win_mut().chat.get_mut(key) {
            panel.view = view;
            panel.scroll = 0.0;
        }
    }

    /// Ask `asking` of `key`'s chat, unless something is asked already.
    fn chat_ask(&mut self, key: &ChatKey, asking: Asking) {
        let Some(chat) = self.chats.get_mut(key) else { return };
        if chat.asking.is_some() {
            return;
        }
        chat.asking = Some(asking);
        chat.card_said = None;
        let effect = match asking {
            Asking::Add(device) => ChatEffect::Add { key: key.clone(), device },
            Asking::Accept(device) => ChatEffect::Accept { key: key.clone(), device },
            Asking::Drop => ChatEffect::Drop(key.clone()),
        };
        self.effects.push(Effect::Chat(effect));
    }

    /// Send what the composer of `key`'s chat holds.
    fn chat_send(&mut self, key: &ChatKey) {
        let Some(chat) = self.chats.get_mut(key) else { return };
        match chat.send() {
            Ok(Some(sending)) => {
                let effect = ChatEffect::Send { key: key.clone(), id: sending.id, text: sending.text };
                self.effects.push(Effect::Chat(effect));
                if let Some(panel) = self.win_mut().chat.get_mut(key) {
                    panel.scroll = 0.0;
                }
            }
            Ok(None) => {}
            Err(why) => chat.said = Some(why),
        }
    }

    /// Whether the composer of the panel shown has the keyboard: never one
    /// that is folded away, or that the window's layout has no place for.
    pub fn chat_typing(&self) -> bool {
        self.win().chat.typing && self.chat_shown().is_some() && self.outside().first(Block::Chat).is_some()
    }

    /// A key while the composer has the keyboard (`key` its name, `text`
    /// what it types): whether it was the composer's. Escape gives the
    /// keyboard back to the panes; the page keys scroll the list by `page`;
    /// Enter sends, Shift+Enter starts a new line.
    pub fn chat_key(&mut self, key: Option<&str>, text: &str, shift: bool, page: f32) -> bool {
        let Some((chat_key, _)) = self.chat_shown().filter(|_| self.chat_typing()) else { return false };
        self.version += 1;
        match key {
            Some("escape") => self.win_mut().chat.typing = false,
            Some("pageup") => self.win_mut().chat.scroll(&chat_key, page, f32::MAX),
            Some("pagedown") => self.win_mut().chat.scroll(&chat_key, -page, f32::MAX),
            Some("enter") if !shift => self.chat_send(&chat_key),
            _ => {
                if let Some(chat) = self.chats.get_mut(&chat_key) {
                    chat.composer.key(key, text);
                    chat.said = None;
                }
            }
        }
        true
    }

    /// Text pasted while the composer has the keyboard.
    pub fn chat_paste(&mut self, text: &str) {
        let Some((key, _)) = self.chat_shown() else { return };
        if let Some(chat) = self.chats.get_mut(&key) {
            chat.composer.type_text(text);
            self.version += 1;
        }
    }

    /// The wheel over the panel's list: `by` pixels up (positive) or down,
    /// held within `most`, the furthest it scrolls as last drawn.
    pub fn chat_scroll(&mut self, by: f32, most: f32) {
        let Some((key, _)) = self.chat_shown() else { return };
        self.win_mut().chat.scroll(&key, by, most);
        self.version += 1;
    }
}
