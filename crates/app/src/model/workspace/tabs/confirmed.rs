use super::super::Workspace;
use crate::model::layout::PaneId;
use crate::model::machines::{MachineId, Place};
use crate::model::structure::STab;
use yori_client::{Size, TerminalId};

/// Request to start a native conversation fork in a new private tab.
#[derive(Debug, Clone, PartialEq)]
pub struct ForkRequest {
    /// The machine that owns both terminals.
    pub machine: MachineId,
    /// The new tab's provisional pane.
    pub pane: PaneId,
    /// The stable source terminal ID on that machine.
    pub terminal: TerminalId,
    /// The new pane's size in cells.
    pub size: Size,
    /// Whether to keep the new terminal.
    pub keep: bool,
}

impl Workspace {
    pub(super) fn confirmed_start(&mut self, place: &Place) {
        if self.place_session(place).is_none() {
            self.strip.confirmed.insert(place.clone());
        }
    }

    pub(super) fn places_to_draw(&mut self) -> Vec<(Place, Vec<STab>)> {
        let listed: Vec<Place> = self
            .machines
            .list
            .iter()
            .chain(self.forgotten.values())
            .flat_map(|machine| {
                machine.sessions.iter().map(|session| Place::new(machine.id.clone(), session.id.clone()))
            })
            .collect();
        let pending: Vec<Place> = self.strip.pending.iter().map(|edit| edit.place.clone()).collect();
        let own = &self.strip.own;
        self.strip.confirmed.retain(|place| {
            !listed.contains(place)
                && (pending.contains(place) || own.get(place).is_some_and(|layout| !layout.tabs.is_empty()))
        });
        let mut places = listed;
        for place in pending.iter().chain(&self.strip.confirmed) {
            if !places.contains(place) {
                places.push(place.clone());
            }
        }
        places.into_iter().map(|place| (place.clone(), self.shown_tabs(&place))).collect()
    }
}
