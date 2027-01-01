//! Where a snippet would run now: one answer for what Jump anywhere says of
//! it and for running it, so the two can't disagree. Nothing is changed here;
//! doing it is [`super::run`]'s.

use super::super::super::catalog::{self, Entry, Installed, Kind};
use super::super::super::machines::MachineId;
use super::super::super::pane::{Pane, SeenPane, Status};
use super::super::super::snippets::{Snippet, SnippetTarget};
use super::super::Workspace;
use crate::language::messages::{refusals, snippets as says};
use crate::language::{Said, Theirs};
use crate::model::layout::PaneId;
use yori_client::AgentState;

/// What running a snippet does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Its command and Enter go to `pane`.
    Here {
        /// The focused pane.
        pane: PaneId,
        /// What runs there, where that is known and isn't a shell.
        program: Option<String>,
    },
    /// A new tab on `machine`, its login shell running the command.
    NewShell {
        /// Where.
        machine: MachineId,
        /// In which session.
        place: NewTabPlace,
    },
    /// A new tab on `machine`, an agent started on the command as its prompt.
    NewAgent {
        /// Where.
        machine: MachineId,
        /// The agent's id in the catalog.
        agent_id: String,
        /// Its name there.
        agent_name: String,
        /// In which session.
        place: NewTabPlace,
    },
}

impl Plan {
    /// Stable execution-destination key for Jump selection and click validation,
    /// including the focused pane, session, and folder when opening in an existing session.
    pub fn jump_key(
        &self,
        focused_pane: Option<PaneId>,
        focused_session: Option<&yori_client::SessionId>,
        focused_folder: Option<&std::path::Path>,
    ) -> String {
        let place_suffix = |place: NewTabPlace| match place {
            NewTabPlace::InFocusedSession => format!(
                ":session:{}:{}:{}",
                focused_pane.map_or(0, |p| p.0),
                focused_session.map_or(String::new(), ToString::to_string),
                focused_folder.map(|p| p.to_string_lossy()).unwrap_or_default()
            ),
            NewTabPlace::NewSession => ":new".into(),
        };
        match self {
            Plan::Here { pane, .. } => format!("pane:{}", pane.0),
            Plan::NewShell { machine, place } => format!("shell:{}{}", machine.as_str(), place_suffix(*place)),
            Plan::NewAgent { machine, agent_id, place, .. } => {
                format!("agent:{}:{agent_id}{}", machine.as_str(), place_suffix(*place))
            }
        }
    }
}

/// Where a snippet's new tab opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewTabPlace {
    /// After the tab shown, in its session and the focused pane's folder.
    InFocusedSession,
    /// In a new session, in the machine's home folder.
    NewSession,
}

/// Whether the focused pane is what a snippet asks for.
enum Fit {
    /// It is.
    Matches,
    /// It isn't, or its program is gone: the snippet needs a tab of its own.
    NeedsATab,
}

/// Precomputed focused-pane context reused across all snippets when building Jump items.
pub(super) struct SnippetContext<'a> {
    pub(super) chosen_pane: Option<PaneId>,
    pub(super) focused_session: Option<&'a yori_client::SessionId>,
    pub(super) focused_folder: Option<std::path::PathBuf>,
    pub(super) focused_terminal: Option<SeenPane<'a>>,
}

impl Workspace {
    /// Capture the focused pane, session, folder, and visible terminal once for reuse across snippets.
    pub(super) fn snippet_context(&self) -> SnippetContext<'_> {
        let chosen_pane = self.chosen_pane();
        let focused_session = chosen_pane.and_then(|p| self.place_of_pane(p)).map(|place| &place.session);
        let focused_folder = self.focused_folder();
        let focused_terminal = self.focused_terminal();
        SnippetContext { chosen_pane, focused_session, focused_folder, focused_terminal }
    }

    /// What running `snippet` does now, or why it can't be run.
    pub fn snippet_plan(&self, snippet: &Snippet) -> Result<Plan, Said> {
        let focused = self.focused_terminal();
        self.snippet_plan_with(snippet, focused.as_ref())
    }

    /// Like [`Self::snippet_plan`], reusing a precomputed `focused` terminal to avoid repeated layout placement.
    pub(super) fn snippet_plan_with(&self, snippet: &Snippet, focused: Option<&SeenPane<'_>>) -> Result<Plan, Said> {
        if snippet.targeting.is_default() {
            let pane = focused.ok_or_else(refusals::no_terminal)?;
            return self.plan_here(pane, &snippet.command);
        }
        let machine = self.snippet_machine_with(snippet, focused)?;
        let matching = focused.filter(|pane| pane.machine == machine);
        if let Some(pane) = matching.filter(|_| !snippet.targeting.new_tab())
            && let Fit::Matches = self.fit(pane, snippet.targeting.target())?
        {
            return self.plan_here(pane, &snippet.command);
        }
        self.plan_new_tab(machine, snippet.targeting.target(), focused)
    }

    /// The machine `snippet` runs on: the one it names, else the focused
    /// terminal's (skipping a hidden local host in `SandboxOnly` mode), else
    /// the starred one.
    pub(super) fn snippet_machine(&self, snippet: &Snippet) -> Result<MachineId, Said> {
        self.snippet_machine_with(snippet, self.focused_terminal().as_ref())
    }

    pub(super) fn snippet_machine_with(
        &self,
        snippet: &Snippet,
        focused: Option<&SeenPane<'_>>,
    ) -> Result<MachineId, Said> {
        if let Some(named) = snippet.targeting.machine() {
            return self.machines.pinned(named).map(|m| m.id.clone());
        }
        let block_local = self.machines.local_launch_blocked();
        match focused.filter(|p| !(block_local && &p.machine == self.machines.local_id())) {
            Some(pane) => Ok(pane.machine.clone()),
            None => self.machines.starred_now().map(|m| m.id.clone()),
        }
    }

    fn focused_terminal(&self) -> Option<SeenPane<'_>> {
        self.keyboard_pane().and_then(|pane| self.seen_pane(pane))
    }

    /// `command` in `pane`, if it takes one now and as one.
    fn plan_here(&self, pane: &SeenPane, command: &str) -> Result<Plan, Said> {
        match self.takes_no_snippet(pane).or_else(|| self.would_run_in_parts(pane, command)) {
            Some(why) => Err(why),
            None => Ok(Plan::Here { pane: pane.id, program: self.program_here(pane) }),
        }
    }

    /// What runs in `pane`, where that is known and isn't a shell: by its
    /// name in the catalog, else the one the daemon gives it.
    fn program_here(&self, pane: &Pane) -> Option<String> {
        let program = pane.program.as_ref().filter(|p| !catalog::is_shell(&p.name))?;
        Some(self.catalog.find(program).map_or_else(|| program.name.clone(), |e| e.name.clone()))
    }

    /// Whether `pane`, on the snippet's machine, is `target`. Refused while
    /// its program is still coming, so a snippet run straight after a new tab
    /// doesn't open a second, and while an agent it would be typed to waits
    /// for an answer, which it would give.
    fn fit(&self, pane: &Pane, target: &SnippetTarget) -> Result<Fit, Said> {
        match &pane.status {
            Status::Live => {}
            coming @ (Status::Starting
            | Status::Attaching
            | Status::Reconnecting
            | Status::Unreachable
            | Status::ForkUnknown
            | Status::Waiting(_)) => {
                return Err(coming.note().unwrap_or_else(|| refusals::still_starting().into()));
            }
            Status::Exited(_)
            | Status::Lost
            | Status::LostKept
            | Status::Detached(_)
            | Status::EndedWhileClosed
            | Status::Failed(_) => return Ok(Fit::NeedsATab),
        }
        let program = pane.program.as_ref();
        let matches = match target {
            SnippetTarget::Focused => true,
            SnippetTarget::Shell => program.is_some_and(|p| catalog::is_shell(&p.name)),
            SnippetTarget::Agent(id) => match self.running_agent(pane).filter(|entry| entry.id == *id) {
                Some(agent) if self.waits_for_an_answer(pane) => {
                    return Err(says::agent_waiting(Theirs::name(&agent.name)).into());
                }
                agent => agent.is_some(),
            },
        };
        Ok(if matches { Fit::Matches } else { Fit::NeedsATab })
    }

    /// The catalog's agent running in `pane` now, not one that ran there.
    pub(in super::super) fn running_agent(&self, pane: &Pane) -> Option<&Entry> {
        self.catalog.find(pane.program.as_ref()?).filter(|entry| entry.kind == Kind::Agent)
    }

    /// Whether the agent in `pane` says it is blocked on the person.
    pub(in super::super) fn waits_for_an_answer(&self, pane: &Pane) -> bool {
        let listed = pane.terminal.as_ref().and_then(|id| self.listed(&pane.machine, id));
        let state = match listed {
            Some(terminal) => terminal.agent.as_ref().map(|agent| agent.state),
            None => pane.agent.as_ref().and_then(|agent| agent.state),
        };
        state == Some(AgentState::Blocked)
    }

    /// `target` in a new tab on `machine`, if one can be started there now.
    fn plan_new_tab(
        &self,
        machine: MachineId,
        target: &SnippetTarget,
        focused: Option<&SeenPane<'_>>,
    ) -> Result<Plan, Said> {
        let agent = match target {
            SnippetTarget::Focused | SnippetTarget::Shell => None,
            SnippetTarget::Agent(id) => Some(self.catalog_agent(id)?),
        };
        self.takes_a_terminal(&machine)?;
        let installed = self.found_on(&machine)?;
        let place = self.new_tab_place(&machine, focused);
        let Some(agent) = agent else { return Ok(Plan::NewShell { machine, place }) };
        if !installed.has(agent) {
            return Err(refusals::agent_not_installed(Theirs::name(&agent.name), self.name_of(&machine)).into());
        }
        if agent.prompt.is_none() {
            return Err(says::cant_take_prompt(Theirs::name(&agent.name)).into());
        }
        Ok(Plan::NewAgent { machine, agent_id: agent.id.clone(), agent_name: agent.name.clone(), place })
    }

    pub(in super::super) fn catalog_agent(&self, id: &str) -> Result<&Entry, Said> {
        let agent = self.catalog.get(id).filter(|entry| entry.kind == Kind::Agent);
        agent.ok_or_else(|| refusals::no_such_agent(Theirs::code(id)).into())
    }

    /// Whether `machine` can be given another terminal now.
    fn takes_a_terminal(&self, machine: &MachineId) -> Result<(), Said> {
        if self.machines.get(machine).is_some_and(|m| m.is_shared()) {
            return Err(says::no_shared_terminal(self.name_of(machine)).into());
        }
        self.reachable(machine)?;
        self.room_for_a_terminal(machine)?;
        self.room_for_a_tab()
    }

    /// What was found on `machine`, its login shell with it.
    pub(super) fn found_on(&self, machine: &MachineId) -> Result<&Installed, Said> {
        self.installs.of(machine).ok_or_else(|| {
            let name = self.name_of(machine);
            if self.installs.failed(machine) { says::look_failed(name) } else { says::still_checking(name) }.into()
        })
    }

    /// Beside the tab shown, if its session is on `machine` and takes one.
    fn new_tab_place(&self, machine: &MachineId, focused: Option<&SeenPane<'_>>) -> NewTabPlace {
        let matching = focused.filter(|pane| pane.machine == *machine);
        match matching.and_then(|pane| self.place_of_pane(pane.id)) {
            Some(place) if self.editable(place).is_ok() => NewTabPlace::InFocusedSession,
            _ => NewTabPlace::NewSession,
        }
    }

    fn name_of(&self, machine: &MachineId) -> Theirs {
        Theirs::name(self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests;
