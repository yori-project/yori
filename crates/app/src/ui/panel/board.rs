//! Card drags stay in their native panel and generation.
use super::*;
use crate::panel::protocol::{Component, List};

fn board(panel: &Panel) -> Option<(&[List], u16)> {
    let Stage::Ready(_, view) = &panel.stage else { return None };
    view.components.iter().find_map(|component| match component {
        Component::Board { lists, selected } => Some((lists.as_slice(), *selected)),
        _ => None,
    })
}
fn lane(lists: &[List], item: u16) -> Option<usize> {
    lists.iter().position(|list| list.items.iter().any(|i| i.id == item))
}
impl App {
    pub(super) fn board_key(&mut self, press: &KeyPress) -> bool {
        if press.mods.ctrl.is_none() {
            return false;
        }
        let delta = match press.chord_key() {
            Some("left") => -1,
            Some("right") => 1,
            _ => return false,
        };
        let panel = &self.workspace.win().panel;
        let Some((lists, item)) = board(panel) else { return false };
        if let Some(index) = lane(lists, item).and_then(|i| i.checked_add_signed(delta))
            && let Some(column) = lists.get(index).map(|l| l.id)
        {
            self.cancel_panel_composition();
            self.workspace.win_mut().panel.submit(Action::Move { item, column });
        }
        true
    }
    pub(super) fn panel_press(&mut self, hit: Hit) -> bool {
        if matches!(hit, Hit::Offer(_) | Hit::Send | Hit::Button(..)) {
            self.cancel_panel_composition();
            let panel = &mut self.workspace.win_mut().panel;
            if !panel.focused() {
                panel.select(Some(Field::Surface))
            }
        }
        match hit {
            Hit::Offer(scope) => self.offer(scope),
            Hit::Send => self.confirm_transfer(),
            Hit::Button(turn, id)
                if board(&self.workspace.win().panel).and_then(|(lists, _)| lane(lists, id)).is_some() =>
            {
                let panel = &mut self.workspace.win_mut().panel;
                panel.drag = Some((panel.generation, turn, id));
            }
            _ => return false,
        }
        true
    }
    pub(in crate::ui) fn panel_release(&mut self, button: MouseButton) -> bool {
        let Some((pressed, turn, item)) = self.workspace.win_mut().panel.drag.take() else { return false };
        self.redraw();
        if button != MouseButton::Left {
            return true;
        }
        let (x, y) = self.ui().pointer;
        let Some(Target::Panel(generation, hit)) = self.ui().scene.hit(x, y).map(|h| h.target.clone()) else {
            return true;
        };
        let panel = &self.workspace.win().panel;
        if pressed != generation || generation != panel.generation {
            return true;
        }
        let Some((lists, _)) = board(panel) else { return true };
        let column = match hit {
            Hit::Button(t, id) if id == item && t == turn => {
                self.panel_action(hit);
                return true;
            }
            Hit::Lane(id) => Some(id),
            Hit::Button(t, id) if t == turn => lane(lists, id).map(|i| lists[i].id),
            _ => None,
        };
        if let Some(column) = column {
            self.workspace.win_mut().panel.submit(Action::Move { item, column });
        }
        true
    }
}
