//! Pressing a quick action: it is found again where it was pressed, asked
//! again whether it can run, and run, or refused with why.

use super::super::Workspace;
use super::super::agent_tools::{Focus, Origin, RequestedBy};
use super::snippet_plan::QuickSnippetPlan;
use super::spot::{PressedAt, Spot};
use super::target::QuickTarget;
use crate::model::catalog;
use crate::model::commands::Command;
use crate::model::layout::{Axis, PaneId};
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Agent, Builtin, Does, Opens, Panel, Placed, REPOSITORIES, Runs, Surface};
use crate::model::run::Run;
use crate::model::snippets::SnippetTarget;
use std::path::PathBuf;
use yori_client::{PinEdit, PinItem};

/// Follow-up the window layer performs after [`Workspace::run_quick_action`]
/// succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickOutcome {
    /// Nothing extra for the window layer to do.
    Done,
    /// Bytes were sent into `pane` (window marks input timestamp / blink reset).
    SentToPane(PaneId),
    /// A pane-bar extension toggle requested hiding the running side panel.
    HideExtension,
}

impl Workspace {
    /// Run `placed` as pressed at `at`. A path it copies is left in
    /// `copy_out` for the window.
    pub fn run_quick_action(&mut self, placed: &Placed, at: &PressedAt) -> Result<QuickOutcome, String> {
        self.run_quick_action_for(placed, at, None)
    }

    /// Run `placed` as pressed at `at`, refusing if its effective execution
    /// target changed since `expected_target` was captured when drawn.
    pub fn run_quick_action_for(
        &mut self,
        placed: &Placed,
        at: &PressedAt,
        expected_target: Option<&QuickTarget>,
    ) -> Result<QuickOutcome, String> {
        let gone = "that quick action isn't here any more";
        if let PressedAt::PaneBar(pane) = at
            && self.placement().shown(*pane).is_none()
        {
            return Err(gone.into());
        }
        let spot = self.spot(at).ok_or(gone)?;
        let button = self.button_at(placed, &spot).ok_or(gone)?;
        if let Some(expected) = expected_target
            && &button.target != expected
        {
            return Err(self
                .languages
                .show(&crate::language::messages::refusals::target_changed().into())
                .text()
                .to_string());
        }
        if let Some(dimmed) = button.dimmed {
            return Err(dimmed.why);
        }
        if let Some(pane) = spot.pane {
            self.focus(pane);
            if self.chosen_pane() != Some(pane) {
                return Err(self
                    .languages
                    .show(&crate::language::messages::refusals::target_changed().into())
                    .text()
                    .to_string());
            }
        }
        self.dispatch_does(button.does, &spot)
    }

    fn dispatch_does(&mut self, does: Does, spot: &Spot) -> Result<QuickOutcome, String> {
        match does {
            Does::Snippet { id, runs, .. } => self.run_quick_snippet(&id, runs, spot),
            Does::Agent { agent, opens } => {
                self.start_quick_agent(&agent, opens, spot)?;
                Ok(QuickOutcome::Done)
            }
            Does::Panel(panel) => {
                self.open_panel(panel, spot)?;
                Ok(QuickOutcome::Done)
            }
            Does::Extension(repository) => self.run_quick_extension(&repository, spot),
            Does::Builtin(builtin) => {
                self.run_builtin(builtin, spot)?;
                Ok(QuickOutcome::Done)
            }
            Does::Group { .. } => {
                Err("a quick action group opens from its button; run one of its actions instead".into())
            }
        }
    }

    fn run_quick_snippet(&mut self, id: &str, runs: Runs, spot: &Spot) -> Result<QuickOutcome, String> {
        let snippet = self.snippets.find(id).ok_or_else(|| format!("Snippet '{id}' not found"))?.clone();
        match self.plan_quick_snippet(&snippet, runs, spot).map_err(|d| d.why)? {
            QuickSnippetPlan::SendTo(pane) => {
                if self.quick_actions.paste_reading || self.is_pasting() {
                    return Err("a paste is still being sent".into());
                }
                self.send_command(pane, &snippet.command).map_err(|why| self.languages.show(&why).text().to_owned())?;
                Ok(QuickOutcome::SentToPane(pane))
            }
            QuickSnippetPlan::OpenOn { machine, opens } => {
                self.open_quick_snippet_terminal(&snippet, &machine, opens, spot)?;
                Ok(QuickOutcome::Done)
            }
        }
    }

    fn open_quick_snippet_terminal(
        &mut self,
        snippet: &crate::model::snippets::Snippet,
        machine: &MachineId,
        opens: Option<Opens>,
        spot: &Spot,
    ) -> Result<(), String> {
        let (run, agent_id) = self.snippet_run_on(snippet, machine)?;
        let explicit = (snippet.targeting.machine().is_some() || spot.new_tab_menu).then_some(machine);
        if let Some(opens) = opens {
            self.open_in_pane(explicit, opens, run)?;
        } else if spot.row.is_some() || *machine == spot.machine {
            self.open_quick_terminal(explicit, spot, run)?;
        } else {
            self.new_session_on(machine.clone(), run).map_err(|why| self.languages.show(&why).text().to_owned())?;
        }
        if let Some(agent_id) = agent_id {
            self.started_agent(machine, &agent_id);
        }
        Ok(())
    }

    fn run_quick_extension(&mut self, repository: &str, spot: &Spot) -> Result<QuickOutcome, String> {
        let url = format!("{REPOSITORIES}{repository}");
        // Pane-bar clicks toggle an already-open extension closed; sidebar, `+`
        // menu and Jump anywhere always open/focus.
        if spot.pane_bar {
            let panel = &self.win().panel;
            if panel.side_visible() && panel.runs(&url) {
                return Ok(QuickOutcome::HideExtension);
            }
        }
        self.run(Command::Extensions, &[url]).map_err(|why| self.languages.show(&why).text().to_owned())?;
        Ok(QuickOutcome::Done)
    }

    fn open_in_pane(&mut self, machine: Option<&MachineId>, opens: Opens, run: Run) -> Result<(), String> {
        let reroute_local = machine.is_none()
            && self.machines.local_launch_blocked()
            && self
                .chosen_pane()
                .and_then(|p| self.panes.get(&p))
                .is_some_and(|p| &p.machine == self.machines.local_id());
        let res = if reroute_local {
            self.new_session(run)
        } else {
            match opens {
                Opens::NewTab => match machine {
                    Some(m) => self.new_tab_in_focused_session_for(m.clone(), run),
                    None => self.new_tab_in_session(run),
                },
                Opens::SplitRight => self.split_running(Axis::Right, run),
                Opens::SplitDown => self.split_running(Axis::Down, run),
            }
        };
        res.map_err(|why| self.languages.show(&why).text().to_owned())
    }

    /// Open a terminal at `spot` that runs `run`: a machine row's in a new
    /// session on that machine, a pin/folder/file row's in its folder, else a
    /// tab in the focused pane's session.
    fn open_quick_terminal(&mut self, machine: Option<&MachineId>, spot: &Spot, run: Run) -> Result<(), String> {
        let res = match &spot.row {
            Some(row) if row.surface == Surface::Machine => self.new_session_on(spot.machine.clone(), run).map(drop),
            Some(row) => self.new_tab_running_in(&spot.machine, &row.folder.clone()?, run),
            None if spot.new_tab_menu => self.quick_tab_on(machine.unwrap_or(&spot.machine), run),
            None => match machine {
                Some(m) => self.new_tab_in_focused_session_for(m.clone(), run),
                None => self.new_tab_in_session(run),
            },
        };
        res.map_err(|why| self.languages.show(&why).text().to_owned())
    }

    /// Require a `+` menu launch to agree with the active tab destination's machine.
    fn quick_tab_on(&mut self, machine: &MachineId, run: Run) -> Result<(), crate::language::Said> {
        let destination = self.tab_destination()?;
        if destination.machine() != machine {
            return Err(crate::language::messages::refusals::no_machine_for_tab().into());
        }
        self.launch_tab(destination, run)
    }

    /// Build the command argv to run `snippet` in a new terminal on `machine`.
    /// When `snippet` targets a catalog agent, starts that agent on its prompt
    /// rather than running the prompt text as a shell command.
    fn snippet_run_on(
        &mut self,
        snippet: &crate::model::snippets::Snippet,
        machine: &MachineId,
    ) -> Result<(Run, Option<String>), String> {
        if let SnippetTarget::Agent(agent_id) = snippet.targeting.target() {
            let entry =
                self.catalog_agent(agent_id).map_err(|why| self.languages.show(&why).text().to_owned())?.clone();
            let base = self.agent_run(&entry, machine).map_err(|why| self.languages.show(&why).text().to_owned())?;
            let run = catalog::prompt::started_on(&entry, base, &snippet.command).ok_or_else(|| {
                let why: crate::language::Said =
                    crate::language::messages::snippets::cant_take_prompt(crate::language::Theirs::name(&entry.name))
                        .into();
                self.languages.show(&why).text().to_owned()
            })?;
            return Ok((run, Some(entry.id)));
        }
        let shell = self.shell_on(machine)?;
        Ok((Run::Command(catalog::quick_command_argv(&shell, &snippet.command)), None))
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
    fn start_quick_agent(&mut self, agent: &Agent, opens: Opens, spot: &Spot) -> Result<(), String> {
        let target = self.agent_target_machine(spot).map_err(|d| d.why)?;
        if let (Agent::Favourite, Some(row)) = (agent, &spot.row)
            && row.surface != Surface::Machine
            && self.needs_preferred_agent(&target)
        {
            return self
                .open_agent_picker(&target, row.folder.clone()?)
                .map_err(|why| self.languages.show(&why).text().to_owned());
        }
        let entry = self.agent_at(agent, &target).map_err(|dimmed| dimmed.why)?.clone();
        let run = self.agent_run(&entry, &target).map_err(|why| self.languages.show(&why).text().to_owned())?;
        self.open_quick_agent_run(&target, opens, spot, run)?;
        self.started_agent(&target, &entry.id);
        Ok(())
    }

    fn open_quick_agent_run(&mut self, target: &MachineId, opens: Opens, spot: &Spot, run: Run) -> Result<(), String> {
        if target != &spot.machine {
            self.new_session_on(target.clone(), run).map_err(|why| self.languages.show(&why).text().to_owned())?;
            return Ok(());
        }
        if spot.pane.is_some() {
            self.open_in_pane(Some(target), opens, run)
        } else {
            self.open_quick_terminal(Some(target), spot, run)
        }
    }

    fn open_panel(&mut self, panel: Panel, spot: &Spot) -> Result<(), String> {
        let res = match panel {
            Panel::Changes => return self.open_changes_panel(spot),
            Panel::Worktrees => self.open_worktrees(&spot.machine),
            Panel::Folders => self.run(Command::ToggleFolders, &[spot.machine.to_string()]),
            Panel::History => {
                let key = self.session_at(spot)?;
                self.open_history(&key.machine, &key.session)
            }
            Panel::Chat => self.run(Command::Chat, &[]),
            Panel::Agents => self.run(Command::AgentsView, &[]),
            Panel::Settings => self.run(Command::Settings, &[]),
            Panel::RemoteDesktop => self.open_remote_desktop_panel(spot),
        };
        res.map_err(|why| self.languages.show(&why).text().to_owned())
    }

    fn open_changes_panel(&mut self, spot: &Spot) -> Result<(), String> {
        let res = match &spot.row {
            Some(row) => self.open_changes_of(
                &spot.machine,
                row.folder.clone()?,
                Origin { requested_by: RequestedBy::Person, place: None, host: None, focus: Focus::User },
                None,
            ),
            None => {
                self.require_menu_pane(spot)?;
                self.open_changes()
            }
        };
        res.map_err(|why| self.languages.show(&why).text().to_owned())
    }

    fn open_remote_desktop_panel(&mut self, spot: &Spot) -> Result<(), crate::language::Said> {
        match spot.pane {
            Some(pane) => self.split_remote_desktop_beside(pane, Axis::Right).map(drop),
            None => {
                self.open_remote_desktop_tab(spot.machine.clone());
                Ok(())
            }
        }
    }

    fn run_builtin(&mut self, builtin: Builtin, spot: &Spot) -> Result<(), String> {
        let res = match builtin {
            Builtin::NewTerminal => return self.start_quick_terminal(spot),
            Builtin::OpenEditor => self.open_in_editor(&spot.machine, vec![self.edited_at(spot)?]),
            Builtin::CopyPath => {
                self.copy_out = Some(self.path_at(spot)?.display().to_string());
                return Ok(());
            }
            Builtin::PinToggle => return self.toggle_pin(&spot.machine, self.pinnable_at(spot)?),
            Builtin::SplitDown => return self.run_split_down_builtin(spot),
            Builtin::KeepTerminal => return self.run_menu_pane_command(spot, Command::KeepTerminal),
            Builtin::Find => return self.run_menu_pane_command(spot, Command::TerminalFind),
        };
        res.map_err(|why| self.languages.show(&why).text().to_owned())
    }

    fn run_split_down_builtin(&mut self, spot: &Spot) -> Result<(), String> {
        self.require_menu_pane(spot)?;
        if self.machines.local_launch_blocked() && &spot.machine == self.machines.local_id() {
            return Err(self.languages.show(&crate::language::messages::sandbox::not_ready().into()).text().to_owned());
        }
        self.run(Command::SplitDown, &[]).map_err(|why| self.languages.show(&why).text().to_owned())
    }

    fn run_menu_pane_command(&mut self, spot: &Spot, command: Command) -> Result<(), String> {
        self.require_menu_pane(spot)?;
        self.run(command, &[]).map_err(|why| self.languages.show(&why).text().to_owned())
    }

    fn require_menu_pane(&self, spot: &Spot) -> Result<(), String> {
        if spot.new_tab_menu && self.resolved_action_pane(spot).is_none() {
            return Err(format!("there's no focused terminal on {}", spot.on));
        }
        Ok(())
    }

    fn start_quick_terminal(&mut self, spot: &Spot) -> Result<(), String> {
        let target = self.agent_target_machine(spot).map_err(|d| d.why)?;
        if target != spot.machine {
            return self
                .new_session_on(target, Run::Shell)
                .map(drop)
                .map_err(|why| self.languages.show(&why).text().to_owned());
        }
        self.open_quick_terminal(Some(&target), spot, Run::Shell)
    }

    /// Pin `folder` of `machine`, or unpin it.
    fn toggle_pin(&mut self, machine: &MachineId, folder: PathBuf) -> Result<(), String> {
        let res = match self.pin_of_folder(machine, &folder) {
            Some(pin) => self.edit_pins(machine, PinEdit::Unpin(PinItem::Pin(pin.id))),
            None => self.pin(machine, &folder.display().to_string()),
        };
        res.map_err(|why| self.languages.show(&why).text().to_owned())
    }
}
