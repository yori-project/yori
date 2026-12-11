//! Panes: split, stepped between, closed, zoomed, moved to a tab of their
//! own or a private session, found in, and their terminals ended or kept.

use super::super::super::commands::Command;
use super::super::super::layout::{Axis, PaneId, TabId};
use super::super::Workspace;
use super::super::private::PrivateSlot;
use super::super::tabs::TabSlot;

impl Workspace {
    /// What `command`, a pane's, does.
    pub(super) fn pane_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::SplitRight | Command::SplitDown => self.split(split_axis(command)),
            Command::NextPane | Command::PreviousPane => self.step_pane(pane_step(command)),
            Command::ClosePane => self.close_focused_pane(),
            Command::EndTerminal => self.ask_to_end(),
            Command::KeepTerminal => self.toggle_keep(),
            Command::ZoomPane => self.toggle_zoom(None),
            Command::PaneToTab => self.pane_to_tab_command(args),
            Command::PaneToPrivate => self.pane_to_private_command(args),
            Command::TerminalFind | Command::TerminalFindNext | Command::TerminalFindPrevious => {
                self.terminal_find_command(command, args)
            }
            _ => unreachable!("only a pane's commands reach `pane_command`"),
        }
    }

    fn close_focused_pane(&mut self) -> Result<(), String> {
        let pane = self.layout.focused().ok_or("there's no pane to close")?;
        self.close_pane(pane)
    }

    /// `pane.to-tab [pane] [before tab]`.
    fn pane_to_tab_command(&mut self, args: &[String]) -> Result<(), String> {
        let pane = self.pane_arg(args)?;
        let at = match args.get(1) {
            Some(t) => TabSlot::Before(TabId::parse(t).ok_or("there's no such tab")?),
            None => TabSlot::AfterItsTab,
        };
        self.pane_to_tab(pane, at).map(|_| ())
    }

    /// `pane.to-private [pane]`: asked of its machine, whose answer (or
    /// refusal) comes later.
    fn pane_to_private_command(&mut self, args: &[String]) -> Result<(), String> {
        let pane = self.pane_arg(args)?;
        self.move_to_private(pane, PrivateSlot::AfterItsGroup)
    }

    /// The pane a command's first argument names, else the focused one.
    fn pane_arg(&self, args: &[String]) -> Result<PaneId, String> {
        match args.first() {
            Some(p) => PaneId::parse(p).filter(|p| self.panes.contains_key(p)).ok_or("there's no such pane".into()),
            None => self.layout.focused().ok_or("there's no pane to move".into()),
        }
    }
}

/// Which way `pane.split-right` and `pane.split-down` split.
fn split_axis(command: Command) -> Axis {
    if command == Command::SplitRight { Axis::Right } else { Axis::Down }
}

/// Which way `pane.next` and `pane.previous` step.
fn pane_step(command: Command) -> isize {
    if command == Command::NextPane { 1 } else { -1 }
}
