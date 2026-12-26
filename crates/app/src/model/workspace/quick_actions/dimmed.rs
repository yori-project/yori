//! Whether a quick action can run where it is, or why not. Asked when it is
//! drawn and again when it is pressed; it changes nothing.

use super::super::Workspace;
use super::spot::Spot;
use crate::language::Theirs;
use crate::language::messages::{refusals, snippets as snippet_says};
use crate::model::catalog::{self, Entry, Kind};
use crate::model::layout::{Axis, PaneId};
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Agent, Builtin, Does, Opens, Panel, Runs, Surface};
use crate::model::snippets::{Snippet, SnippetTarget};
use std::path::PathBuf;

/// Why a quick action can't run where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dimmed {
    /// In words, for its tooltip and for a press on it.
    pub why: String,
    /// It starts an agent that isn't there.
    pub not_installed: bool,
}

impl From<String> for Dimmed {
    fn from(why: String) -> Dimmed {
        Dimmed { why, not_installed: false }
    }
}

impl Workspace {
    /// Why what `does` does can't be done at `spot`, the first reason that
    /// holds; none where it can.
    pub(super) fn dimmed(&self, does: &Does, spot: &Spot) -> Option<Dimmed> {
        if spot.row.is_some() && does.needs_pane() {
            return Some("works in a terminal's pane only".to_string().into());
        }
        match does {
            Does::Snippet { id, runs, .. } => match self.snippets.find(id) {
                Some(snippet) => self.snippet_refused(snippet, *runs, spot),
                None => Some(format!("Snippet '{id}' not found").into()),
            },
            Does::Agent { agent, opens } => self.starts_no_agent(agent, *opens, spot),
            Does::Panel(panel) => self.panel_refused(*panel, spot).map(Dimmed::from),
            Does::Extension(_) => {
                (!crate::panel::SUPPORTED).then(|| "Extensions is unavailable in this build".to_string().into())
            }
            Does::Builtin(builtin) => self.builtin_refused(*builtin, spot).map(Dimmed::from),
            Does::Group { items, .. } => self.group_refused(items, spot).map(Dimmed::from),
        }
    }

    fn group_refused(&self, items: &[crate::model::quick_actions::Placed], spot: &Spot) -> Option<String> {
        if items.is_empty() {
            return Some("Group has no actions".into());
        }
        let any_shown = items.iter().any(|p| match p {
            crate::model::quick_actions::Placed::Action(id) => self
                .quick_actions
                .file
                .find(id)
                .is_some_and(|a| !a.definition.does.is_group() && a.definition.machines.include(&spot.on)),
            _ => true,
        });
        (!any_shown).then(|| format!("Group has no actions on {}", spot.on))
    }

    fn snippet_refused(&self, snippet: &Snippet, runs: Runs, spot: &Spot) -> Option<Dimmed> {
        if let Some(why) = self.snippet_machine_mismatch(snippet, spot) {
            return Some(why.into());
        }
        match (runs, spot.pane) {
            (Runs::Sent, Some(pane)) => self.snippet_send_refused(snippet, pane).map(Dimmed::from),
            (Runs::Sent, None) if spot.row.is_none() && !spot.new_tab_menu => {
                Some("there's no terminal to run it in".to_string().into())
            }
            (Runs::In(opens), Some(pane)) => self
                .snippet_new_terminal_target_refused(snippet, &spot.machine)
                .or_else(|| self.opens_refused(opens, pane, spot).map(Dimmed::from)),
            _ => self
                .snippet_new_terminal_target_refused(snippet, &spot.machine)
                .or_else(|| self.starts_nothing(spot).map(Dimmed::from)),
        }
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
        if let Some(why) = self.snippet_pane_target_refused(snippet.targeting.target(), pane) {
            return Some(why);
        }
        self.send_refused(pane_id).or_else(|| {
            self.would_run_in_parts(pane, &snippet.command).map(|w| self.languages.show(&w).text().to_owned())
        })
    }

    fn snippet_pane_target_refused(&self, target: &SnippetTarget, pane: &crate::model::pane::Pane) -> Option<String> {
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
        if self.takes_typing(pane.id) {
            return None;
        }
        if self.role_in_pane(pane) == Some(yori_client::Role::Viewer) || pane.presence.driver.is_none() {
            return Some("viewers can't drive".into());
        }
        let driver = pane.presence.driver.as_ref().map(|d| if d.name.is_empty() { "someone" } else { d.name.as_str() });
        Some(format!("{} drives — ask or take control to send", driver.unwrap_or("someone")))
    }

    fn opens_refused(&self, opens: Opens, pane: PaneId, spot: &Spot) -> Option<String> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(self.languages.show(&why).text().to_owned());
        }
        match opens {
            Opens::NewTab => self.pane_takes_no_tab(pane),
            Opens::SplitRight => self.pane_takes_no_tab(pane).or_else(|| self.pane_split_check(pane, Axis::Right)),
            Opens::SplitDown => self.pane_takes_no_tab(pane).or_else(|| self.pane_split_check(pane, Axis::Down)),
        }
    }

    fn pane_takes_no_tab(&self, pane: PaneId) -> Option<String> {
        let place = self.place_of_pane(pane)?;
        if self.machine_keeps(place) && self.role(place) == yori_client::Role::Viewer {
            return Some("viewers can't change this session".into());
        }
        self.editable(place).err().map(|why| self.languages.show(&why).text().to_owned())
    }

    fn pane_split_check(&self, pane: PaneId, axis: Axis) -> Option<String> {
        if self.layout.focused() == Some(pane) {
            return self.split_check(axis).err().map(|why| self.languages.show(&why).text().to_owned());
        }
        None
    }

    /// Why no terminal can be opened at `spot`.
    fn starts_nothing(&self, spot: &Spot) -> Option<String> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(self.languages.show(&why).text().to_owned());
        }
        match (&spot.row, spot.pane) {
            (Some(row), _) => row.folder.as_ref().err().cloned(),
            (None, Some(pane)) => self.pane_takes_no_tab(pane),
            (None, None) => self.takes_no_tab(),
        }
    }

    /// Why the focused pane's session takes no new tab from this app.
    fn takes_no_tab(&self) -> Option<String> {
        let pane = self.layout.focused()?;
        self.pane_takes_no_tab(pane)
    }

    fn starts_no_agent(&self, agent: &Agent, opens: Opens, spot: &Spot) -> Option<Dimmed> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(self.languages.show(&why).text().to_owned().into());
        }
        if let Err(dimmed) = self.agent_at(agent, &spot.machine) {
            return Some(dimmed);
        }
        match spot.pane {
            Some(pane) => self.opens_refused(opens, pane, spot).map(Dimmed::from),
            None => self.starts_nothing(spot).map(Dimmed::from),
        }
    }

    /// The catalog's agent that `agent` is on `machine`, installed there.
    pub(super) fn agent_at(&self, agent: &Agent, machine: &MachineId) -> Result<&Entry, Dimmed> {
        let absent = |why: String| Dimmed { why, not_installed: true };
        let named = match agent {
            Agent::Favourite => None,
            Agent::Entry(id) => match self.catalog.get(id).filter(|e| e.kind == Kind::Agent) {
                Some(entry) => Some(entry),
                None => return Err(absent(format!("the catalog has no agent {id:?}"))),
            },
        };
        let on = self.machine_view(machine).map(|m| m.name.as_str()).unwrap_or_default();
        let Some(installed) = self.installs.of(machine) else {
            return Err(self.unknown_agents(machine, on).into());
        };
        match named {
            Some(entry) if installed.has(entry) => Ok(entry),
            Some(entry) => Err(absent(format!("{} isn't installed on {on}", entry.name))),
            None => {
                let none = || absent(format!("no agent from the catalog is installed on {on}"));
                self.pin_agent(machine).ok_or_else(none)
            }
        }
    }

    /// Why it isn't known which agents `machine`, called `on`, has.
    fn unknown_agents(&self, machine: &MachineId, on: &str) -> String {
        if self.machines.get(machine).is_some_and(|m| m.is_shared()) {
            return format!("only an owner of {on} can see which agents it has");
        }
        if self.installs.looking(machine) {
            return format!("looking for agents on {on}…");
        }
        format!("which agents {on} has isn't known yet")
    }

    fn panel_refused(&self, panel: Panel, spot: &Spot) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        match panel {
            Panel::Changes => match (&spot.row, spot.pane) {
                (Some(row), _) => {
                    self.refused_on(&spot.machine).map(said).or_else(|| row.folder.as_ref().err().cloned())
                }
                (None, Some(pane)) => self
                    .refused_on(&spot.machine)
                    .map(said)
                    .or_else(|| self.pane_folder(pane).is_none().then(|| "this pane's folder isn't known yet".into())),
                (None, None) => self.changes_refused().map(said),
            },
            Panel::Worktrees => self.worktrees_refused(&spot.machine).map(said),
            Panel::Folders => self.owned_machine(spot.machine.as_str()).err().map(said),
            Panel::History => match self.session_at(spot) {
                Ok(key) => self.history_refused(&key.machine).map(said),
                Err(why) => Some(why),
            },
            Panel::Chat => self.session_at(spot).err(),
            Panel::Agents | Panel::Settings => None,
        }
    }

    fn builtin_refused(&self, builtin: Builtin, spot: &Spot) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        match builtin {
            Builtin::NewTerminal => self.starts_nothing(spot),
            Builtin::OpenEditor => {
                self.edited_at(spot).err().or_else(|| self.usable_editor(&spot.machine).err().map(said))
            }
            Builtin::CopyPath => self.path_at(spot).err(),
            Builtin::PinToggle => self.refused_on(&spot.machine).map(said).or_else(|| self.pinnable_at(spot).err()),
            Builtin::SplitDown => match spot.pane {
                Some(pane) => self.opens_refused(Opens::SplitDown, pane, spot),
                None => self.takes_no_tab().or_else(|| self.split_check(Axis::Down).err().map(said)),
            },
            Builtin::KeepTerminal => match spot.pane {
                Some(_) => self.reachable(&spot.machine).err().map(said),
                None => self.keep_check().err().map(said),
            },
            Builtin::Find => (spot.pane.is_none() && self.quick_focused_terminal().is_none())
                .then(|| "there's no terminal to find in".into()),
        }
    }

    /// What the editor opens at `spot`: the folder, or this machine's file
    /// itself. An editor's form for another machine takes folders only, so a
    /// file there opens the folder holding it.
    pub(super) fn edited_at(&self, spot: &Spot) -> Result<PathBuf, String> {
        match &spot.row {
            Some(row) if row.surface == Surface::File && spot.machine == *self.machines.local_id() => {
                row.folder.clone().map(|_| row.path.clone())
            }
            _ => self.folder_at(spot),
        }
    }

    /// The path "Copy path" copies at `spot`.
    pub(super) fn path_at(&self, spot: &Spot) -> Result<PathBuf, String> {
        spot.row.as_ref().map_or_else(|| self.folder_at(spot), |row| Ok(row.path.clone()))
    }

    /// The folder pinned or unpinned at `spot`: a pin's even while it is
    /// missing.
    pub(super) fn pinnable_at(&self, spot: &Spot) -> Result<PathBuf, String> {
        match &spot.row {
            Some(row) if row.surface != Surface::File => Ok(row.path.clone()),
            _ => self.folder_at(spot),
        }
    }

    fn pane_folder(&self, pane: PaneId) -> Option<PathBuf> {
        self.panes.get(&pane).and_then(|p| p.folder.as_deref().map(PathBuf::from))
    }

    /// The folder `spot` is about: the row's, else the pane's, else the
    /// focused pane's, else this machine's home.
    fn folder_at(&self, spot: &Spot) -> Result<PathBuf, String> {
        if let Some(row) = &spot.row {
            return row.folder.clone();
        }
        if let Some(pane) = spot.pane {
            return self.pane_folder(pane).ok_or_else(|| "this pane's folder isn't known yet".into());
        }
        let there = self.quick_focused_terminal().is_some() || spot.machine == *self.machines.local_id();
        there.then(|| self.focused_folder()).flatten().ok_or_else(|| "this pane's folder isn't known yet".into())
    }

    /// The focused pane, if it shows a terminal.
    fn quick_focused_terminal(&self) -> Option<&crate::model::pane::Pane> {
        self.panes.get(&self.layout.focused()?)
    }

    /// The session `spot` is about: its pane's, else the focused pane's.
    pub(super) fn session_at(&self, spot: &Spot) -> Result<crate::model::chat::ChatKey, String> {
        if let Some(pane) = spot.pane {
            let p = self.panes.get(&pane).ok_or("there's no terminal's session here: focus one of its panes")?;
            let session = p.session.clone().ok_or("there's no terminal's session here: focus one of its panes")?;
            return Ok(crate::model::chat::ChatKey { machine: p.machine.clone(), session });
        }
        self.chat_key_here().ok_or_else(|| "there's no terminal's session here: focus one of its panes".into())
    }
}
