//! The window's keys and wheel in a worktrees tab: what
//! the OS's events do there, handed to the model.

use super::super::App;
use super::super::input::KeyPress;
use super::super::scene::Target;
use crate::model::commands::Command;
use crate::model::worktrees::{Hit, batch::Action};
use yori_vt::KeyAction;

impl App {
    /// A key pressed while a worktrees tab has the focus, unless it is one
    /// of the app's own chords: the tab takes it (↑ ↓ move between
    /// worktrees, Enter shows one, Delete opens Clean up; in its dialog,
    /// Enter and Escape answer it), and nothing reaches a program. Whether
    /// it was the tab's.
    pub(in super::super) fn worktrees_took_key(&mut self, press: &KeyPress) -> bool {
        let w = &self.workspace;
        let focused = w.layout.focused().is_some_and(|p| w.worktrees.views.contains_key(&p));
        let bound = || press.chord(self.platform).and_then(|c| w.keymap.app_command(&c)).is_some();
        if press.action == KeyAction::Release || w.win().switcher.is_some() || !focused || bound() {
            return false;
        }
        self.app_keys.insert(press.code);
        self.workspace.worktrees_key(press.chord_key());
        self.redraw();
        true
    }

    /// A click on `target`, something of a worktrees tab or the worktrees
    /// icon on a machine's row, which opens its tab.
    pub(in super::super) fn worktrees_pressed(&mut self, target: Target) {
        match target {
            Target::Worktrees(pane, hit) => self.workspace.worktrees_click(pane, hit),
            Target::MachineWorktrees(machine) => {
                let _ = self.run_command(Command::OpenWorktrees, &[machine.to_string()]);
            }
            _ => {}
        }
    }

    /// The wheel at `at` by `rows`: over a worktrees tab's list, its tree
    /// or an unchanged file's text, that scrolls (its diff scrolls as a
    /// changes view's); over Clean up's dialog, nothing under it does.
    /// Whether the wheel was the tab's.
    pub(in super::super) fn scrolled_worktrees_at(&mut self, at: (f32, f32), rows: isize) -> bool {
        let under = self.ui().scene.hits.iter().rev().filter(|h| h.rect.contains(at.0, at.1));
        let over = under.into_iter().find_map(|h| match &h.target {
            Target::Worktrees(
                pane,
                over @ (Hit::Batch(Action::Scroll) | Hit::List | Hit::Tree | Hit::Text | Hit::Diff(_)),
            ) => Some(Some((*pane, over.clone()))),
            Target::Worktrees(_, Hit::Cancel | Hit::Dialog) => Some(None),
            _ => None,
        });
        let Some(scrolls) = over else { return false };
        if let Some((pane, over)) = scrolls
            && self.workspace.scroll_worktrees(pane, rows, over)
        {
            self.redraw();
        }
        true
    }
}
