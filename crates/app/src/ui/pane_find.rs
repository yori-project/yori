//! The window's side of a terminal pane's find: the keys,
//! text and clicks of its field (while it is open on the focused pane
//! it takes the keys, and none reaches the program; find's own keys
//! select its words and step, and the app's other commands still run),
//! and each open find's output found again as it comes.

use super::terminal::find::FindHit;
use super::*;
use crate::model::find_keys::{FindPlace, find_command};
use crate::model::pane_find::Refind;

impl App {
    /// Find each open find's output again where it is due, every window
    /// drawing what changed; when the next is due, if one waits.
    pub(super) fn find_turn(&mut self, now: Instant) -> Option<Instant> {
        let mut looked = false;
        let mut due: Option<Instant> = None;
        for pane in self.workspace.panes.values_mut() {
            match pane.refind_if_due(now) {
                Refind::Idle => {}
                Refind::Looked => looked = true,
                Refind::Due(at) => due = Some(due.map_or(at, |d| d.min(at))),
            }
        }
        if looked {
            self.redraw_all();
        }
        due
    }

    /// A key while the focused pane's find field is open: whether the
    /// field took it.
    pub(super) fn find_key(&mut self, press: &KeyPress) -> bool {
        let Some(pane) = self.workspace.finding_in() else { return false };
        if press.action == KeyAction::Release {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        match bound.and_then(|c| find_command(c, Some(FindPlace::Terminal { finding: true }))) {
            Some(Command::Paste) => {
                let _ = self.paste_into_field();
            }
            Some(command @ (Command::TerminalFind | Command::TerminalFindNext | Command::TerminalFindPrevious)) => {
                let _ = self.workspace.run(command, &[]);
            }
            Some(_) => return false,
            None => self.find_field_key(pane, press),
        }
        self.app_keys.insert(press.code);
        self.redraw();
        true
    }

    /// What an input method commits while the focused pane's find field
    /// is open goes into it; what it composes isn't shown. Whether the
    /// field took it.
    pub(super) fn find_ime(&mut self, event: &ImeEvent) -> bool {
        let Some(pane) = self.workspace.finding_in() else { return false };
        if let ImeEvent::Commit(text) = event {
            self.type_in_find(pane, text);
        }
        true
    }

    /// Type `text` into `pane`'s find field.
    pub(super) fn type_in_find(&mut self, pane: PaneId, text: &str) {
        if let Some(p) = self.workspace.panes.get_mut(&pane) {
            p.type_in_find(text, Instant::now());
        }
    }

    /// A click on `pane`'s find field: its pane takes the focus, and a
    /// button does what it says.
    pub(super) fn find_click(&mut self, pane: PaneId, hit: FindHit) {
        self.workspace.focus(pane);
        self.redraw();
        let now = Instant::now();
        let Some(p) = self.workspace.panes.get_mut(&pane) else { return };
        match hit {
            FindHit::Field => {}
            FindHit::Case => p.toggle_find_case(now),
            FindHit::Regex => p.toggle_find_regex(now),
            FindHit::Previous => p.step_find(-1),
            FindHit::Next => p.step_find(1),
            FindHit::Close => p.close_find(),
        }
    }

    /// A key that isn't a command, in `pane`'s find field: Escape closes
    /// it, Enter goes to the next match and Shift+Enter the previous,
    /// Backspace erases, and text is typed.
    fn find_field_key(&mut self, pane: PaneId, press: &KeyPress) {
        let now = Instant::now();
        let Some(p) = self.workspace.panes.get_mut(&pane) else { return };
        match press.chord_key() {
            Some("escape") => p.close_find(),
            Some("enter") => p.step_find(if press.mods.shift.is_some() { -1 } else { 1 }),
            Some("backspace") => p.erase_in_find(now),
            _ if press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead => {
                p.type_in_find(&press.text, now);
            }
            _ => {}
        }
    }
}
