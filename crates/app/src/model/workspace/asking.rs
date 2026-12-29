//! Where there is room to ask something about a pane: over what a person can
//! see of it, or, for want of room there, in the middle of the window.

use super::Workspace;
use crate::model::layout::{PaneId, Rect};

/// How wide what is asked over has to be, and how far its foot is from the
/// window's top, for the question to be read whole.
const ROOM_TO_ASK: (f32, f32) = (160.0, 170.0);

impl Workspace {
    /// What of `pane` something can be asked over: a terminal's cells, or all
    /// of another view, where they are in the window.
    pub fn room_to_ask_in(&self, pane: PaneId) -> Option<Rect> {
        let (_, rect) = self.pane_rects().into_iter().find(|(id, _)| *id == pane)?;
        let is_terminal = self.panes.contains_key(&pane);
        let part = if is_terminal { self.win().geometry?.terminal_rect(rect) } else { rect };
        self.placement().part_in_view(pane, part).filter(has_room)
    }

    /// Where over the panes something about none of them can be asked.
    pub fn room_to_ask(&self) -> Option<Rect> {
        let insides = self.win().geometry?.insides();
        self.placement().panes_in_view(&insides).filter(has_room)
    }

    /// The panes of the tab shown that someone asks to drive, but for those
    /// behind a zoomed one, which wait until it is zoomed back.
    pub fn panes_asked_for(&self) -> Vec<PaneId> {
        if self.several_groups() {
            let mut asked = Vec::new();
            for (pane, _) in self.pane_rects() {
                if self.is_asked_for(pane) && !asked.contains(&pane) {
                    asked.push(pane)
                }
            }
            return asked;
        }
        let zoomed = self.zoomed_pane();
        let mut panes = self.layout.active().map(|tab| tab.root.panes()).unwrap_or_default();
        panes.retain(|pane| zoomed.is_none_or(|zoomed| zoomed == *pane) && self.is_asked_for(*pane));
        panes
    }

    /// The pane whose driver's card is in the middle of the window: the first
    /// asked for that has no room for its own.
    pub fn asked_for_without_room(&self) -> Option<PaneId> {
        self.panes_asked_for().into_iter().find(|pane| self.room_to_ask_in(*pane).is_none())
    }

    pub(super) fn is_asked_for(&self, pane: PaneId) -> bool {
        self.panes.get(&pane).is_some_and(|pane| !pane.askers().is_empty())
    }
}

fn has_room(area: &Rect) -> bool {
    area.w >= ROOM_TO_ASK.0 && area.bottom() >= ROOM_TO_ASK.1
}
