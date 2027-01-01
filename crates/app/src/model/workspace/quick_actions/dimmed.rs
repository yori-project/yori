//! Whether a quick action can run where it is, or why not. Asked when it is
//! drawn and again when it is pressed; it changes nothing.

use super::super::Workspace;
use super::spot::Spot;
use crate::model::catalog::{Entry, Kind};
use crate::model::layout::{Axis, PaneId};
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Agent, Builtin, Does, Opens, Panel, Surface};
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
                Some(snippet) => self.plan_quick_snippet(snippet, *runs, spot).err(),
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
                .is_some_and(|a| !a.definition.does.is_group() && self.action_included_at(&a.definition, spot)),
            _ => true,
        });
        (!any_shown).then(|| format!("Group has no actions on {}", spot.on))
    }

    pub(super) fn opens_refused(&self, opens: Opens, pane: PaneId, spot: &Spot) -> Option<String> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(self.languages.show(&why).text().to_owned());
        }
        match opens {
            Opens::NewTab => self.pane_takes_no_tab(pane),
            Opens::SplitRight => self.pane_takes_no_tab(pane).or_else(|| self.pane_split_check(pane, Axis::Right)),
            Opens::SplitDown => self.pane_takes_no_tab(pane).or_else(|| self.pane_split_check(pane, Axis::Down)),
        }
    }

    pub(super) fn pane_takes_no_tab(&self, pane: PaneId) -> Option<String> {
        let place = self.place_of_pane(pane)?;
        if self.machine_keeps(place) && self.role(place) == yori_client::Role::Viewer {
            return Some("viewers can't change this session".into());
        }
        self.editable(place).err().map(|why| self.languages.show(&why).text().to_owned())
    }

    fn pane_split_check(&self, pane: PaneId, axis: Axis) -> Option<String> {
        if self.layout.stored_focus() == Some(pane) {
            return self.split_check(axis).err().map(|why| self.languages.show(&why).text().to_owned());
        }
        None
    }

    fn new_terminal_refused(&self, spot: &Spot) -> Option<String> {
        let target = match self.agent_target_machine(spot) {
            Ok(m) => m,
            Err(dimmed) => return Some(dimmed.why),
        };
        if let Err(why) = self.reachable(&target) {
            return Some(self.languages.show(&why).text().to_owned());
        }
        if target != spot.machine {
            return None;
        }
        self.starts_nothing(spot)
    }

    /// Why no terminal can be opened at `spot`.
    pub(super) fn starts_nothing(&self, spot: &Spot) -> Option<String> {
        if let Err(why) = self.reachable(&spot.machine) {
            return Some(self.languages.show(&why).text().to_owned());
        }
        match (&spot.row, spot.pane) {
            (Some(row), _) if row.surface == Surface::Machine => None,
            (Some(row), _) => row.folder.as_ref().err().cloned(),
            (None, Some(pane)) => self.pane_takes_no_tab(pane),
            (None, None) => self.takes_no_tab(),
        }
    }

    /// Why the focused pane's session takes no new tab from this app.
    fn takes_no_tab(&self) -> Option<String> {
        let pane = self.chosen_pane()?;
        self.pane_takes_no_tab(pane)
    }

    /// Effective machine for an agent quick action at `spot`.
    pub(super) fn agent_target_machine(&self, spot: &Spot) -> Result<MachineId, Dimmed> {
        if spot.row.is_some() {
            return Ok(spot.machine.clone());
        }
        let base = if spot.pane.is_none() && !spot.new_tab_menu {
            self.machines
                .starred_now()
                .map(|m| m.id.clone())
                .map_err(|why| self.languages.show(&why).text().to_owned())?
        } else {
            spot.machine.clone()
        };
        self.effective_spot_machine(&base)
    }

    /// Whether `def` passes its `machines` filter at `spot`, resolving non-row
    /// agent and new-terminal actions against their effective target machine.
    pub(super) fn action_included_at(&self, def: &crate::model::quick_actions::Definition, spot: &Spot) -> bool {
        if !matches!(def.does, Does::Agent { .. } | Does::Builtin(Builtin::NewTerminal)) || spot.row.is_some() {
            return def.machines.include(&spot.on);
        }
        let target_name = match self.agent_target_machine(spot) {
            Ok(m) if m == spot.machine => spot.on.as_str(),
            Ok(m) => self.machine_view(&m).map(|v| v.name.as_str()).unwrap_or(""),
            Err(_) if self.machines.local_launch_blocked() => {
                self.sandbox.machine_id().and_then(|id| self.machine_view(&id)).map(|v| v.name.as_str()).unwrap_or("")
            }
            Err(_) => spot.on.as_str(),
        };
        def.machines.include(target_name)
    }

    fn starts_no_agent(&self, agent: &Agent, opens: Opens, spot: &Spot) -> Option<Dimmed> {
        let target = match self.agent_target_machine(spot) {
            Ok(m) => m,
            Err(dimmed) => return Some(dimmed),
        };
        if let Err(why) = self.reachable(&target) {
            return Some(self.languages.show(&why).text().to_owned().into());
        }
        if let Err(dimmed) = self.agent_at(agent, &target) {
            return Some(dimmed);
        }
        if target != spot.machine {
            return None;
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
            Panel::Changes => self.changes_panel_refused(spot),
            Panel::Worktrees => self.worktrees_refused(&spot.machine).map(said),
            Panel::Folders => self.owned_machine(spot.machine.as_str()).err().map(said),
            Panel::History => match self.session_at(spot) {
                Ok(key) => self.history_refused(&key.machine).map(said),
                Err(why) => Some(why),
            },
            Panel::Chat => self.session_at(spot).err(),
            Panel::Agents | Panel::Settings => None,
            Panel::RemoteDesktop => self.remote_desktop_refused(&spot.machine),
        }
    }

    fn remote_desktop_refused(&self, machine: &MachineId) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        if *machine == *self.machines.local_id() {
            return Some("only available on remote machines".into());
        }
        self.owned_machine(machine.as_str()).err().map(said).or_else(|| self.reachable(machine).err().map(said))
    }

    fn changes_panel_refused(&self, spot: &Spot) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        if let Some(row) = &spot.row {
            return self.refused_on(&spot.machine).map(said).or_else(|| row.folder.as_ref().err().cloned());
        }
        if let Some(pane) = spot.pane {
            return self
                .refused_on(&spot.machine)
                .map(said)
                .or_else(|| self.pane_folder(pane).is_none().then(|| "this pane's folder isn't known yet".into()));
        }
        if spot.new_tab_menu && self.resolved_action_pane(spot).is_none() {
            return Some(format!("there's no focused terminal on {}", spot.on));
        }
        self.changes_refused().map(said)
    }

    fn builtin_refused(&self, builtin: Builtin, spot: &Spot) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        match builtin {
            Builtin::NewTerminal => self.new_terminal_refused(spot),
            Builtin::OpenEditor => {
                self.edited_at(spot).err().or_else(|| self.usable_editor(&spot.machine).err().map(said))
            }
            Builtin::CopyPath => self.path_at(spot).err(),
            Builtin::PinToggle => self.refused_on(&spot.machine).map(said).or_else(|| self.pinnable_at(spot).err()),
            Builtin::SplitDown => self.split_down_refused(spot),
            Builtin::KeepTerminal => self.keep_terminal_refused(spot),
            Builtin::Find => self.find_refused(spot),
        }
    }

    fn keep_terminal_refused(&self, spot: &Spot) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        if spot.pane.is_some() {
            return self.reachable(&spot.machine).err().map(said);
        }
        if spot.new_tab_menu && self.resolved_action_pane(spot).is_none() {
            return Some(format!("there's no focused terminal on {}", spot.on));
        }
        self.keep_check().err().map(said)
    }

    fn find_refused(&self, spot: &Spot) -> Option<String> {
        if spot.new_tab_menu {
            return self
                .resolved_action_pane(spot)
                .is_none()
                .then(|| format!("there's no focused terminal on {}", spot.on));
        }
        (spot.pane.is_none() && self.quick_focused_terminal().is_none())
            .then(|| "there's no terminal to find in".into())
    }

    fn split_down_refused(&self, spot: &Spot) -> Option<String> {
        let said = |s: crate::language::Said| self.languages.show(&s).text().to_owned();
        if let Some(pane) = self.resolved_action_pane(spot) {
            if self.machines.local_launch_blocked() && &spot.machine == self.machines.local_id() {
                return Some(said(crate::language::messages::sandbox::not_ready().into()));
            }
            return self.opens_refused(Opens::SplitDown, pane, spot);
        }
        if spot.new_tab_menu {
            return Some(format!("there's no focused terminal on {}", spot.on));
        }
        self.takes_no_tab().or_else(|| self.split_check(Axis::Down).err().map(said))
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
    pub(super) fn folder_at(&self, spot: &Spot) -> Result<PathBuf, String> {
        if let Some(row) = &spot.row {
            return row.folder.clone();
        }
        if let Some(pane) = spot.pane {
            return self.pane_folder(pane).ok_or_else(|| "this pane's folder isn't known yet".into());
        }
        if spot.new_tab_menu {
            return self.new_tab_menu_folder(spot);
        }
        let there = self.quick_focused_terminal().is_some() || spot.machine == *self.machines.local_id();
        there.then(|| self.focused_folder()).flatten().ok_or_else(|| "this pane's folder isn't known yet".into())
    }

    fn new_tab_menu_folder(&self, spot: &Spot) -> Result<PathBuf, String> {
        if let Some(pane) = self.resolved_action_pane(spot)
            && let Some(folder) = self.pane_folder(pane).filter(|f| f.is_absolute())
        {
            return Ok(folder);
        }
        if spot.machine == *self.machines.local_id()
            && !self.machines.local_launch_blocked()
            && let Some(home) = self.home.clone()
        {
            return Ok(home);
        }
        Err("this pane's folder isn't known yet".into())
    }

    /// The focused pane, if it shows a terminal.
    fn quick_focused_terminal(&self) -> Option<&crate::model::pane::Pane> {
        self.panes.get(&self.keyboard_pane()?)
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
