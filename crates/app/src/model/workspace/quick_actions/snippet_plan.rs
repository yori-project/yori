//! How and whether a quick action's snippet runs at a [`Spot`]: one decision
//! shared by [`super::dimmed`] (drawing/tooltips) and [`super::run`]
//! (execution) so the two can't disagree.

use super::super::Workspace;
use super::dimmed::Dimmed;
use super::spot::Spot;
use crate::language::Theirs;
use crate::language::messages::{refusals, snippets as snippet_says};
use crate::model::catalog;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::pane::Pane;
use crate::model::quick_actions::{Agent, Opens, Runs};
use crate::model::snippets::{Snippet, SnippetTarget};

/// How pressing a snippet quick action executes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum QuickSnippetPlan {
    /// Send the snippet command directly into `pane`.
    SendTo(PaneId),
    /// Open a new terminal (or split) on `machine` running the snippet.
    OpenOn { machine: MachineId, opens: Option<Opens> },
}

impl Workspace {
    /// Decide how `snippet` runs at `spot` with `runs`, or why it is dimmed.
    pub(super) fn plan_quick_snippet(
        &self,
        snippet: &Snippet,
        runs: Runs,
        spot: &Spot,
    ) -> Result<QuickSnippetPlan, Dimmed> {
        if spot.top_bar {
            return self.plan_top_bar_snippet(snippet, runs, spot);
        }
        if let Some(why) = self.snippet_machine_mismatch(snippet, spot) {
            return Err(why.into());
        }
        match (runs, spot.pane) {
            (Runs::Sent, Some(pane)) => self.plan_send_snippet(snippet, pane),
            (Runs::Sent, None) if spot.row.is_none() && !spot.new_tab_menu => {
                Err("there's no terminal to run it in".to_string().into())
            }
            (Runs::In(opens), Some(pane)) => self.plan_open_snippet(snippet, spot, Some((opens, pane))),
            _ => self.plan_open_snippet(snippet, spot, None),
        }
    }

    fn plan_send_snippet(&self, snippet: &Snippet, pane: PaneId) -> Result<QuickSnippetPlan, Dimmed> {
        match self.snippet_send_refused(snippet, pane) {
            Some(why) => Err(why.into()),
            None => Ok(QuickSnippetPlan::SendTo(pane)),
        }
    }

    fn plan_open_snippet(
        &self,
        snippet: &Snippet,
        spot: &Spot,
        in_pane: Option<(Opens, PaneId)>,
    ) -> Result<QuickSnippetPlan, Dimmed> {
        let reroute_local = snippet.targeting.machine().is_none()
            && spot.row.is_none()
            && self.machines.local_launch_blocked()
            && &spot.machine == self.machines.local_id();
        let target_machine = if reroute_local {
            self.machines
                .starred_now()
                .map(|m| m.id.clone())
                .map_err(|why| self.languages.show(&why).text().to_owned())?
        } else {
            spot.machine.clone()
        };
        if let Some(dimmed) = self.snippet_new_terminal_target_refused(snippet, &target_machine) {
            return Err(dimmed);
        }
        let refusal = if reroute_local {
            self.reachable(&target_machine).err().map(|why| self.languages.show(&why).text().to_owned())
        } else {
            match in_pane {
                Some((opens, pane)) => self.opens_refused(opens, pane, spot),
                None => self.starts_nothing(spot),
            }
        };
        if let Some(why) = refusal {
            return Err(why.into());
        }
        let opens = (!reroute_local).then_some(in_pane.map(|(o, _)| o)).flatten();
        Ok(QuickSnippetPlan::OpenOn { machine: target_machine, opens })
    }

    /// Top bar is window-wide: send into the focused pane when it matches the
    /// snippet, otherwise open a new terminal on the snippet's target machine.
    fn plan_top_bar_snippet(&self, snippet: &Snippet, runs: Runs, spot: &Spot) -> Result<QuickSnippetPlan, Dimmed> {
        let machine = self.snippet_target_machine(snippet, &spot.machine)?;
        if let Some(pane) = self.top_bar_send_pane(snippet, runs, spot, &machine) {
            if let Some(why) = self.send_input_refused(snippet, pane) {
                return Err(why.into());
            }
            return Ok(QuickSnippetPlan::SendTo(pane));
        }
        if let Some(dimmed) = self.snippet_new_terminal_target_refused(snippet, &machine) {
            return Err(dimmed);
        }
        if let (Runs::In(opens), Some(pane)) = (runs, spot.pane)
            && machine == spot.machine
        {
            if let Some(why) = self.opens_refused(opens, pane, spot) {
                return Err(why.into());
            }
            return Ok(QuickSnippetPlan::OpenOn { machine, opens: Some(opens) });
        }
        self.top_bar_open_allowed(&machine, spot)?;
        Ok(QuickSnippetPlan::OpenOn { machine, opens: None })
    }

    pub(super) fn effective_spot_machine(&self, machine: &MachineId) -> Result<MachineId, Dimmed> {
        if self.machines.local_launch_blocked() && machine == self.machines.local_id() {
            return self
                .machines
                .starred_now()
                .map(|m| m.id.clone())
                .map_err(|why| self.languages.show(&why).text().to_owned().into());
        }
        Ok(machine.clone())
    }

    fn top_bar_send_pane(&self, snippet: &Snippet, runs: Runs, spot: &Spot, machine: &MachineId) -> Option<PaneId> {
        if runs != Runs::Sent || snippet.targeting.new_tab() {
            return None;
        }
        let pane = spot.pane?;
        let p = self.panes.get(&pane)?;
        let ok = p.machine == *machine
            && p.status.takes_keys()
            && self.snippet_pane_target_refused(snippet.targeting.target(), p).is_none();
        ok.then_some(pane)
    }

    fn top_bar_open_allowed(&self, machine: &MachineId, spot: &Spot) -> Result<(), Dimmed> {
        if let Err(why) = self.reachable(machine) {
            return Err(self.languages.show(&why).text().to_owned().into());
        }
        if *machine == spot.machine
            && let Some(pane) = spot.pane
            && let Some(why) = self.pane_takes_no_tab(pane)
        {
            return Err(why.into());
        }
        Ok(())
    }

    fn snippet_target_machine(&self, snippet: &Snippet, spot_machine: &MachineId) -> Result<MachineId, Dimmed> {
        let Some(named) = snippet.targeting.machine() else {
            return self.effective_spot_machine(spot_machine);
        };
        self.machines
            .pinned(named)
            .map(|m| m.id.clone())
            .map_err(|why| self.languages.show(&why).text().to_owned().into())
    }

    fn snippet_machine_mismatch(&self, snippet: &Snippet, spot: &Spot) -> Option<String> {
        let named = snippet.targeting.machine()?;
        match self.machines.pinned(named) {
            Ok(m) if m.id == spot.machine => None,
            Ok(m) => Some(format!("snippet runs on {} only", m.name)),
            Err(why) => Some(self.languages.show(&why).text().to_owned()),
        }
    }

    fn snippet_send_refused(&self, snippet: &Snippet, pane_id: PaneId) -> Option<String> {
        if snippet.targeting.new_tab() {
            return Some("snippet always opens a new tab; change On pane bar to New tab or Split".into());
        }
        let Some(pane) = self.panes.get(&pane_id) else {
            return Some("there's no terminal to run it in".into());
        };
        self.snippet_pane_target_refused(snippet.targeting.target(), pane)
            .or_else(|| self.send_input_refused(snippet, pane_id))
    }

    fn send_input_refused(&self, snippet: &Snippet, pane_id: PaneId) -> Option<String> {
        let pane = self.panes.get(&pane_id)?;
        self.send_refused(pane_id).or_else(|| {
            self.would_run_in_parts(pane, &snippet.command).map(|w| self.languages.show(&w).text().to_owned())
        })
    }

    fn snippet_pane_target_refused(&self, target: &SnippetTarget, pane: &Pane) -> Option<String> {
        match target {
            SnippetTarget::Focused => None,
            SnippetTarget::Shell => {
                let is_shell = pane.program.as_ref().is_some_and(|p| catalog::is_shell(&p.name));
                (!is_shell).then(|| "snippet targets a shell".into())
            }
            SnippetTarget::Agent(id) => {
                let entry = match self.catalog_agent(id) {
                    Ok(e) => e,
                    Err(why) => return Some(self.languages.show(&why).text().to_owned()),
                };
                if self.running_agent(pane).is_none_or(|running| running.id != entry.id) {
                    return Some(format!("snippet targets {}", entry.name));
                }
                if self.waits_for_an_answer(pane) {
                    let why: crate::language::Said = snippet_says::agent_waiting(Theirs::name(&entry.name)).into();
                    return Some(self.languages.show(&why).text().to_owned());
                }
                None
            }
        }
    }

    fn snippet_new_terminal_target_refused(&self, snippet: &Snippet, machine: &MachineId) -> Option<Dimmed> {
        let SnippetTarget::Agent(id) = snippet.targeting.target() else { return None };
        let entry = match self.agent_at(&Agent::Entry(id.clone()), machine) {
            Ok(e) => e,
            Err(dimmed) => return Some(dimmed),
        };
        if entry.prompt.is_none() {
            let why: crate::language::Said = snippet_says::cant_take_prompt(Theirs::name(&entry.name)).into();
            return Some(self.languages.show(&why).text().to_owned().into());
        }
        if self.machines.get(machine).is_some_and(|m| m.is_shared()) {
            let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
            let why: crate::language::Said = refusals::no_agent_installed(Theirs::name(name)).into();
            return Some(self.languages.show(&why).text().to_owned().into());
        }
        None
    }

    /// Why a send-to-pane snippet is dimmed on `pane` (M5v Q8): driving words
    /// match Q8 ("kai drives — ask or take control to send").
    fn send_refused(&self, pane_id: PaneId) -> Option<String> {
        let Some(pane) = self.panes.get(&pane_id) else {
            return Some("there's no terminal to run it in".into());
        };
        if !pane.status.takes_keys() {
            return Some(
                pane.status
                    .note()
                    .map(|why| self.languages.show(&why).text().to_owned())
                    .unwrap_or_else(|| "its terminal is still starting".into()),
            );
        }
        if let Some(note) = &pane.machine_note {
            return Some(self.languages.show(note).text().to_owned());
        }
        if self.takes_typing(pane_id) {
            return None;
        }
        if self.role_in_pane(pane) == Some(yori_client::Role::Viewer) || pane.presence.driver.is_none() {
            return Some("viewers can't drive".into());
        }
        let driver = pane.presence.driver.as_ref().map(|d| if d.name.is_empty() { "someone" } else { d.name.as_str() });
        Some(format!("{} drives — ask or take control to send", driver.unwrap_or("someone")))
    }
}
