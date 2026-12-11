//! Tabs and sessions: a new one, one shown, stepped to or opened.

use super::super::super::commands::Command;
use super::super::super::run::Run;
use super::super::Workspace;

impl Workspace {
    /// What `command`, a tab's or a session's, does.
    pub(super) fn tab_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::NewTab => self.new_tab_in_session(Run::Shell),
            Command::NewSession => self.new_session(Run::Shell),
            Command::SelectTab(n) => self.select_tab(n),
            Command::NextTab => {
                self.step_tab(1);
                Ok(())
            }
            Command::PreviousTab => {
                self.step_tab(-1);
                Ok(())
            }
            Command::NextSession => self.step_group(1),
            Command::PreviousSession => self.step_group(-1),
            Command::OpenSession => self.open_session_command(args),
            _ => unreachable!("only a tab's or a session's commands reach `tab_command`"),
        }
    }

    /// Show tab `n` (from 1) of this window.
    fn select_tab(&mut self, n: u8) -> Result<(), String> {
        if !self.layout.show_index(usize::from(n.saturating_sub(1))) {
            return Err(format!("there's no tab {n}"));
        }
        self.relayout();
        self.layout_changed = true;
        Ok(())
    }

    /// Show the tab `by` from the one shown, wrapping.
    fn step_tab(&mut self, by: isize) {
        self.layout.step_tab(by);
        self.relayout();
        self.layout_changed = true;
    }

    /// `session.open <id> [machine]`.
    fn open_session_command(&mut self, args: &[String]) -> Result<(), String> {
        match args {
            [id] => self.open_session(id, None),
            [id, machine, ..] => {
                let machine = self.machines.find(machine)?.id.clone();
                self.open_session(id, Some(&machine))
            }
            [] => Err("which session? `session.open` needs its id (and its machine, if not this one)".into()),
        }
    }
}
