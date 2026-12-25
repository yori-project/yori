//! How the app says where a snippet runs: its tag in lists, and what is
//! doubtful about the machine or the agent it names.

use super::super::super::catalog::Kind;
use super::super::super::snippets::{SnippetTarget, Targeting};
use super::super::Workspace;
use crate::language::messages::{refusals, snippets as says};
use crate::language::{Said, Theirs};

impl Workspace {
    /// Where `targeting` says it runs, what it leaves out left out ("Shell ·
    /// build · new tab"): `None` for the focused pane.
    pub fn snippet_tag(&self, targeting: &Targeting) -> Option<Said> {
        let target = match targeting.target() {
            SnippetTarget::Focused => None,
            SnippetTarget::Shell => Some(says::shell().into()),
            SnippetTarget::Agent(id) => Some(Theirs::name(self.catalog.get(id).map_or(id, |agent| &agent.name)).into()),
        };
        let machine = targeting.machine().map(|who| {
            let name = self.machines.pinned(who).map_or(who, |machine| machine.name.as_str());
            Said::from(Theirs::name(name))
        });
        let new_tab = targeting.new_tab().then(|| says::new_tab().into());
        Said::line([target, machine, new_tab].into_iter().flatten())
    }

    /// Why no machine is the one `targeting` names: nothing until the
    /// machines have been listed, when one not there may still come.
    pub fn machine_in_doubt(&self, targeting: &Targeting) -> Option<Said> {
        let who = targeting.machine().filter(|_| self.machines.listed)?;
        self.machines.pinned(who).err()
    }

    /// Why no agent is the one `targeting` names.
    pub fn agent_in_doubt(&self, targeting: &Targeting) -> Option<Said> {
        let SnippetTarget::Agent(id) = targeting.target() else { return None };
        self.catalog_agent(id).err()
    }

    /// The agent `targeting` names isn't on the machine it names, as far as
    /// is known. It may be by the time the snippet runs.
    pub fn agent_missing_there(&self, targeting: &Targeting) -> Option<Said> {
        let SnippetTarget::Agent(id) = targeting.target() else { return None };
        let agent = self.catalog.get(id).filter(|entry| entry.kind == Kind::Agent)?;
        let machine = self.machines.pinned(targeting.machine()?).ok()?;
        let missing = !self.installs.of(&machine.id)?.has(agent);
        missing.then(|| refusals::agent_not_installed(Theirs::name(&agent.name), Theirs::name(&machine.name)).into())
    }
}
