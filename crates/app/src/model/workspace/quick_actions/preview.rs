//! Settings → Quick actions unplaced-item listing ("Not on this surface") and
//! live-preview button resolution with the active draft overlaid.

use super::super::Workspace;
use super::button::QuickButton;
use super::spot::{PressedAt, Spot};
use crate::model::quick_actions::{Action, Builtin, Placed, Surface};

const BUILTINS: [Placed; 8] = [
    Placed::FavouriteAgent,
    Placed::Builtin(Builtin::NewTerminal),
    Placed::Builtin(Builtin::OpenEditor),
    Placed::Builtin(Builtin::CopyPath),
    Placed::Builtin(Builtin::PinToggle),
    Placed::Builtin(Builtin::SplitDown),
    Placed::Builtin(Builtin::KeepTerminal),
    Placed::Builtin(Builtin::Find),
];

impl Workspace {
    /// Items compatible with `surface` that are not currently placed on it
    /// ("Not on this surface" section, M5v open question 8A).
    pub fn unplaced_for(&self, surface: Surface) -> Vec<Placed> {
        let placed = self.quick_actions.file.surfaces.list(surface);
        let mut out = Vec::new();
        for action in &self.quick_actions.file.actions {
            let entry = Placed::Action(action.handle.clone());
            if !placed.contains(&entry) && !(surface.is_row() && action.definition.does.needs_pane()) {
                out.push(entry);
            }
        }
        for b in BUILTINS {
            let needs_pane = matches!(b, Placed::Builtin(Builtin::SplitDown | Builtin::KeepTerminal | Builtin::Find));
            if !placed.contains(&b) && !(surface.is_row() && needs_pane) {
                out.push(b);
            }
        }
        out
    }

    /// Actions and built-ins eligible to be added to a quick action group
    /// (every non-group user action except `editing_handle`, plus every built-in).
    pub fn group_candidates(&self, editing_handle: Option<&str>) -> Vec<Placed> {
        let mut out = Vec::new();
        for action in &self.quick_actions.file.actions {
            if action.definition.does.is_group() {
                continue;
            }
            if editing_handle.is_some_and(|h| h == action.handle) {
                continue;
            }
            out.push(Placed::Action(action.handle.clone()));
        }
        out.extend(BUILTINS);
        out
    }

    /// Resolve the preview icon [`ActionLook`] for any `item` (placed or
    /// unplaced) without recomputing a whole surface list.
    pub fn preview_look_of(&self, item: &Placed) -> Option<super::button::ActionLook> {
        let spot = self.spot(&PressedAt::NewTabMenu(self.preview_machine()))?;
        self.preview_button_for(item, &self.quick_actions.file.actions, &spot).map(|b| b.look)
    }

    /// Resolve preview buttons for `surface` with the active draft overlaid
    /// (live preview strip in Settings → Quick actions).
    pub fn preview_quick_buttons(&self, surface: Surface) -> Vec<QuickButton> {
        let machine = self.preview_machine();
        let spot = self.spot(&PressedAt::NewTabMenu(machine)).expect("machine spot");
        let mut actions = self.quick_actions.file.actions.clone();
        let mut list = self.quick_actions.file.surfaces.list(surface).to_vec();
        if let Some(draft) = &self.quick_actions.draft
            && let Some(preview) = draft.preview_action()
        {
            overlay_draft_preview(&mut actions, &mut list, preview, draft.surfaces.contains(&surface));
        }
        list.iter().filter_map(|placed| self.preview_button_for(placed, &actions, &spot)).collect()
    }

    fn preview_button_for(&self, placed: &Placed, actions: &[Action], spot: &Spot) -> Option<QuickButton> {
        match placed {
            Placed::Action(id) => {
                let action = actions.iter().find(|a| a.handle == *id)?;
                let look = self.look_of(&action.definition.does, spot);
                Some(QuickButton {
                    placed: placed.clone(),
                    name: action.definition.label.clone(),
                    tip: crate::language::Said::AsSent(action.definition.label.clone()),
                    look,
                    dimmed: None,
                    lit: false,
                    does: action.definition.does.clone(),
                    command: None,
                })
            }
            _ => self.button_at(placed, spot),
        }
    }
}

fn overlay_draft_preview(actions: &mut Vec<Action>, list: &mut Vec<Placed>, preview: Action, wants: bool) {
    let entry = Placed::Action(preview.handle.clone());
    if let Some(slot) = actions.iter_mut().find(|a| a.handle == preview.handle) {
        *slot = preview;
    } else {
        actions.push(preview);
    }
    if wants && !list.contains(&entry) {
        list.push(entry);
    } else if !wants {
        list.retain(|p| p != &entry);
    }
}
