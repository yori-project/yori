//! A menu and its command must agree on the session, machine and folder.

use super::super::Workspace;
use crate::language::{Said, messages::refusals};
use crate::model::machines::{MachineId, Place};
use crate::model::run::Run;
use std::path::PathBuf;
use yori_client::TabId;

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) enum Destination {
    New(MachineId),
    Session { place: Place, folder: Option<PathBuf>, after: Option<TabId> },
}

impl Destination {
    pub(in super::super) fn machine(&self) -> &MachineId {
        match self {
            Self::New(machine) => machine,
            Self::Session { place, .. } => &place.machine,
        }
    }
}

impl Workspace {
    /// A terminal block belongs to its own session but has no tab to
    /// insert after. A hidden host or a window without a terminal uses the star.
    pub(in super::super) fn tab_destination(&self) -> Result<Destination, Said> {
        let Some(pane) = self.chosen_pane().filter(|p| self.panes.contains_key(p)) else {
            return Ok(Destination::New(self.machines.starred_now()?.id.clone()));
        };
        let place = self.place_of_pane(pane).ok_or_else(refusals::no_machine_for_tab)?;
        if self.machines.local_launch_blocked() && &place.machine == self.machines.local_id() {
            return Ok(Destination::New(self.machines.starred_now()?.id.clone()));
        }
        self.pane_tab_destination(pane)
    }

    fn pane_tab_destination(&self, pane: crate::model::layout::PaneId) -> Result<Destination, Said> {
        let place = self.place_of_pane(pane).ok_or_else(refusals::no_machine_for_tab)?;
        let after = self.layout.tab_of(pane).and_then(|tab| self.tab_key(tab.id));
        if after.is_none() {
            let shown = &self.panes[&pane];
            let listed = shown.terminal.as_ref().and_then(|id| self.listed_terminal(&place.machine, id));
            if listed.is_none_or(|(session, _)| session != place.session) || self.strip.hidden.contains(place) {
                return Err(refusals::no_machine_for_tab().into());
            }
        }
        Ok(Destination::Session { place: place.clone(), folder: self.focused_folder(), after })
    }

    pub(in super::super) fn new_tab_in_session(&mut self, run: Run) -> Result<(), Said> {
        self.launch_tab(self.tab_destination()?, run)
    }

    /// Open a new tab in the focused session when it already belongs to
    /// `machine` (preserving its planned folder even when implicit launches
    /// avoid local), otherwise open a new session on `machine`. Propagates an
    /// invalid destination on `machine` rather than falling back to home.
    pub(in super::super) fn new_tab_in_focused_session_for(
        &mut self,
        machine: MachineId,
        run: Run,
    ) -> Result<(), Said> {
        if let Some(pane) = self.chosen_pane().filter(|p| self.panes.get(p).is_some_and(|pane| pane.machine == machine))
        {
            return self.launch_tab(self.pane_tab_destination(pane)?, run);
        }
        self.new_session_on(machine, run).map(drop)
    }

    /// The machine a new tab opens on: the chosen pane's, else the starred one (⌘N's).
    pub(in super::super) fn new_tab_machine(&self) -> Option<MachineId> {
        let block_local = self.machines.local_launch_blocked();
        let pane = self.chosen_pane().filter(|p| self.settings_tab != Some(*p)).and_then(|p| self.panes.get(&p));
        match pane.filter(|p| !(block_local && &p.machine == self.machines.local_id())) {
            Some(p) => Some(p.machine.clone()),
            None => self.machines.starred_now().ok().map(|m| m.id.clone()),
        }
    }

    /// Confirm the live new-tab destination still matches `machine`, or say why it changed.
    pub(in super::super) fn ensure_new_tab_machine(&mut self, machine: &MachineId) -> Result<(), String> {
        if self.new_tab_machine().as_ref() == Some(machine) {
            return Ok(());
        }
        let said: Said = crate::language::messages::sandbox::target_machine_changed().into();
        self.say(said.clone());
        Err(self.languages.show(&said).text().to_owned())
    }

    pub(in super::super) fn launch_tab(&mut self, destination: Destination, run: Run) -> Result<(), Said> {
        match destination {
            Destination::New(machine) => self.new_session_on(machine, run),
            Destination::Session { place, folder, after } => self.new_tab_after(place, folder, after, run),
        }
        .map(drop)
    }
}
