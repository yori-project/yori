//! Pressing a quick action: it is found again where it was pressed, asked
//! again whether it can run, and run, or refused with why.

use super::super::Workspace;
use super::spot::{PressedAt, Spot};
use crate::model::catalog;
use crate::model::commands::Command;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Agent, Builtin, Does, Panel, Placed, REPOSITORIES};
use crate::model::run::Run;
use std::path::PathBuf;
use yori_client::{PinEdit, PinItem};

impl Workspace {
    /// Run `placed` as pressed at `at`. A path it copies is left in
    /// `copy_out` for the window.
    pub fn run_quick_action(&mut self, placed: &Placed, at: &PressedAt) -> Result<(), String> {
        let gone = "that quick action isn't here any more";
        let spot = self.spot(at).ok_or(gone)?;
        let button = self.button_at(placed, &spot).ok_or(gone)?;
        if let Some(dimmed) = button.dimmed {
            return Err(dimmed.why);
        }
        match button.does {
            Does::Snippet { id, .. } => self.open_snippet_terminal(&id, &spot),
            Does::Agent { agent, .. } => self.start_quick_agent(&agent, &spot),
            Does::Panel(panel) => self.open_panel(panel, &spot),
            Does::Extension(repository) => self.run(Command::Extensions, &[format!("{REPOSITORIES}{repository}")]),
            Does::Builtin(builtin) => self.run_builtin(builtin, &spot),
        }
    }

    /// Open a terminal at `spot` that runs `run`: a row's in its folder, else
    /// a tab in the focused pane's session.
    fn open_quick_terminal(&mut self, spot: &Spot, run: Run) -> Result<(), String> {
        match &spot.row {
            Some(row) => self.new_tab_running_in(&spot.machine, &row.folder.clone()?, run),
            None => self.new_tab_in_session(run),
        }
    }

    /// Run snippet `id` in a terminal of its own at `spot`.
    fn open_snippet_terminal(&mut self, id: &str, spot: &Spot) -> Result<(), String> {
        let command = self.snippets.find(id).ok_or_else(|| format!("Snippet '{id}' not found"))?.command.clone();
        let shell = self.shell_on(&spot.machine)?;
        self.open_quick_terminal(spot, Run::Command(catalog::command_argv(&shell, &command)))
    }

    /// The login shell a command is given to on `machine`. On one of
    /// someone else's it can't be learnt, so it is every Unix's `sh`.
    fn shell_on(&mut self, machine: &MachineId) -> Result<String, String> {
        const SH: &str = "/bin/sh";
        let Some(m) = self.machines.get(machine).filter(|m| !m.is_shared()) else { return Ok(SH.into()) };
        let name = m.name.clone();
        if let Some(installed) = self.installs.of(machine) {
            return Ok(installed.shell.clone().unwrap_or_else(|| SH.into()));
        }
        if !self.installs.looking(machine) {
            self.catalog_reached(machine);
        }
        Err(format!("which shell {name} uses isn't known yet"))
    }

    /// Start `agent` at `spot`. A row's favourite, the first time there are
    /// several to choose from, is asked about first.
    fn start_quick_agent(&mut self, agent: &Agent, spot: &Spot) -> Result<(), String> {
        if let (Agent::Favourite, Some(row)) = (agent, &spot.row)
            && self.needs_preferred_agent(&spot.machine)
        {
            return self.open_agent_picker(&spot.machine, row.folder.clone()?);
        }
        let entry = self.agent_at(agent, &spot.machine).map_err(|dimmed| dimmed.why)?.clone();
        let run = self.agent_run(&entry, &spot.machine)?;
        self.open_quick_terminal(spot, run)?;
        self.started_agent(&spot.machine, &entry.id);
        Ok(())
    }

    fn open_panel(&mut self, panel: Panel, spot: &Spot) -> Result<(), String> {
        match (panel, &spot.row) {
            (Panel::Changes, Some(row)) => self.open_changes_of(&spot.machine, row.folder.clone()?, None),
            (Panel::Changes, None) => self.open_changes(),
            (Panel::Worktrees, _) => self.open_worktrees(&spot.machine),
            (Panel::Folders, _) => self.run(Command::ToggleFolders, &[spot.machine.to_string()]),
            (Panel::History, _) => {
                let key = self.focused_session()?;
                self.open_history(&key.machine, &key.session)
            }
            (Panel::Chat, _) => self.run(Command::Chat, &[]),
            (Panel::Agents, _) => self.run(Command::AgentsView, &[]),
            (Panel::Settings, _) => self.run(Command::Settings, &[]),
        }
    }

    fn run_builtin(&mut self, builtin: Builtin, spot: &Spot) -> Result<(), String> {
        match builtin {
            Builtin::NewTerminal => self.open_quick_terminal(spot, Run::Shell),
            Builtin::OpenEditor => self.open_in_editor(&spot.machine, vec![self.edited_at(spot)?]),
            Builtin::CopyPath => {
                self.copy_out = Some(self.path_at(spot)?.display().to_string());
                Ok(())
            }
            Builtin::PinToggle => self.toggle_pin(&spot.machine, self.pinnable_at(spot)?),
            Builtin::SplitDown => self.run(Command::SplitDown, &[]),
            Builtin::KeepTerminal => self.run(Command::KeepTerminal, &[]),
            Builtin::Find => self.run(Command::TerminalFind, &[]),
        }
    }

    /// Pin `folder` of `machine`, or unpin it.
    fn toggle_pin(&mut self, machine: &MachineId, folder: PathBuf) -> Result<(), String> {
        match self.pin_of_folder(machine, &folder) {
            Some(pin) => self.edit_pins(machine, PinEdit::Unpin(PinItem::Pin(pin.id))),
            None => self.pin(machine, &folder.display().to_string()),
        }
    }
}
