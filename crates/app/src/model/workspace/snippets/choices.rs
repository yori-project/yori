//! The snippet form's two drop-down lists: the machine it runs on and what it
//! runs in. A pick is the draft's, so it freezes while that is being saved.

use super::super::super::catalog::{Entry, Installed};
use super::super::super::machines::{MachineId, MachineView};
use super::super::super::snippets::{SHELL, SnippetTarget};
use super::super::Workspace;
use super::super::dropdown::{Choices, Listed};
use crate::language::messages::snippets as says;
use crate::language::{Message, Said, Theirs};

/// The value of a list's first choice: the machine or the pane in focus.
const IN_FOCUS: &str = "";
/// How much of its id tells a machine from another of its name.
const SHORT_ID: usize = 8;

/// One of the form's lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnippetDropdown {
    /// The machine.
    Machine,
    /// The focused pane, a shell or an agent.
    Target,
}

impl SnippetDropdown {
    /// As `state` says it.
    pub fn key(self) -> &'static str {
        match self {
            SnippetDropdown::Machine => "snippet_machine",
            SnippetDropdown::Target => "snippet_target",
        }
    }

    /// Its name in the form.
    pub fn name(self) -> Message {
        match self {
            SnippetDropdown::Machine => says::machine(),
            SnippetDropdown::Target => says::target(),
        }
    }
}

impl Workspace {
    /// The value the draft has for `row`: for a machine written by its name,
    /// the id of the one it names.
    pub(in super::super) fn snippet_choice(&self, row: SnippetDropdown) -> &str {
        let Some(targeting) = self.snippets.draft.as_ref().map(|draft| draft.targeting()) else { return IN_FOCUS };
        match row {
            SnippetDropdown::Target => targeting.target().name().unwrap_or(IN_FOCUS),
            SnippetDropdown::Machine => match targeting.machine() {
                None => IN_FOCUS,
                Some(who) => self.machines.pinned(who).map_or(who, |machine| machine.id.as_str()),
            },
        }
    }

    /// What `row`'s list offers, `set` being the draft's value.
    pub(in super::super) fn snippet_choices<'a>(&'a self, row: SnippetDropdown, set: &'a str) -> Choices<'a> {
        let (first, made) = match row {
            SnippetDropdown::Machine => (says::current_machine(), self.machine_choices()),
            SnippetDropdown::Target => (says::focused_pane(), self.target_choices(set)),
        };
        Choices::new((IN_FOCUS, first), Listed::Made(made), set)
    }

    /// This home's machines, one of several with a name with its id too.
    fn machine_choices(&self) -> Vec<(String, Said)> {
        let machines: Vec<&MachineView> = self.machines.visible_owned().collect();
        let name = |machine: &MachineView| {
            let id = machine.id.as_str();
            match machines.iter().filter(|other| other.name == machine.name).count() {
                1 => machine.name.clone(),
                _ => format!("{} ({})", machine.name, id.get(..SHORT_ID).unwrap_or(id)),
            }
        };
        machines.iter().map(|m| (m.id.as_str().to_string(), Theirs::name(name(m)).into())).collect()
    }

    /// A shell, then the catalog's agents: with a machine chosen, those
    /// known to be on it, and the one `set` whether it is or not.
    fn target_choices(&self, set: &str) -> Vec<(String, Said)> {
        let there = self.found_on_draft_machine();
        let offered = |agent: &&Entry| agent.id == set || there.is_none_or(|installed| installed.has(agent));
        let agents = self.catalog.agents().filter(offered);
        let agents = agents.map(|agent| (agent.id.clone(), Theirs::name(&agent.name).into()));
        std::iter::once((SHELL.to_string(), says::shell().into())).chain(agents).collect()
    }

    /// What is on the machine the draft names, where that is known.
    fn found_on_draft_machine(&self) -> Option<&Installed> {
        let who = self.snippets.draft.as_ref()?.targeting().machine()?;
        self.installs.of(&self.machines.pinned(who).ok()?.id)
    }

    /// `value` picked in `row`'s list. The one it has already changes
    /// nothing, so a machine written by its name stays so.
    pub fn choose_for_snippet(&mut self, row: SnippetDropdown, value: &str) {
        if value == self.snippet_choice(row) {
            return;
        }
        // This machine's id isn't its own yet: kept, it would name none.
        if row == SnippetDropdown::Machine && value != IN_FOCUS && !MachineId::new(value).is_file_name() {
            self.change_draft(|draft| draft.error = Some(says::own_key_unknown().into()));
            return;
        }
        let chosen = Some(value).filter(|value| *value != IN_FOCUS);
        self.change_draft(|draft| {
            let targeting = draft.targeting().clone();
            draft.run_where(match row {
                SnippetDropdown::Machine => targeting.on(chosen.map(str::to_string)),
                SnippetDropdown::Target => {
                    targeting.in_target(chosen.map_or(SnippetTarget::Focused, SnippetTarget::named))
                }
            });
        });
    }
}

#[cfg(test)]
mod tests;
