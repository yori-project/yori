//! Whether a quick action can run where it is, or why not. Asked when it is
//! drawn and again when it is pressed; it changes nothing.

use super::super::Workspace;
use super::spot::Spot;
use crate::model::catalog::{Entry, Kind};
use crate::model::layout::Axis;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Agent, Builtin, Does, Panel, Surface};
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
            Does::Snippet { id, .. } => match self.snippets.find(id) {
                Some(_) => self.starts_nothing(spot).map(Dimmed::from),
                None => Some(format!("Snippet '{id}' not found").into()),
            },
            Does::Agent { agent, .. } => self.starts_no_agent(agent, spot),
            Does::Panel(panel) => self.panel_refused(*panel, spot).map(Dimmed::from),
            Does::Extension(_) => {
                (!crate::panel::SUPPORTED).then(|| "Extensions is unavailable in this build".to_string().into())
            }
            Does::Builtin(builtin) => self.builtin_refused(*builtin, spot).map(Dimmed::from),
        }
    }

    /// Why no terminal can be opened at `spot`.
    fn starts_nothing(&self, spot: &Spot) -> Option<String> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(why);
        }
        match &spot.row {
            Some(row) => row.folder.as_ref().err().cloned(),
            None => self.takes_no_tab(),
        }
    }

    /// Why the focused pane's session takes no new tab from this app.
    fn takes_no_tab(&self) -> Option<String> {
        let place = self.layout.focused().and_then(|p| self.place_of_pane(p))?;
        if self.machine_keeps(place) && self.role(place) == yori_client::Role::Viewer {
            return Some("viewers can't change this session".into());
        }
        self.editable(place).err()
    }

    fn starts_no_agent(&self, agent: &Agent, spot: &Spot) -> Option<Dimmed> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(why.into());
        }
        if let Err(dimmed) = self.agent_at(agent, &spot.machine) {
            return Some(dimmed);
        }
        self.starts_nothing(spot).map(Dimmed::from)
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
        match panel {
            Panel::Changes => match &spot.row {
                Some(row) => self.refused_on(&spot.machine).or_else(|| row.folder.as_ref().err().cloned()),
                None => self.changes_refused(),
            },
            Panel::Worktrees => self.worktrees_refused(&spot.machine),
            Panel::Folders => self.owned_machine(spot.machine.as_str(), "browses").err(),
            Panel::History => match self.focused_session() {
                Ok(key) => self.history_refused(&key.machine),
                Err(why) => Some(why),
            },
            Panel::Chat => self.focused_session().err(),
            Panel::Agents | Panel::Settings => None,
        }
    }

    fn builtin_refused(&self, builtin: Builtin, spot: &Spot) -> Option<String> {
        match builtin {
            Builtin::NewTerminal => self.starts_nothing(spot),
            Builtin::OpenEditor => self.edited_at(spot).err().or_else(|| self.usable_editor(&spot.machine).err()),
            Builtin::CopyPath => self.path_at(spot).err(),
            Builtin::PinToggle => self.refused_on(&spot.machine).or_else(|| self.pinnable_at(spot).err()),
            Builtin::SplitDown => self.takes_no_tab().or_else(|| self.split_check(Axis::Down).err()),
            Builtin::KeepTerminal => self.keep_check().err(),
            Builtin::Find => self.focused_terminal().is_none().then(|| "there's no terminal to find in".into()),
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

    /// The folder `spot` is about: the row's, else the focused pane's, else
    /// this machine's home.
    fn folder_at(&self, spot: &Spot) -> Result<PathBuf, String> {
        if let Some(row) = &spot.row {
            return row.folder.clone();
        }
        let there = self.focused_terminal().is_some() || spot.machine == *self.machines.local_id();
        there.then(|| self.focused_folder()).flatten().ok_or_else(|| "this pane's folder isn't known yet".into())
    }

    /// The focused pane, if it shows a terminal.
    fn focused_terminal(&self) -> Option<&crate::model::pane::Pane> {
        self.panes.get(&self.layout.focused()?)
    }

    /// The focused pane's session.
    pub(super) fn focused_session(&self) -> Result<crate::model::chat::ChatKey, String> {
        self.chat_key_here().ok_or_else(|| "there's no terminal's session here: focus one of its panes".into())
    }
}
