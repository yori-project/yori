//! Keyboard, shortcut, clipboard, and address-bar editing for embedded Browser panes.

use super::App;
use super::browser_input::pack_cef_modifiers;
use super::input::KeyPress;
use super::user_event::PasteTo;
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::state::AddressEdit;
use crate::model::keymap::Platform;
use crate::model::layout::PaneId;
use yori_vt::KeyAction;

const VK_TABLE: &[(&str, i32)] = &[
    ("backspace", 0x08),
    ("tab", 0x09),
    ("enter", 0x0D),
    ("escape", 0x1B),
    ("space", 0x20),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("end", 0x23),
    ("home", 0x24),
    ("left", 0x25),
    ("up", 0x26),
    ("right", 0x27),
    ("down", 0x28),
    ("delete", 0x2E),
    ("f1", 0x70),
    ("f2", 0x71),
    ("f3", 0x72),
    ("f4", 0x73),
    ("f5", 0x74),
    ("f6", 0x75),
    ("f7", 0x76),
    ("f8", 0x77),
    ("f9", 0x78),
    ("f10", 0x79),
    ("f11", 0x7A),
    ("f12", 0x7B),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
];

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
            return false;
        };
        if let Some(handled) = self.browser_shortcut_key(pane, press) {
            return handled;
        }
        if self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.editing_address) {
            return self.browser_address_key(pane, press);
        }
        let Some(id) = self.workspace.browsers.panes.get(&pane).map(|b| b.id.0) else { return false };
        self.send_browser_key_event(id, press);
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
        let primary = is_primary_shortcut(self.platform, press);
        let shift = press.mods.shift.is_some();
        if primary && let Some(handled) = self.try_browser_chord(pane, press, press.chord_key(), shift) {
            return Some(handled);
        }
        let chord = press.chord(self.platform)?;
        let bound = self.workspace.keymap.app_command(&chord)?;
        if bound == crate::model::commands::Command::Paste {
            if press.action == KeyAction::Press {
                self.app_keys.insert(press.code);
                self.trigger_browser_paste(pane);
            }
            return Some(true);
        }
        Some(false)
    }

    fn try_browser_chord(&mut self, pane: PaneId, press: &KeyPress, key: Option<&str>, shift: bool) -> Option<bool> {
        let editing = self.workspace.browsers.panes.get(&pane).is_some_and(|b| b.editing_address);
        let action = browser_chord_action(key?, shift, editing, self.platform)?;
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

    fn send_browser_key_event(&mut self, id: u64, press: &KeyPress) {
        let mods = cef_key_modifiers(press);
        let vk = key_to_vk(press);
        if press.action == KeyAction::Release {
            self.browser_host.send_msg(&HostMsg::Key { id, kind: "up".into(), key_code: vk, char_code: 0, mods });
            return;
        }
        self.browser_host.send_msg(&HostMsg::Key { id, kind: "down".into(), key_code: vk, char_code: 0, mods });
        let plain = !press.dead && press.mods.ctrl.is_none() && press.mods.super_.is_none();
        if plain && !press.text.is_empty() {
            for ch in press.text.encode_utf16() {
                self.browser_host.send_msg(&HostMsg::Key {
                    id,
                    kind: "char".into(),
                    key_code: ch as i32,
                    char_code: ch as u32,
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

fn cef_key_modifiers(press: &KeyPress) -> u32 {
    pack_cef_modifiers(
        press.mods.shift.is_some(),
        press.mods.ctrl.is_some(),
        press.mods.alt.is_some(),
        press.mods.super_.is_some(),
        None,
    )
}

fn key_to_vk(press: &KeyPress) -> i32 {
    let Some(k) = press.chord_key() else { return 0 };
    if let Some((_, vk)) = VK_TABLE.iter().find(|(name, _)| *name == k) {
        return *vk;
    }
    if k.len() == 1 { k.as_bytes()[0].to_ascii_uppercase() as i32 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
