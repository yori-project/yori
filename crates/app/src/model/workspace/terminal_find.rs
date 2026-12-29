//! Find in a terminal pane: its commands on the
//! focused pane, and which place find's keys go to.

use super::Workspace;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::commands::Command;
use crate::model::find_keys::{FindPlace, find_command};
use crate::model::layout::PaneId;
use crate::model::pane::Pane;
use std::time::Instant;

impl Workspace {
    /// `terminal.find [text]` (open, its words selected; with text, find
    /// that), `terminal.find-next` and `terminal.find-previous`, on the
    /// focused terminal pane.
    pub(super) fn terminal_find_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        let pane = self.keyboard_pane().and_then(|p| self.panes.get_mut(&p));
        let pane = pane.ok_or(refusals::no_terminal())?;
        let now = Instant::now();
        match command {
            Command::TerminalFind => {
                pane.open_find(now);
                if !args.is_empty() {
                    pane.type_in_find(&args.join(" "), now);
                }
                Ok(())
            }
            Command::TerminalFindNext | Command::TerminalFindPrevious => {
                if !pane.find.is_open() {
                    return Err(refusals::find_not_open().into());
                }
                pane.step_find(if command == Command::TerminalFindNext { 1 } else { -1 });
                Ok(())
            }
            _ => Err(refusals::not_here(Theirs::code(command.id())).into()),
        }
    }

    /// The command a key bound to `bound` runs here: a find key finds in
    /// what has the focus, else nothing (`find_keys`); in a file editor,
    /// `Share` (⌘S) saves and `SplitRight`/`SplitDown` (⌘D) pass through
    /// to multi-cursor selection.
    pub fn command_here(&self, bound: Command) -> Option<Command> {
        if self.shown_viewer().is_some() {
            match bound {
                Command::Share => return Some(Command::ViewerSave),
                Command::SplitRight | Command::SplitDown => return None,
                _ => {}
            }
        }
        let place = if self.finds_here() {
            Some(FindPlace::Viewer)
        } else {
            self.focused_pane().map(|p| FindPlace::Terminal { finding: p.find.is_open() })
        };
        find_command(bound, place)
    }

    /// The focused terminal pane while its find field is open: the field
    /// takes the keys.
    pub fn finding_in(&self) -> Option<PaneId> {
        self.keyboard_pane().filter(|pane| self.panes.get(pane).is_some_and(|p| p.find.is_open()))
    }

    fn focused_pane(&self) -> Option<&Pane> {
        self.keyboard_pane().and_then(|p| self.panes.get(&p))
    }
}
