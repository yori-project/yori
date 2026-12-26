//! Pure drag-and-drop drop-zone math for Settings → Quick actions placed rows:
//! middle 50% of another row groups (`GroupOnto`), while the top/bottom 25%
//! edges (or dragging a group itself, which cannot nest) reorder (`Reorder`).

use super::Hit;
use crate::model::quick_actions::{Placed, Surface};
use crate::model::workspace::{MoveTo, QuickOp};
use crate::ui::App;
use crate::ui::scene::Target;

impl App {
    /// Finish a placed-row press or drag in Settings → Quick actions: click
    /// edits a user action, center drop groups onto the target row, and edge
    /// drop reorders (M9).
    pub(in crate::ui) fn quick_action_row_released(&mut self, surface: Surface, placed: Placed, moved: bool, y: f32) {
        if !moved {
            if let Placed::Action(id) = placed {
                self.open_quick_action_edit(&id);
            }
            self.redraw();
            return;
        }
        let rows: Vec<(Placed, f32, f32)> = self
            .ui()
            .scene
            .hits
            .iter()
            .filter_map(|h| match &h.target {
                Target::QuickActionsSettings(Hit::Row(p)) => Some((p.clone(), h.rect.y, h.rect.bottom())),
                _ => None,
            })
            .collect();
        let bands: Vec<RowBand<'_>> =
            rows.iter().map(|(p, top, bottom)| RowBand { placed: p, top: *top, bottom: *bottom }).collect();
        let dragged_is_group = matches!(&placed, Placed::Action(id) if self
            .workspace
            .quick_actions
            .file
            .find(id)
            .is_some_and(|a| a.definition.does.is_group()));
        match drag_drop_target(&bands, &placed, dragged_is_group, y) {
            Some(DropAction::GroupOnto(target)) => {
                self.workspace.quick_action_op(QuickOp::Group { surface, target, dragged: placed });
            }
            Some(DropAction::Reorder(dest)) => {
                self.workspace.quick_action_op(QuickOp::Move { surface, placed, to: MoveTo::Index(dest) });
            }
            None => {}
        }
        self.redraw();
    }
}

/// What releasing a dragged quick-action row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DropAction {
    /// Move the dragged row to this final 0-based index on the surface.
    Reorder(usize),
    /// Drop the dragged row onto `target` (creating a group or adding to it).
    GroupOnto(Placed),
}

/// Vertical span of one placed row in logical window coordinates.
#[derive(Debug, Clone, Copy)]
pub(super) struct RowBand<'a> {
    pub placed: &'a Placed,
    pub top: f32,
    pub bottom: f32,
}

impl RowBand<'_> {
    fn mid(self) -> f32 {
        (self.top + self.bottom) / 2.0
    }

    fn contains_center(self, y: f32) -> bool {
        let margin = (self.bottom - self.top) * 0.25;
        y >= self.top + margin && y <= self.bottom - margin
    }
}

/// Decide whether releasing `dragged` at `y` groups onto another row or
/// reorders within `rows`. Returns `None` for a no-op drop on itself.
pub(super) fn drag_drop_target(
    rows: &[RowBand<'_>],
    dragged: &Placed,
    dragged_is_group: bool,
    y: f32,
) -> Option<DropAction> {
    if rows.len() < 2 {
        return None;
    }
    if !dragged_is_group && let Some(target) = rows.iter().find(|r| r.placed != dragged && r.contains_center(y)) {
        return Some(DropAction::GroupOnto(target.placed.clone()));
    }
    let mids: Vec<(Placed, f32)> = rows.iter().map(|r| (r.placed.clone(), r.mid())).collect();
    drag_drop_index(&mids, dragged, y).map(DropAction::Reorder)
}

/// Target insertion index when dragging `dragged` to `y` among placed rows
/// `(item, midpoint_y)`. Counts only other rows above `y` so removing `dragged`
/// first lands at the exact slot between neighbours, and dropping on its own
/// row returns `None` (M9).
pub(super) fn drag_drop_index(rows: &[(Placed, f32)], dragged: &Placed, y: f32) -> Option<usize> {
    if rows.len() < 2 {
        return None;
    }
    let from = rows.iter().position(|(p, _)| p == dragged)?;
    let dest = rows.iter().filter(|(p, mid)| p != dragged && y > *mid).count();
    (dest != from).then_some(dest)
}

/// Logical y-coordinate of the horizontal insertion bar when moving `dragged`
/// to final index `dest` within `rows`.
pub(super) fn reorder_line_y(rows: &[RowBand<'_>], dragged: &Placed, dest: usize) -> Option<f32> {
    let others: Vec<&RowBand<'_>> = rows.iter().filter(|r| r.placed != dragged).collect();
    if others.is_empty() {
        return None;
    }
    if dest == 0 {
        return Some(others[0].top);
    }
    others.get(dest).map(|r| r.top).or_else(|| others.last().map(|r| r.bottom))
}
