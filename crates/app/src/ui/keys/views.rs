//! Keys a focused view of the window's own takes, besides its app chords:
//! a history tab, a worktrees tab (its keys are its own), the branch
//! switcher and a changes view; and Escape while the voice reads. None
//! reaches a program.

use super::super::App;
use super::super::input::KeyPress;
use crate::model::commands::Command;
use yori_vt::KeyAction;

impl App {
    /// `press`, if a focused view, or the voice, took it.
    pub(super) fn view_took_key(&mut self, press: &KeyPress) -> bool {
        self.browser_took_key(press)
            || self.history_took_key(press)
            || self.worktrees_took_key(press)
            || self.git_view_took_key(press)
            || self.echo_took_key(press)
    }

    /// A focused history tab: the arrows, the page keys, Home and End
    /// scroll it; nothing reaches a program.
    fn history_took_key(&mut self, press: &KeyPress) -> bool {
        if press.action == KeyAction::Release || self.workspace.win().switcher.is_some() {
            return false;
        }
        let Some(pane) = self.workspace.layout.focused().filter(|p| self.workspace.history.contains_key(p)) else {
            return false;
        };
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if bound.is_some() {
            return false;
        }
        self.app_keys.insert(press.code);
        let most = self.ui().scene.history_most.iter().find(|(p, _)| *p == pane).map_or(0, |(_, m)| *m);
        if self.workspace.history_key(press.chord_key(), most) {
            self.redraw();
        }
        true
    }

    /// The branch switcher, and a focused changes view: their keys never
    /// reach a program; the app's own chords still run, closing the
    /// switcher.
    fn git_view_took_key(&mut self, press: &KeyPress) -> bool {
        let focused_changes = self.workspace.layout.focused().is_some_and(|p| self.workspace.changes.contains_key(&p));
        if press.action == KeyAction::Release || (self.workspace.win().switcher.is_none() && !focused_changes) {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        // A paste goes into the switcher's filter, or the commit
        // message being written, never the terminal behind.
        if bound == Some(Command::Paste) && self.workspace.git_field_open() {
            self.app_keys.insert(press.code);
            if let Err(why) = self.paste_into_field() {
                self.workspace.say(why);
            }
            self.redraw();
            return true;
        }
        if bound.is_some() {
            self.workspace.win_mut().switcher = None;
            return false;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
        let text = if plain { press.text.clone() } else { String::new() };
        if self.workspace.win().switcher.is_some() {
            self.switcher_key(press.chord_key(), &text);
        } else {
            self.workspace.view_key(press.chord_key(), &text);
        }
        true
    }

    /// While the voice reads, Escape stops it and reaches no program,
    /// whichever pane has the focus; anything open over the panes has
    /// taken its Escape before. Once it is silent Escape is the program's
    /// again.
    fn echo_took_key(&mut self, press: &KeyPress) -> bool {
        let took = press.action == KeyAction::Press
            && press.chord_key() == Some("escape")
            && press.chord(self.platform).is_none_or(|c| !(c.cmd || c.ctrl || c.alt || c.shift))
            && self.workspace.stop_echo();
        if took {
            self.app_keys.insert(press.code);
            self.redraw();
        }
        took
    }
}
