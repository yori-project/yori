//! Immediate Settings → Quick actions surface operations (Add, Remove, Move,
//! Reset), FIFO queueing while a write is in flight, and keyboard list
//! navigation/reordering.

use super::super::Workspace;
use super::super::snippets::{MoveTo, Next, QuickOp};
use crate::model::quick_actions::{Change, MAX_PLACED, Placed, QuickStart, Surface};

impl Workspace {
    /// Carry out an immediate surface operation (Add, Remove, Move, Reset).
    /// Queues cleanly while another quick-actions write is already in flight
    /// so rapid clicks or held ⌥↑/⌥↓ never drop or undo each other.
    pub fn quick_action_op(&mut self, op: QuickOp) {
        let dirty_snippet = self.snippets.draft.as_ref().is_some_and(|d| d.is_changed());
        let dirty_quick = self.quick_actions.draft.as_ref().is_some_and(|d| d.is_changed());
        if self.snippets.is_writing() || dirty_snippet || dirty_quick {
            let _ = self.draft_holds(Next::QuickActionOp(op));
            return;
        }
        if self.quick_actions.is_writing() {
            self.quick_actions.pending_ops.push_back(op);
            return;
        }
        self.snippets.draft = None;
        self.quick_actions.draft = None;
        self.apply_quick_op(op);
    }

    pub(super) fn apply_quick_op(&mut self, op: QuickOp) {
        self.version += 1;
        match op {
            QuickOp::Add { surface, placed } => self.quick_action_add(surface, placed),
            QuickOp::Remove { surface, placed } => self.quick_action_remove(surface, placed),
            QuickOp::Move { surface, placed, to } => self.quick_action_move(surface, &placed, to),
            QuickOp::Reset(surface) => {
                let before = self.quick_actions.file.surfaces.list(surface).to_vec();
                self.quick_actions.write(Change::Reset { surface, before });
            }
            QuickOp::Group { surface, target, dragged } => self.quick_action_group(surface, target, dragged),
            QuickOp::Ungroup { surface, group_id } => self.quick_action_ungroup(surface, &group_id),
        }
    }

    fn quick_action_group(&mut self, surface: Surface, target: Placed, dragged: Placed) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        if target == dragged || !before.contains(&target) || !before.contains(&dragged) {
            return;
        }
        let target_is_group = matches!(&target, Placed::Action(id) if self
            .quick_actions
            .file
            .find(id)
            .is_some_and(|a| a.definition.does.is_group()));
        if !target_is_group {
            let existing: Vec<String> = self
                .quick_actions
                .file
                .actions
                .iter()
                .filter(|a| a.definition.does.is_group())
                .map(|a| a.handle.clone())
                .collect();
            self.quick_actions.open_new_group_after = Some(existing);
        }
        self.quick_actions.write(Change::GroupOnSurface {
            surface,
            before,
            target,
            dragged,
            new_label: "New group".into(),
        });
    }

    fn quick_action_ungroup(&mut self, surface: Surface, group_id: &str) {
        let Some(group) = self.quick_actions.file.find(group_id).cloned() else { return };
        if !group.definition.does.is_group() {
            return;
        }
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        self.quick_actions.write(Change::Ungroup { surface, before, group });
    }

    fn quick_action_add(&mut self, surface: Surface, placed: Placed) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        if before.contains(&placed) {
            return;
        }
        if before.len() >= MAX_PLACED {
            self.quick_actions.said = Some(Err(format!("{} already has {MAX_PLACED} quick actions", surface.label())));
            return;
        }
        let mut after = before.clone();
        after.push(placed);
        self.quick_actions.write(Change::Arrange { surface, before, after });
    }

    fn quick_action_remove(&mut self, surface: Surface, placed: Placed) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        let mut after = before.clone();
        after.retain(|p| p != &placed);
        if after != before {
            self.quick_actions.write(Change::Arrange { surface, before, after });
        }
    }

    fn quick_action_move(&mut self, surface: Surface, placed: &Placed, to: MoveTo) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        let Some(from) = before.iter().position(|p| p == placed) else { return };
        let dest = match to {
            MoveTo::Step(delta) => (from as isize + delta).clamp(0, before.len().saturating_sub(1) as isize) as usize,
            MoveTo::Index(index) => index.min(before.len().saturating_sub(1)),
        };
        if from == dest {
            return;
        }
        let mut after = before.clone();
        let item = after.remove(from);
        after.insert(dest, item);
        self.quick_actions.write(Change::Arrange { surface, before, after });
    }

    /// Move keyboard selection across the current surface's placed rows.
    pub fn step_quick_action_row(&mut self, step: isize) {
        let list = self.quick_actions.file.surfaces.list(self.quick_actions.surface);
        if list.is_empty() {
            self.quick_actions.row = None;
            return;
        }
        let at = self.quick_actions.row.as_ref().and_then(|r| list.iter().position(|p| p == r));
        let next = at.map_or(0, |i| i as isize + step).clamp(0, list.len() as isize - 1) as usize;
        self.quick_actions.row = Some(list[next].clone());
        self.version += 1;
    }

    /// Reorder the keyboard-selected placed row up (`-1`) or down (`+1`) via `⌥↑`/`⌥↓`.
    pub fn move_quick_action_row(&mut self, delta: isize) {
        let surface = self.quick_actions.surface;
        let Some(placed) = self.quick_actions.row.clone() else { return };
        self.quick_action_op(QuickOp::Move { surface, placed, to: MoveTo::Step(delta) });
    }

    /// Enter on the selected row opens it in the editor if it is a user action.
    pub fn open_selected_quick_action_row(&mut self) {
        let Some(Placed::Action(id)) = self.quick_actions.row.clone() else { return };
        if let Some(action) = self.quick_actions.file.find(&id).cloned() {
            self.start_quick_action_draft(QuickStart::Edit(action));
        }
    }
}
