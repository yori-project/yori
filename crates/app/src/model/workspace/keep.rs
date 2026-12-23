//! Keeping a terminal: the focused pane's terminal kept or no
//! longer kept, and what the command is called meanwhile.

use super::super::commands::Command;
use super::super::machines::MachineId;
use super::super::pane::Status;
use super::Workspace;
use super::effect::Effect;
use crate::language::messages::refusals;
use crate::language::{Said, messages};
use yori_client::TerminalId;

impl Workspace {
    /// Keeping a terminal (or no longer keeping it) finished, or why it
    /// didn't: the daemon's words.
    pub fn on_kept(&mut self, keep: bool, result: Result<(), String>) {
        if let Err(why) = result {
            let what = if keep { "keep" } else { "stop keeping" };
            self.say(format!("couldn't {what} the terminal: {why}"));
        }
    }

    /// The focused pane's terminal, its machine, and whether it is kept,
    /// as its machine lists it.
    pub(in super::super) fn focused_keep(&self) -> Option<(MachineId, TerminalId, bool)> {
        let pane = self.layout.focused().and_then(|p| self.panes.get(&p))?;
        let terminal = pane.terminal.clone()?;
        let kept = self.listed(&pane.machine, &terminal)?.keep;
        Some((pane.machine.clone(), terminal, kept))
    }

    /// What Jump anywhere calls `command`: "Keep terminal" says what it
    /// will do.
    pub(super) fn command_title(&self, command: Command) -> Said {
        match command {
            Command::KeepTerminal if self.focused_keep().is_some_and(|(_, _, kept)| kept) => {
                messages::commands::dont_keep_terminal().into()
            }
            _ => command.title(),
        }
    }

    /// `terminal.keep`: the focused pane's terminal kept, or
    /// no longer; the daemon decides who may.
    pub(super) fn toggle_keep(&mut self) -> Result<(), Said> {
        let (machine, terminal, kept) = self.keep_check()?;
        self.effects.push(Effect::KeepTerminal { machine, terminal, keep: !kept });
        Ok(())
    }

    /// The focused pane's terminal, its machine and whether it is kept, or
    /// why there's nothing to keep there.
    pub(in super::super) fn keep_check(&self) -> Result<(MachineId, TerminalId, bool), Said> {
        let Some(pane) = self.layout.focused().and_then(|p| self.panes.get(&p)) else {
            return Err(refusals::no_terminal().into());
        };
        if pane.terminal.is_none() {
            return Err(refusals::no_terminal().into());
        }
        match pane.status {
            Status::Live | Status::Unreachable | Status::Attaching | Status::Reconnecting => {}
            _ => return Err(refusals::already_ended().into()),
        }
        self.focused_keep().ok_or_else(|| refusals::not_listed_yet().into())
    }
}
