//! Why a quick action can't go somewhere, said while it is dragged there and
//! where it could be added.

use crate::model::quick_actions::{Does, Landing, Lifted, MAX_ACTIONS, MAX_PLACED, Placed, QuickActions, Surface};

/// Why a place doesn't take a quick action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// It is a group, and so is the place.
    GroupInGroup,
    /// It acts on a terminal's pane, and the place is a sidebar row.
    NeedsPane,
    /// The place called this has it.
    Already(String),
    /// The place called this has the most it can.
    Full(String),
    /// There can't be another action, so no new group.
    NoMoreActions,
    /// It, or the place, isn't there any more.
    Gone,
}

impl Refusal {
    /// It, in a few words.
    pub fn words(&self) -> String {
        match self {
            Refusal::GroupInGroup => "Groups can't go inside groups".into(),
            Refusal::NeedsPane => "Works in a terminal's pane only".into(),
            Refusal::Already(place) => format!("Already in {place}"),
            Refusal::Full(place) => format!("{place} is full ({MAX_PLACED})"),
            Refusal::NoMoreActions => format!("There can be {MAX_ACTIONS} quick actions: delete one first"),
            Refusal::Gone => "It isn't there any more".into(),
        }
    }
}

impl QuickActions {
    /// Why `lifted` can't join `surface`, or its group `parent`; none where it
    /// can, and where it is already an entry of that list.
    pub fn why_not(&self, surface: Surface, lifted: &Lifted, parent: Option<&str>) -> Option<Refusal> {
        let placed = lifted.placed();
        if parent.is_some() && self.is_group(placed) {
            return Some(Refusal::GroupInGroup);
        }
        if surface.is_row() && self.needs_pane(placed) {
            return Some(Refusal::NeedsPane);
        }
        if lifted.row().is_some_and(|r| r.parent.as_deref() == parent) {
            return None;
        }
        let place = || self.place_name(surface, parent);
        let list = self.items(surface, parent);
        if list.contains(placed) {
            return Some(Refusal::Already(place()));
        }
        (list.len() >= MAX_PLACED).then(|| Refusal::Full(place()))
    }

    /// Why `lifted` can't go where `landing` says, if it can't.
    pub fn why_not_land(&self, surface: Surface, lifted: &Lifted, landing: &Landing) -> Option<Refusal> {
        if lifted.row().is_some_and(|row| !self.has_row(surface, row)) {
            return Some(Refusal::Gone);
        }
        match landing {
            Landing::Away => None,
            Landing::At(slot) => self.why_not(surface, lifted, slot.parent.as_deref()),
            Landing::Onto(target) => self.why_not_onto(surface, lifted, target),
        }
    }

    fn why_not_onto(&self, surface: Surface, lifted: &Lifted, target: &Placed) -> Option<Refusal> {
        if self.is_group(lifted.placed()) || self.is_group(target) {
            return Some(Refusal::GroupInGroup);
        }
        if surface.is_row() && self.needs_pane(lifted.placed()) {
            return Some(Refusal::NeedsPane);
        }
        if lifted.placed() == target {
            return Some(Refusal::Already(self.place_name(surface, None)));
        }
        if !self.items(surface, None).contains(target) {
            return Some(Refusal::Gone);
        }
        (self.actions.len() >= MAX_ACTIONS).then_some(Refusal::NoMoreActions)
    }

    /// What `surface`, or its group `parent`, is called.
    pub fn place_name(&self, surface: Surface, parent: Option<&str>) -> String {
        let group = parent
            .and_then(|p| self.find(p))
            .map(|a| if a.definition.label.is_empty() { "group".into() } else { a.definition.label.clone() });
        group.unwrap_or_else(|| surface.label().into())
    }

    /// Whether `placed` acts on a terminal's pane, so a sidebar row can't
    /// have it.
    pub fn needs_pane(&self, placed: &Placed) -> bool {
        match placed {
            Placed::Action(_) => self.own(placed).is_some_and(|a| a.definition.does.needs_pane()),
            Placed::Builtin(builtin) => Does::Builtin(*builtin).needs_pane(),
            Placed::Panel(panel) => Does::Panel(*panel).needs_pane(),
            Placed::FavouriteAgent | Placed::Agent(_) | Placed::Snippet(_) | Placed::Extension(_) => false,
        }
    }
}
