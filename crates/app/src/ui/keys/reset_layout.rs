//! Ctrl+Alt+Shift+Escape, which gets a person back to Yori's own layout from
//! any other, whatever is open over the window or has the keyboard in it.

use crate::ui::App;
use crate::ui::input::KeyPress;
use yori_vt::{Key, KeyAction};

impl App {
    /// `press`, if it is the reset key, or one held since it was. By the
    /// key's place, so that no keyboard layout changes it.
    pub(super) fn reset_took_key(&mut self, press: &KeyPress) -> bool {
        if press.code != Key::Escape {
            return false;
        }
        if press.action != KeyAction::Press {
            let held = self.reset_key_held;
            self.reset_key_held &= press.action != KeyAction::Release;
            return held;
        }
        self.reset_key_held = is_reset(press);
        if self.reset_key_held {
            self.end_composition();
            self.workspace.reset_layout();
            self.redraw();
        }
        self.reset_key_held
    }

    /// What an input method composes in the focused pane goes unsent, and the
    /// input method forgets it.
    pub(in crate::ui) fn end_composition(&mut self) {
        let pane = self.workspace.keyboard_pane();
        let composed = pane.and_then(|pane| self.workspace.panes.get_mut(&pane)?.marked.take());
        if composed.is_some() {
            self.reset_ime();
        }
    }
}

fn is_reset(press: &KeyPress) -> bool {
    let mods = &press.mods;
    mods.ctrl.is_some() && mods.alt.is_some() && mods.shift.is_some() && mods.super_.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::keymap::Platform;
    use crate::ui::input::from_json;
    use serde_json::json;

    fn is_the_reset(key: &str) -> bool {
        is_reset(&from_json(&json!({ "type": "key", "key": key }), Platform::Other).unwrap()[0])
    }

    #[test]
    fn all_three_modifiers_and_no_other_make_it() {
        assert!(is_the_reset("cmd-alt-escape"), "cmd is Ctrl+Shift there");
        assert!(!is_the_reset("cmd-escape") && !is_the_reset("alt-shift-escape") && !is_the_reset("escape"));
        let mut press = from_json(&json!({ "type": "key", "key": "cmd-alt-escape" }), Platform::Other).unwrap();
        press[0].mods.super_ = press[0].mods.ctrl;
        assert!(!is_reset(&press[0]));
    }
}
