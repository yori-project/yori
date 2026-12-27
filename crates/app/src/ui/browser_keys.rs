//! Keyboard, shortcut, clipboard, and address-bar editing for embedded Browser panes.

use super::App;
use super::browser_input::{HeldBrowserKey, pack_cef_modifiers};
use super::browser_keycodes::{
    EVENTFLAG_CAPS_LOCK_ON, EVENTFLAG_IS_REPEAT, EVENTFLAG_NUM_LOCK_ON, lookup as lookup_keycodes,
};
use super::input::KeyPress;
use super::user_event::PasteTo;
use crate::model::browser::BrowserMode;
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::state::AddressEdit;
use crate::model::keymap::Platform;
use crate::model::layout::PaneId;
use yori_vt::KeyAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrowserChord {
    FocusAddress,
    Reload,
    Back,
    Forward,
    PageEdit(&'static str),
    AddressSelectAll,
    AddressCopy,
    AddressCut,
    AddressPaste,
    AddressClear,
}

impl BrowserChord {
    fn repeats(self) -> bool {
        matches!(self, Self::PageEdit("undo" | "redo"))
    }
}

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
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.editing_address) {
            self.release_browser_inputs();
            return self.browser_address_key(pane, press);
        }
        let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.id.0) else { return false };
        self.send_browser_key_event(pane, id, press);
        true
    }

    /// Paste text into either the Browser address bar or the active web page.
    pub(super) fn paste_into_browser(&mut self, pane: PaneId, text: String) {
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.editing_address) {
            self.workspace.browser_address_edit(pane, AddressEdit::Insert(text));
            self.redraw();
            return;
        }
        if let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.id.0) {
            self.browser_host.send_msg(&HostMsg::ImeCommit { id, text });
        }
    }

    fn browser_shortcut_key(&mut self, pane: PaneId, press: &KeyPress) -> Option<bool> {
        let is_remote = self.is_remote_desktop_pane(pane);
        if is_primary_shortcut(self.platform, press)
            && let Some(handled) = self.try_browser_chord(pane, press, press.chord_key(), press.mods.shift.is_some())
        {
            return Some(handled);
        }
        let bound = self.workspace.keymap.app_command(&press.chord(self.platform)?)?;
        self.handle_browser_app_command(pane, press, bound, is_remote)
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
        let action = browser_chord_action(key?, shift, b.editing_address, self.platform)?;
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return Some(true);
        }
        self.app_keys.insert(press.code);
        if press.action == KeyAction::Press || action.repeats() {
            self.run_browser_chord(pane, action);
        }
        Some(true)
    }

    fn run_browser_chord(&mut self, pane: PaneId, action: BrowserChord) {
        let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.id.0) else { return };
        match action {
            BrowserChord::FocusAddress => self.edit_browser_address(pane, AddressEdit::Focus),
            BrowserChord::Reload => self.browser_host.send_msg(&HostMsg::Reload { id }),
            BrowserChord::Back => self.browser_host.send_msg(&HostMsg::Back { id }),
            BrowserChord::Forward => self.browser_host.send_msg(&HostMsg::Forward { id }),
            BrowserChord::PageEdit(cmd) => self.browser_host.send_msg(&HostMsg::Edit { id, command: cmd.into() }),
            other => self.run_address_chord(pane, other),
        }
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
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.editing_address) {
            let _ = self.start_clipboard_read(PasteTo::Browser(pane));
        } else if let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.id.0) {
            self.browser_host.send_msg(&HostMsg::Edit { id, command: "paste".into() });
        }
    }

    fn copy_browser_address(&self, pane: PaneId) {
        let Some(text) = self.workspace.browsers.panes.get(&pane).map(|b| b.address.as_str()) else { return };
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

fn is_primary_shortcut(platform: Platform, press: &KeyPress) -> bool {
    match platform {
        Platform::Mac => press.mods.super_.is_some() && press.mods.ctrl.is_none() && press.mods.alt.is_none(),
        Platform::Other => press.mods.ctrl.is_some() && press.mods.super_.is_none() && press.mods.alt.is_none(),
    }
}

fn browser_chord_action(key: &str, shift: bool, editing: bool, platform: Platform) -> Option<BrowserChord> {
    if !shift && key == "l" {
        return Some(BrowserChord::FocusAddress);
    }
    if editing { address_chord(key, shift) } else { page_chord(key, shift, platform) }
}

fn address_chord(key: &str, shift: bool) -> Option<BrowserChord> {
    if shift {
        return None;
    }
    match key {
        "a" => Some(BrowserChord::AddressSelectAll),
        "c" => Some(BrowserChord::AddressCopy),
        "x" => Some(BrowserChord::AddressCut),
        "v" => Some(BrowserChord::AddressPaste),
        "backspace" => Some(BrowserChord::AddressClear),
        _ => None,
    }
}

const PAGE_EDIT_CHORDS: &[(&str, bool, &str)] = &[
    ("a", false, "select_all"),
    ("c", false, "copy"),
    ("x", false, "cut"),
    ("v", false, "paste"),
    ("z", false, "undo"),
    ("z", true, "redo"),
];

fn page_chord(key: &str, shift: bool, platform: Platform) -> Option<BrowserChord> {
    if let Some(&(_, _, cmd)) = PAGE_EDIT_CHORDS.iter().find(|&&(k, s, _)| k == key && s == shift) {
        return Some(BrowserChord::PageEdit(cmd));
    }
    if shift {
        return None;
    }
    match key {
        "y" if platform != Platform::Mac => Some(BrowserChord::PageEdit("redo")),
        "r" => Some(BrowserChord::Reload),
        "[" => Some(BrowserChord::Back),
        "]" => Some(BrowserChord::Forward),
        _ => None,
    }
}

/// Compute CEF `(character, unmodified_character)` for a key event.
///
/// Per `cef_types.h`, `unmodified_character` keeps Shift applied while ignoring
/// Ctrl/Alt/Super, and falls back to macOS Cocoa function character codes so
/// non-printing keys are never reclassified as `NSEventTypeFlagsChanged`.
fn resolve_key_chars(press: &KeyPress, mac_char: u32) -> (u32, u32) {
    let text_unit = press.text.encode_utf16().next().map(u32::from);
    let unshifted = press.unshifted.map(|c| c as u32).unwrap_or(0);
    let shift_only_text =
        press.mods.ctrl.is_none() && press.mods.alt.is_none() && press.mods.super_.is_none() && text_unit.is_some();
    let unmodified = if shift_only_text {
        text_unit.unwrap_or(0)
    } else if unshifted != 0 {
        unshifted
    } else {
        mac_char
    };
    let primary = text_unit.unwrap_or(unmodified);
    (primary, unmodified)
}

fn cef_key_modifiers(press: &KeyPress) -> u32 {
    let mut locks = 0u32;
    if press.mods.caps_lock {
        locks |= EVENTFLAG_CAPS_LOCK_ON;
    }
    if press.mods.num_lock {
        locks |= EVENTFLAG_NUM_LOCK_ON;
    }
    pack_cef_modifiers(
        press.mods.shift.is_some(),
        press.mods.ctrl.is_some(),
        press.mods.alt.is_some(),
        press.mods.super_.is_some(),
        locks,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_vt::{Key, Mods};

    #[test]
    fn browser_shortcuts_route_editing_commands_for_page_and_address_bar() {
        assert_eq!(browser_chord_action("a", false, false, Platform::Mac), Some(BrowserChord::PageEdit("select_all")));
        assert_eq!(browser_chord_action("c", false, false, Platform::Mac), Some(BrowserChord::PageEdit("copy")));
        assert_eq!(browser_chord_action("x", false, false, Platform::Mac), Some(BrowserChord::PageEdit("cut")));
        assert_eq!(browser_chord_action("v", false, false, Platform::Mac), Some(BrowserChord::PageEdit("paste")));
        assert_eq!(browser_chord_action("z", false, false, Platform::Mac), Some(BrowserChord::PageEdit("undo")));
        assert_eq!(browser_chord_action("z", true, false, Platform::Mac), Some(BrowserChord::PageEdit("redo")));
        assert_eq!(browser_chord_action("t", false, false, Platform::Mac), None);

        assert_eq!(browser_chord_action("a", false, true, Platform::Mac), Some(BrowserChord::AddressSelectAll));
        assert_eq!(browser_chord_action("c", false, true, Platform::Mac), Some(BrowserChord::AddressCopy));
        assert_eq!(browser_chord_action("x", false, true, Platform::Mac), Some(BrowserChord::AddressCut));
        assert_eq!(browser_chord_action("v", false, true, Platform::Mac), Some(BrowserChord::AddressPaste));
        assert_eq!(browser_chord_action("l", false, false, Platform::Mac), Some(BrowserChord::FocusAddress));
    }

    #[test]
    fn resolve_key_chars_preserves_shift_and_mac_function_keys() {
        let shifted = KeyPress {
            code: Key::A,
            text: "A".into(),
            unshifted: Some('a'),
            mods: Mods::SHIFT,
            action: KeyAction::Press,
            dead: false,
        };
        assert_eq!(resolve_key_chars(&shifted, 0), (u32::from('A'), u32::from('A')));

        let arrow = KeyPress {
            code: Key::ArrowUp,
            text: String::new(),
            unshifted: None,
            mods: Mods::NONE,
            action: KeyAction::Press,
            dead: false,
        };
        let kc = lookup_keycodes(Key::ArrowUp, Platform::Mac);
        assert_eq!(resolve_key_chars(&arrow, kc.mac_char), (0xF700, 0xF700));
    }

    #[test]
    fn cef_key_modifiers_forward_caps_and_num_lock() {
        let press = KeyPress {
            code: Key::A,
            text: "A".into(),
            unshifted: Some('a'),
            mods: Mods { caps_lock: true, num_lock: true, ..Mods::NONE },
            action: KeyAction::Press,
            dead: false,
        };
        let bits = cef_key_modifiers(&press);
        assert_ne!(bits & EVENTFLAG_CAPS_LOCK_ON, 0);
        assert_ne!(bits & EVENTFLAG_NUM_LOCK_ON, 0);
    }
}
