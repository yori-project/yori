//! Find in a terminal pane and its input box: their commands on the
//! focused pane, and which place find's keys go to.

use super::Workspace;
use crate::model::commands::Command;
use crate::model::find_keys::{FindPlace, find_command};
use crate::model::layout::PaneId;
use crate::model::pane::Pane;
use std::time::Instant;

impl Workspace {
    /// `terminal.find [text]` (open, its words selected; with text, find
    /// that), `terminal.find-next` and `terminal.find-previous`, and
    /// `terminal.input-box` (open the input box, or close it), on the
    /// focused terminal pane.
    pub(super) fn terminal_pane_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        let pane = self.layout.focused().and_then(|p| self.panes.get_mut(&p));
        let pane = pane.ok_or("no terminal pane is focused: find and the input box work in one")?;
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
                    return Err("find isn't open on this pane".into());
                }
                pane.step_find(if command == Command::TerminalFindNext { 1 } else { -1 });
                Ok(())
            }
            Command::TerminalInputBox => {
                pane.input_box.toggle();
                Ok(())
            }
            _ => Err(format!("`{}` isn't a terminal pane's command", command.id())),
        }
    }

    /// The command a key bound to `bound` runs here: a find key finds in
    /// what has the focus, else nothing (`find_keys`); any other is itself.
    pub fn command_here(&self, bound: Command) -> Option<Command> {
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
        self.focused_pane().filter(|p| p.find.is_open()).map(|p| p.id)
    }

    /// The focused terminal pane while its input box is open: the box
    /// takes text and the keys that edit it.
    pub fn input_box_in(&self) -> Option<PaneId> {
        self.focused_pane().filter(|p| p.input_box.is_open()).map(|p| p.id)
    }

    fn focused_pane(&self) -> Option<&Pane> {
        self.layout.focused().and_then(|p| self.panes.get(&p))
    }
}
