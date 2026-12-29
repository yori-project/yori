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
    /// insert after. Only a window without a terminal uses the star.
    pub(in super::super) fn tab_destination(&self) -> Result<Destination, Said> {
        let Some(pane) = self.chosen_pane().filter(|p| self.panes.contains_key(p)) else {
            return Ok(Destination::New(self.machines.starred_now()?.id.clone()));
        };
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

    pub(in super::super) fn check_menu_destination(&self) -> Result<(), String> {
        if let Some(menu) = &self.win().new_tab_menu
            && self.tab_destination().as_ref() != Ok(&menu.destination)
        {
            return Err(self.languages.show(&refusals::no_machine_for_tab().into()).text().to_owned());
        }
        Ok(())
    }

    pub(in super::super) fn new_tab_in_session(&mut self, run: Run) -> Result<(), Said> {
        self.launch_tab(self.tab_destination()?, run)
    }

    pub(in super::super) fn launch_tab(&mut self, destination: Destination, run: Run) -> Result<(), Said> {
        match destination {
            Destination::New(machine) => self.new_session_on(machine, run),
            Destination::Session { place, folder, after } => self.new_tab_after(place, folder, after, run),
        }
        .map(drop)
    }
}
