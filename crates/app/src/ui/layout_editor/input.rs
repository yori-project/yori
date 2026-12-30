//! A press selects. A release over another block moves it to that side.
use super::{Action, Hit, NodeId, Press, Rect, Target, pieces, tree};
use crate::model::blocks::Side;
use crate::model::layouts::editor::Edit;
use crate::ui::{App, drag::Drag, pointer_down::DRAG_THRESHOLD};

pub(in crate::ui) struct Held {
    id: NodeId,
    revision: u64,
    start: (f32, f32),
}

pub(in crate::ui) fn block(target: &Target) -> Option<&NodeId> {
    let Target::SettingsAction(Action::Layout(hit)) = target else { return None };
    match &hit.action {
        Press::Preview(id) | Press::Select(id) => Some(id),
        _ => None,
    }
}

impl App {
    pub(in crate::ui) fn press_layout(&mut self, hit: Hit, start: (f32, f32)) {
        if hit.revision != self.workspace.editor_revision() || self.workspace.editing_layout() {
            return;
        }
        match hit.action {
            Press::Command(command) => {
                let _ = self.run_command(command, &[]);
            }
            Press::Select(id) | Press::Preview(id) => {
                self.ui_mut().drag = Some(Drag::Layout(Held { id, revision: hit.revision, start }));
            }
            Press::AddMenu => {
                let editor = &mut self.workspace.layouts.copies.editor;
                editor.adding = !editor.adding;
            }
            action => {
                if let Some(edit) = self.layout_edit(action) {
                    self.workspace.edit_layout(edit);
                }
            }
        }
        self.redraw();
    }

    fn layout_edit(&self, action: Press) -> Option<Edit> {
        let w = &self.workspace;
        let node = |id: NodeId| tree(w).walk().find(|n| n.id == id);
        Some(match action {
            Press::Change(id, field) => w.change_layout_field(node(id)?, field),
            Press::Save => Edit::Save,
            Press::Undo => return w.previous_layout().cloned().map(Edit::Undo),
            Press::Add(id, block) => Edit::Add(id, block),
            Press::Remove(id) => Edit::Remove(id),
            Press::Piece(id, change) => {
                let node = node(id)?;
                w.change_layout_field(node, pieces::apply(node, change)?)
            }
            _ => unreachable!("only edits reach the writer"),
        })
    }

    pub(in crate::ui) fn aim_layout(&mut self, at: (f32, f32)) {
        let Some(Drag::Layout(held)) = &self.ui().drag else { return };
        let landing = self.layout_landing(held, at);
        self.workspace.layouts.copies.editor.drop = landing;
        self.redraw();
    }

    fn layout_landing(&self, held: &Held, (x, y): (f32, f32)) -> Option<(NodeId, Side)> {
        if (x - held.start.0).hypot(y - held.start.1) <= DRAG_THRESHOLD || !self.workspace.editable_layout() {
            return None;
        }
        let hit = self.ui().scene.hit(x, y)?;
        let id = block(&hit.target)?;
        if *id == held.id {
            return None;
        }
        Some((id.clone(), side(hit.rect, x, y)))
    }

    pub(in crate::ui) fn release_layout(&mut self) {
        let Some(Drag::Layout(held)) = self.ui_mut().drag.take() else { return };
        let pointer = self.ui().pointer;
        self.workspace.layouts.copies.editor.drop = None;
        if held.revision == self.workspace.editor_revision() {
            if let Some((to, side)) = self.layout_landing(&held, pointer) {
                self.workspace.edit_layout(Edit::Move { from: held.id.clone(), to, side });
            }
            let editor = &mut self.workspace.layouts.copies.editor;
            editor.selected = Some(held.id);
            editor.adding = false;
        }
        self.redraw();
    }
}

fn side(r: Rect, x: f32, y: f32) -> Side {
    let across = (x - r.x) / r.w - 0.5;
    let down = (y - r.y) / r.h - 0.5;
    if across.abs() >= down.abs() {
        if across < 0. { Side::Left } else { Side::Right }
    } else if down < 0. {
        Side::Top
    } else {
        Side::Bottom
    }
}
