//! Keyboard, shortcut, clipboard, and address-bar editing for embedded Browser panes.

use super::App;
use super::browser_chords::{BrowserChord, browser_chord_action, is_primary_shortcut};
use super::browser_input::HeldBrowserKey;
use super::browser_keycodes::{EVENTFLAG_IS_REPEAT, cef_key_modifiers, lookup as lookup_keycodes, resolve_key_chars};
use super::input::KeyPress;
use super::user_event::PasteTo;
use crate::model::browser::BrowserMode;
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::state::AddressEdit;
use crate::model::layout::PaneId;
use yori_vt::KeyAction;

impl App {
    /// Handle keyboard input when a Browser pane is focused (address bar or web page).
    pub(super) fn browser_took_key(&mut self, press: &KeyPress) -> bool {
        let Some(pane) = self.workspace.layout.focused().filter(|p| self.workspace.browsers.contains(*p)) else {
            if self.browser_pointer.focused_browser.is_some() {
                self.release_browser_inputs();
            }
            return false;
        };
        if let Some(handled) = self.browser_shortcut_key(pane, press) {
            return handled;
        }
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.active_tab().editing_address) {
            self.release_browser_inputs();
            return self.browser_address_key(pane, press);
        }
        let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.active_id().0) else { return false };
        self.send_browser_key_event(pane, id, press);
        true
    }

    /// Paste text into either the Browser address bar or the active web page.
    pub(super) fn paste_into_browser(&mut self, pane: PaneId, text: String) {
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.active_tab().editing_address) {
            self.workspace.browser_address_edit(pane, AddressEdit::Insert(text));
            self.redraw();
            return;
        }
        if let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.active_id().0) {
            self.browser_host.send_msg(&HostMsg::ImeCommit { id, text });
        }
    }

    fn browser_shortcut_key(&mut self, pane: PaneId, press: &KeyPress) -> Option<bool> {
        let is_remote = self.is_remote_desktop_pane(pane);
        if !is_remote && let Some(handled) = self.try_ctrl_tab_chord(pane, press) {
            return Some(handled);
        }
        if is_primary_shortcut(self.platform, press)
            && let Some(handled) = self.try_browser_chord(pane, press, press.chord_key(), press.mods.shift.is_some())
        {
            return Some(handled);
        }
        let bound = self.workspace.keymap.app_command(&press.chord(self.platform)?)?;
        self.handle_browser_app_command(pane, press, bound, is_remote)
    }

    fn try_ctrl_tab_chord(&mut self, pane: PaneId, press: &KeyPress) -> Option<bool> {
        let ctrl_only = press.mods.ctrl.is_some() && press.mods.super_.is_none() && press.mods.alt.is_none();
        if !ctrl_only || press.chord_key() != Some("tab") {
            return None;
        }
        if !self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.supports_tabs()) {
            return None;
        }
        let action = if press.mods.shift.is_some() { BrowserChord::PrevTab } else { BrowserChord::NextTab };
        Some(self.dispatch_browser_chord(pane, press, action))
    }

    fn handle_browser_app_command(
        &mut self,
        pane: PaneId,
        press: &KeyPress,
        bound: crate::model::commands::Command,
        is_remote: bool,
    ) -> Option<bool> {
        use crate::model::commands::Command;
        if is_remote && matches!(bound, Command::Copy | Command::Paste | Command::SelectAll) {
            return None;
        }
        if bound == Command::Paste {
            if press.action == KeyAction::Press {
                self.app_keys.insert(press.code);
                self.trigger_browser_paste(pane);
            }
            return Some(true);
        }
        Some(false)
    }

    fn is_remote_desktop_pane(&self, pane: PaneId) -> bool {
        self.workspace.browsers.panes.get(&pane).is_some_and(|b| matches!(b.mode, BrowserMode::RemoteDesktop { .. }))
    }

    fn try_browser_chord(&mut self, pane: PaneId, press: &KeyPress, key: Option<&str>, shift: bool) -> Option<bool> {
        let b = self.workspace.browsers.panes.get(&pane)?;
        if matches!(b.mode, BrowserMode::RemoteDesktop { .. }) {
            return None;
        }
        let action =
            browser_chord_action(key?, shift, b.active_tab().editing_address, b.supports_tabs(), self.platform)?;
        Some(self.dispatch_browser_chord(pane, press, action))
    }

    fn dispatch_browser_chord(&mut self, pane: PaneId, press: &KeyPress, action: BrowserChord) -> bool {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return true;
        }
        self.app_keys.insert(press.code);
        if press.action == KeyAction::Press || action.repeats() {
            self.run_browser_chord(pane, action);
        }
        true
    }

    fn run_browser_chord(&mut self, pane: PaneId, action: BrowserChord) {
        let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.active_id().0) else { return };
        match action {
            BrowserChord::NewTab
            | BrowserChord::CloseTab
            | BrowserChord::PrevTab
            | BrowserChord::NextTab
            | BrowserChord::TabIndex(_) => self.run_tab_chord(pane, action),
            BrowserChord::FocusAddress => self.edit_browser_address(pane, AddressEdit::Focus),
            BrowserChord::Reload => self.browser_host.send_msg(&HostMsg::Reload { id }),
            BrowserChord::Back => self.browser_host.send_msg(&HostMsg::Back { id }),
            BrowserChord::Forward => self.browser_host.send_msg(&HostMsg::Forward { id }),
            BrowserChord::PageEdit(cmd) => self.browser_host.send_msg(&HostMsg::Edit { id, command: cmd.into() }),
            other => self.run_address_chord(pane, other),
        }
    }

    fn run_tab_chord(&mut self, pane: PaneId, action: BrowserChord) {
        self.release_browser_inputs();
        match action {
            BrowserChord::NewTab => {
                self.workspace.add_browser_tab(pane, None, true);
            }
            BrowserChord::CloseTab => {
                self.workspace.close_active_browser_tab(pane);
            }
            BrowserChord::PrevTab => self.workspace.step_browser_tab(pane, -1),
            BrowserChord::NextTab => self.workspace.step_browser_tab(pane, 1),
            BrowserChord::TabIndex(idx) => self.workspace.select_browser_tab_index(pane, idx),
            _ => {}
        }
        self.redraw();
    }

    fn run_address_chord(&mut self, pane: PaneId, action: BrowserChord) {
        match action {
            BrowserChord::AddressSelectAll => self.edit_browser_address(pane, AddressEdit::SelectAll),
            BrowserChord::AddressCopy => self.copy_browser_address(pane),
            BrowserChord::AddressCut => {
                self.copy_browser_address(pane);
                self.edit_browser_address(pane, AddressEdit::Clear);
            }
            BrowserChord::AddressPaste => {
                let _ = self.start_clipboard_read(PasteTo::Browser(pane));
            }
            BrowserChord::AddressClear => self.edit_browser_address(pane, AddressEdit::Clear),
            _ => {}
        }
    }

    fn edit_browser_address(&mut self, pane: PaneId, edit: AddressEdit) {
        self.workspace.browser_address_edit(pane, edit);
        self.redraw();
    }

    fn trigger_browser_paste(&mut self, pane: PaneId) {
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.active_tab().editing_address) {
            let _ = self.start_clipboard_read(PasteTo::Browser(pane));
        } else if let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.active_id().0) {
            self.browser_host.send_msg(&HostMsg::Edit { id, command: "paste".into() });
        }
    }

    fn copy_browser_address(&self, pane: PaneId) {
        let Some(text) = self.workspace.browsers.panes.get(&pane).map(|b| b.active_tab().address.as_str()) else {
            return;
        };
        if !text.is_empty()
            && let Ok(cb) = &self.clipboard
        {
            let _ = cb.write(text);
        }
    }

    fn send_browser_key_event(&mut self, pane: PaneId, id: u64, press: &KeyPress) {
        let kc = lookup_keycodes(press.code, self.platform);
        let repeat_flag = if press.action == KeyAction::Repeat { EVENTFLAG_IS_REPEAT } else { 0 };
        let mods = cef_key_modifiers(press) | kc.flags | repeat_flag;
        if press.action == KeyAction::Release {
            let held = self.browser_pointer.held_keys.remove(&(pane, press.code));
            let (char_code, unmodified_char) =
                held.map(|h| (h.char_code, h.unmodified_char)).unwrap_or_else(|| resolve_key_chars(press, kc.mac_char));
            self.browser_host.send_msg(&HostMsg::Key {
                id,
                kind: "up".into(),
                key_code: kc.vk,
                native_key_code: kc.native,
                char_code,
                unmodified_char,
                mods,
            });
            return;
        }
        self.focus_browser_pane(pane, id);
        let (char_code, unmodified_char) = resolve_key_chars(press, kc.mac_char);
        self.browser_pointer.held_keys.insert(
            (pane, press.code),
            HeldBrowserKey { id, key_code: kc.vk, native_key_code: kc.native, char_code, unmodified_char },
        );
        self.browser_host.send_msg(&HostMsg::Key {
            id,
            kind: "down".into(),
            key_code: kc.vk,
            native_key_code: kc.native,
            char_code,
            unmodified_char,
            mods,
        });
        let plain = !press.dead && press.mods.ctrl.is_none() && press.mods.super_.is_none();
        if plain && !press.text.is_empty() {
            for ch in press.text.encode_utf16() {
                self.browser_host.send_msg(&HostMsg::Key {
                    id,
                    kind: "char".into(),
                    key_code: kc.vk,
                    native_key_code: kc.native,
                    char_code: u32::from(ch),
                    unmodified_char: if unmodified_char != 0 { unmodified_char } else { u32::from(ch) },
                    mods,
                });
            }
        }
    }

    fn browser_address_key(&mut self, pane: PaneId, press: &KeyPress) -> bool {
        if press.action == KeyAction::Release {
            return true;
        }
        self.app_keys.insert(press.code);
        match press.chord_key() {
            Some("enter") => self.workspace.browser_address_edit(pane, AddressEdit::Submit),
            Some("escape") => self.workspace.browser_address_edit(pane, AddressEdit::Cancel),
            Some("backspace") | Some("delete") => self.workspace.browser_address_edit(pane, AddressEdit::Backspace),
            _ => {
                let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
                if plain && !press.text.is_empty() {
                    self.workspace.browser_address_edit(pane, AddressEdit::Insert(press.text.clone()));
                }
            }
        }
        self.redraw();
        true
    }
}
