//! The window's side of a terminal pane's input box (gate M5r): the keys,
//! paste and input method's text it takes while open on the focused pane,
//! and its send, the text and an Enter in the program's modes as one
//! input. Keys the box doesn't take go on to the program as before; find's
//! field, open on the same pane, has the keys first.

use super::input::KeyPress;
use super::*;
use crate::model::input_box::{BoxKey, BoxPress, LineKey, Stroke};
use yori_vt::{Key, Mods};

impl App {
    /// A key while the focused pane's find field, else its input box, is
    /// open: whether one of them took it.
    pub(super) fn pane_field_key(&mut self, press: &KeyPress) -> bool {
        self.find_key(press) || self.input_box_key(press)
    }

    /// An input method's event while the focused pane's find field, else
    /// its input box, is open: whether one of them took it.
    pub(super) fn pane_field_ime(&mut self, event: &ImeEvent) -> bool {
        self.find_ime(event) || self.input_box_ime(event)
    }

    /// A key while the focused pane's input box is open: whether the box
    /// took it. The app's own keys still run; a paste goes into the box.
    fn input_box_key(&mut self, press: &KeyPress) -> bool {
        let Some(pane) = self.workspace.input_box_in() else { return false };
        let stroke = match press.action {
            KeyAction::Release => return false,
            KeyAction::Press => Stroke::Press,
            KeyAction::Repeat => Stroke::Repeat { taken: self.app_keys.contains(&press.code) },
        };
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.command(&c));
        let took = match bound {
            Some(command) => self.input_box_command(pane, command),
            None => self.input_box_edit(pane, press, stroke),
        };
        if took {
            self.app_keys.insert(press.code);
            self.redraw();
        }
        took
    }

    /// A key bound to `command` with `pane`'s box open: a paste goes into
    /// the box, and the line keys edit it while it holds text; every other
    /// command runs as anywhere. Whether the box took it.
    fn input_box_command(&mut self, pane: PaneId, command: Command) -> bool {
        let line = match command {
            Command::Paste => {
                if let Err(why) = self.paste() {
                    self.workspace.say(why);
                }
                return true;
            }
            Command::LineStart => LineKey::Start,
            Command::LineEnd => LineKey::End,
            Command::DeleteToLineStart => LineKey::DeleteToStart,
            _ => return false,
        };
        self.workspace.panes.get_mut(&pane).is_some_and(|p| p.input_box.line_key(line))
    }

    /// A key that runs no command, in `pane`'s box: typed, edited, sent,
    /// or the program's. Whether the box took it.
    fn input_box_edit(&mut self, pane: PaneId, press: &KeyPress, stroke: Stroke) -> bool {
        let consumed = press.consumed(self.platform, self.settings.option_as_alt);
        let alt = press.mods.alt.is_some() && consumed.alt.is_none();
        let modified = press.mods.ctrl.is_some() || press.mods.super_.is_some() || alt;
        let shift = press.mods.shift.is_some();
        let boxed = BoxPress { key: press.chord_key(), text: &press.text, shift, modified, dead: press.dead, stroke };
        let Some(p) = self.workspace.panes.get_mut(&pane) else { return false };
        match p.input_box.key(boxed) {
            BoxKey::Program => false,
            BoxKey::Took => true,
            BoxKey::Send => {
                self.send_input_box(pane);
                true
            }
        }
    }

    /// Send what `pane`'s box holds, with an Enter as its program takes one.
    fn send_input_box(&mut self, pane: PaneId) {
        let enter = KeyPress {
            code: Key::Enter,
            text: "\r".into(),
            unshifted: None,
            mods: Mods::NONE,
            action: KeyAction::Press,
            dead: false,
        };
        let enter = self.encode_key(pane, &enter);
        if let Some(pane) = self.workspace.send_input_box(&enter) {
            self.sent_input(pane, Instant::now());
        }
    }

    /// What an input method commits while the focused pane's input box is
    /// open goes into it; what it composes isn't shown, as in find's field.
    /// Whether the box took it.
    fn input_box_ime(&mut self, event: &ImeEvent) -> bool {
        let Some(pane) = self.workspace.input_box_in() else { return false };
        if let ImeEvent::Commit(text) = event {
            self.type_in_input_box(pane, text);
        }
        true
    }

    /// Type `text` into `pane`'s input box: a text too long for it is left
    /// out whole, and said.
    pub(super) fn type_in_input_box(&mut self, pane: PaneId, text: &str) {
        let Some(p) = self.workspace.panes.get_mut(&pane) else { return };
        if !p.input_box.type_text(text) {
            self.workspace.say("that's too long for the input box: nothing was put in".to_string());
        }
        self.redraw();
    }
}
