//! Dragging owned machine rows in the sidebar to reorder them: computes the
//! live insertion slot and 2 px accent drop line while dragging, and applies
//! `Machines::move_row` on release.

use super::{App, Drag};
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::ui::scene::{Scene, Target};

/// Drop target for a dragged machine: target `owned()` index and horizontal
/// accent line rect drawn in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MachineDrop {
    pub(super) to: usize,
    pub(super) line: Rect,
}

impl App {
    /// Update the live sidebar drop line while a machine row is being dragged.
    pub(super) fn machine_dragged(&mut self, x: f32, y: f32) {
        let (id, from, moved) = match &self.ui().drag {
            Some(Drag::Machine(id, from, moved)) => (id.clone(), *from, *moved),
            _ => return,
        };
        if &id == self.workspace.machines.local_id() {
            return;
        }
        if !moved && (x - from.0).hypot(y - from.1) <= super::pointer_down::DRAG_THRESHOLD {
            return;
        }
        let drop = machine_drop(&self.ui().scene, &self.workspace, &id, (x, y));
        self.ui_mut().pin_line = drop.map(|d| d.line);
        self.ui_mut().drag = Some(Drag::Machine(id, from, true));
        self.redraw();
    }

    /// Persist a reorder only when released in a visible machine list.
    pub(super) fn machine_dropped(&mut self, id: &MachineId, x: f32, y: f32) {
        if let Some(drop) = machine_drop(&self.ui().scene, &self.workspace, id, (x, y))
            && self.workspace.machines.move_row(id, drop.to)
        {
            self.workspace.layout_changed = true;
        }
        self.ui_mut().pin_line = None;
        self.redraw();
    }
}

/// Copies of a list scroll independently. Only the one under the pointer
/// contributes headers, including when it floats over another list.
pub(super) fn machine_drop(
    scene: &Scene,
    workspace: &crate::model::workspace::Workspace,
    dragged: &MachineId,
    at: (f32, f32),
) -> Option<MachineDrop> {
    let place = scene.places.at(at)?;
    let view = scene.places.list_view(place, place.open()?);
    let from = workspace.machines.owned().position(|m| &m.id == dragged)?;
    if from == 0 || !view.contains(at.0, at.1) {
        return None;
    }
    let mut headers: Vec<(MachineId, Rect, usize)> = scene
        .hits
        .iter()
        .filter(|h| h.node.as_ref() == Some(&place.id))
        .filter_map(|h| match &h.target {
            Target::Machine(m) if h.rect.h > 0.0 => {
                let idx = workspace.machines.owned().position(|o| &o.id == m)?;
                Some((m.clone(), h.rect, idx))
            }
            _ => None,
        })
        .collect();
    headers.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    headers.dedup_by(|a, b| a.0 == b.0);
    let mut drop = compute_slot(&headers, from, at.1)?;
    drop.line.y = drop.line.y.min(view.bottom() - drop.line.h).max(view.y);
    drop.line = drop.line.shared(view);
    Some(drop)
}

fn compute_slot(headers: &[(MachineId, Rect, usize)], from: usize, y: f32) -> Option<MachineDrop> {
    let movable: Vec<&(MachineId, Rect, usize)> = headers.iter().filter(|(_, _, idx)| *idx >= 1).collect();
    if movable.len() < 2 {
        return None;
    }
    for entry in &movable {
        let (_, rect, idx) = entry;
        let mid = rect.y + rect.h / 2.0;
        if y < mid {
            return drop_if_moves(from, *idx, Rect::new(rect.x, rect.y - 2.0, rect.w, 2.0));
        }
    }
    let (_, last_rect, last_idx) = movable.last()?;
    drop_if_moves(from, last_idx + 1, Rect::new(last_rect.x, last_rect.bottom() + 2.0, last_rect.w, 2.0))
}

fn drop_if_moves(from: usize, to: usize, line: Rect) -> Option<MachineDrop> {
    if to == from || to == from + 1 {
        return None;
    }
    Some(MachineDrop { to, line })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdr(id: &str, y: f32, idx: usize) -> (MachineId, Rect, usize) {
        (MachineId::new(id), Rect::new(12.0, y, 200.0, 28.0), idx)
    }

    #[test]
    fn computes_slots_between_movable_machines_and_suppresses_noops() {
        let headers = vec![hdr("local", 40.0, 0), hdr("sb", 80.0, 1), hdr("a", 160.0, 2), hdr("b", 240.0, 3)];
        // Dragging "b" (idx 3) above "sb" (idx 1) drops at slot 1, right above "sb".
        let d = compute_slot(&headers, 3, 75.0).unwrap();
        assert_eq!(d.to, 1);
        assert_eq!(d.line.y, 78.0);
        // Dragging "b" (idx 3) between "sb" and "a" drops at slot 2, right above "a".
        let d = compute_slot(&headers, 3, 150.0).unwrap();
        assert_eq!(d.to, 2);
        assert_eq!(d.line.y, 158.0);
        // Dragging "b" (idx 3) onto itself or past end is a no-op.
        assert!(compute_slot(&headers, 3, 245.0).is_none());
        assert!(compute_slot(&headers, 3, 300.0).is_none());
        // Dragging "sb" (idx 1) past "b" drops at slot 4.
        let d = compute_slot(&headers, 1, 280.0).unwrap();
        assert_eq!(d.to, 4);
        assert_eq!(d.line.y, 270.0);
    }
}
