//! Pure shortcut decoding for focused embedded Browser panes: browser tab,
//! navigation, address-bar, and page editing chords take priority over Yori's
//! global terminal bindings while a browser pane has focus.

use super::input::KeyPress;
use crate::model::keymap::Platform;

/// One decoded browser keyboard shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BrowserChord {
    NewTab,
    CloseTab,
    PrevTab,
    NextTab,
    TabIndex(usize),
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
    /// Whether holding the chord down should repeat the command.
    pub(super) fn repeats(self) -> bool {
        matches!(self, Self::PageEdit("undo" | "redo"))
    }
}

/// True when the platform's primary shortcut modifier (⌘ on macOS, Ctrl elsewhere)
/// is held without Alt or the opposite modifier.
pub(super) fn is_primary_shortcut(platform: Platform, press: &KeyPress) -> bool {
    match platform {
        Platform::Mac => press.mods.super_.is_some() && press.mods.ctrl.is_none() && press.mods.alt.is_none(),
        Platform::Other => press.mods.ctrl.is_some() && press.mods.super_.is_none() && press.mods.alt.is_none(),
    }
}

/// Decode a primary-modifier key chord for a focused browser pane.
pub(super) fn browser_chord_action(
    key: &str,
    shift: bool,
    editing: bool,
    supports_tabs: bool,
    platform: Platform,
) -> Option<BrowserChord> {
    if !shift && key == "l" {
        return Some(BrowserChord::FocusAddress);
    }
    if supports_tabs && let Some(tab) = tab_chord(key, shift) {
        return Some(tab);
    }
    if editing { address_chord(key, shift) } else { page_chord(key, shift, platform) }
}

const DIGIT_TABS: &[(&str, usize)] =
    &[("1", 0), ("2", 1), ("3", 2), ("4", 3), ("5", 4), ("6", 5), ("7", 6), ("8", 7), ("9", usize::MAX)];

fn tab_chord(key: &str, shift: bool) -> Option<BrowserChord> {
    if shift {
        return match key {
            "[" => Some(BrowserChord::PrevTab),
            "]" => Some(BrowserChord::NextTab),
            _ => None,
        };
    }
    if let Some(&(_, idx)) = DIGIT_TABS.iter().find(|&&(k, _)| k == key) {
        return Some(BrowserChord::TabIndex(idx));
    }
    match key {
        "t" => Some(BrowserChord::NewTab),
        "w" => Some(BrowserChord::CloseTab),
        _ => None,
    }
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
    if key == "r" {
        return Some(BrowserChord::Reload);
    }
    if shift {
        return None;
    }
    match key {
        "y" if platform != Platform::Mac => Some(BrowserChord::PageEdit("redo")),
        "[" => Some(BrowserChord::Back),
        "]" => Some(BrowserChord::Forward),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_shortcuts_route_tab_navigation_and_editing_commands() {
        assert_eq!(
            browser_chord_action("a", false, false, true, Platform::Mac),
            Some(BrowserChord::PageEdit("select_all"))
        );
        assert_eq!(browser_chord_action("c", false, false, true, Platform::Mac), Some(BrowserChord::PageEdit("copy")));
        assert_eq!(browser_chord_action("x", false, false, true, Platform::Mac), Some(BrowserChord::PageEdit("cut")));
        assert_eq!(browser_chord_action("v", false, false, true, Platform::Mac), Some(BrowserChord::PageEdit("paste")));
        assert_eq!(browser_chord_action("z", false, false, true, Platform::Mac), Some(BrowserChord::PageEdit("undo")));
        assert_eq!(browser_chord_action("z", true, false, true, Platform::Mac), Some(BrowserChord::PageEdit("redo")));
        assert_eq!(browser_chord_action("t", false, false, true, Platform::Mac), Some(BrowserChord::NewTab));
        assert_eq!(browser_chord_action("t", false, true, true, Platform::Mac), Some(BrowserChord::NewTab));
        assert_eq!(browser_chord_action("w", false, false, true, Platform::Mac), Some(BrowserChord::CloseTab));
        assert_eq!(browser_chord_action("[", true, false, true, Platform::Mac), Some(BrowserChord::PrevTab));
        assert_eq!(browser_chord_action("]", true, false, true, Platform::Mac), Some(BrowserChord::NextTab));
        assert_eq!(browser_chord_action("1", false, false, true, Platform::Mac), Some(BrowserChord::TabIndex(0)));
        assert_eq!(
            browser_chord_action("9", false, false, true, Platform::Mac),
            Some(BrowserChord::TabIndex(usize::MAX))
        );
        assert_eq!(browser_chord_action("t", false, false, false, Platform::Mac), None);

        assert_eq!(browser_chord_action("a", false, true, true, Platform::Mac), Some(BrowserChord::AddressSelectAll));
        assert_eq!(browser_chord_action("c", false, true, true, Platform::Mac), Some(BrowserChord::AddressCopy));
        assert_eq!(browser_chord_action("x", false, true, true, Platform::Mac), Some(BrowserChord::AddressCut));
        assert_eq!(browser_chord_action("v", false, true, true, Platform::Mac), Some(BrowserChord::AddressPaste));
        assert_eq!(browser_chord_action("l", false, false, true, Platform::Mac), Some(BrowserChord::FocusAddress));
        assert_eq!(browser_chord_action("r", true, false, true, Platform::Mac), Some(BrowserChord::Reload));
    }
}
