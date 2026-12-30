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

fn block(target: &Target) -> Option<&NodeId> {
    let Target::SettingsAction(Action::Layout(hit)) = target else { return None };
    match &hit.action {
        Press::Preview(id) | Press::Select(id) => Some(id),
        _ => None,
    }
}

impl App {
    pub(in crate::ui) fn press_layout(&mut self, hit: Hit, start: (f32, f32)) {
        if hit.action == Press::Done {
            self.finish_layout_sheet();
            return;
        }
        if hit.revision != self.workspace.editor_revision() || self.workspace.editing_layout() {
            return;
        }
        match hit.action {
            Press::Command(command) => {
                let _ = self.run_command(command, &[]);
            }
            Press::Select(id) | Press::Preview(id) => {
                if hit.draggable {
                    self.ui_mut().drag = Some(Drag::Layout(Held { id, revision: hit.revision, start }));
                } else {
                    let editor = &mut self.workspace.layouts.copies.editor;
                    editor.selected = Some(id);
                    editor.adding = false;
                }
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
        let landing = layout_landing(&self.workspace, &self.ui().scene, held, at);
        self.workspace.layouts.copies.editor.drop = landing;
        self.redraw();
    }

    pub(in crate::ui) fn release_layout(&mut self) {
        let Some(Drag::Layout(held)) = self.ui_mut().drag.take() else { return };
        let pointer = self.ui().pointer;
        self.workspace.layouts.copies.editor.drop = None;
        if held.revision == self.workspace.editor_revision() {
            if let Some((to, side)) = layout_landing(&self.workspace, &self.ui().scene, &held, pointer) {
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

fn layout_landing(
    w: &super::Workspace,
    scene: &crate::ui::scene::Scene,
    held: &Held,
    at: (f32, f32),
) -> Option<(NodeId, Side)> {
    let (x, y) = at;
    if (x - held.start.0).hypot(y - held.start.1) <= DRAG_THRESHOLD
        || !super::movable(w, &held.id)
        || w.editor_revision() != held.revision
    {
        return None;
    }
    let hit = scene.hit(x, y)?;
    let id = block(&hit.target)?;
    let source = tree(w).walk().find(|n| n.id == held.id)?;
    if source.walk().any(|node| node.id == *id) {
        return None;
    }
    Some((id.clone(), side(hit.rect, x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout_editor::tests::{editor, render};

    #[test]
    fn neither_the_root_nor_a_parent_can_land_on_a_descendant() {
        let w =
            editor(r#"{"type":"row","children":[{"type":"column","children":[{"type":"files"}]},{"type":"panes"}]}"#);
        let scene = render(&w, 720., 13.);
        let hit = scene.hits.iter().find(|h| h.label.text() == "Block: files").unwrap();
        let at = (hit.rect.x + 2., hit.rect.y + 10.);
        let drop = |id: &str| {
            let held = Held { id: id.into(), revision: w.editor_revision(), start: (0., 0.) };
            layout_landing(&w, &scene, &held, at)
        };
        assert_eq!(drop("panes"), Some(("files".into(), Side::Left)));
        assert_eq!(drop("column"), None);
        assert_eq!(drop("row"), None);
    }
}
