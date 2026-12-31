//! Starting the new tab a snippet runs in: a login shell that runs its command
//! and stays, or an agent started on it as its first prompt.

use super::super::super::catalog::{prompt, shell_command_argv};
use super::super::super::machines::MachineId;
use super::super::super::run::Run;
use super::super::super::snippets::Snippet;
use super::super::Workspace;
use super::plan::NewTabPlace;
use crate::language::messages::snippets as says;
use crate::language::{Said, Theirs};

impl Workspace {
    /// A new shell on `machine` that runs `command` first.
    pub(super) fn start_shell_on(&mut self, machine: MachineId, place: NewTabPlace, command: &str) -> Result<(), Said> {
        let run = Run::Command(shell_command_argv(self.found_on(&machine)?, command));
        self.start_in(place, machine, run)
    }

    /// Agent `id` on `machine`, started on `prompt`.
    pub(super) fn start_agent_on(
        &mut self,
        machine: MachineId,
        id: &str,
        place: NewTabPlace,
        prompt: &str,
    ) -> Result<(), Said> {
        let agent = self.catalog_agent(id)?;
        let run = prompt::started_on(agent, self.agent_run(agent, &machine)?, prompt)
            .ok_or_else(|| says::cant_take_prompt(Theirs::name(&agent.name)))?;
        self.start_in(place, machine.clone(), run)?;
        self.started_agent(&machine, id);
        Ok(())
    }

    fn start_in(&mut self, place: NewTabPlace, machine: MachineId, run: Run) -> Result<(), Said> {
        match place {
            NewTabPlace::InFocusedSession => self.new_tab_in_focused_session_for(machine, run),
            NewTabPlace::NewSession => self.new_session_on(machine, run).map(drop),
        }
    }

    /// Look at what the machine `snippet` runs on has, where a new tab there
    /// was refused for not knowing it: the next try can go on.
    pub(super) fn look_for_snippet(&mut self, snippet: &Snippet) {
        if snippet.targeting.is_default() {
            return;
        }
        let Ok(machine) = self.snippet_machine(snippet) else { return };
        if self.installs.of(&machine).is_none() && self.reachable(&machine).is_ok() {
            self.catalog_reached(&machine);
        }
    }
}
