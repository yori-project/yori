//! Presses carry a revision. Release rechecks both the source and the destination.
use super::{Action, NodeId, Press, Rect, Side, Target, Workspace, divider::Divider, movable, tree};
use crate::model::layouts::editor::{Edit, ResizePreview};
use crate::ui::{App, drag::Drag, pointer_down::DRAG_THRESHOLD, scene::Scene};

#[derive(Clone)]
pub(in crate::ui) struct Held {
    revision: u64,
    start: (f32, f32),
    gesture: Gesture,
}

impl Held {
    pub(in crate::ui) fn resize_side(&self) -> Option<Side> {
        match self.gesture {
            Gesture::Resize(ref divider) => Some(divider.side),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub(super) enum Gesture {
    Move(NodeId),
    Resize(Divider),
    Reorder(NodeId, usize),
    Dock(Rect),
}

struct Motion {
    at: (f32, f32),
    delta: (f32, f32),
}

impl Motion {
    fn from_start(start: (f32, f32), at: (f32, f32)) -> Self {
        Self { at, delta: (at.0 - start.0, at.1 - start.1) }
    }

    fn distance(&self) -> f32 {
        self.delta.0.hypot(self.delta.1)
    }

    fn resize(&self, w: &Workspace, divider: &Divider) -> Option<(ResizePreview, Edit)> {
        if self.distance() <= DRAG_THRESHOLD {
            return None;
        }
        divider.drag(w, self.delta)
    }

    fn dock(&self, start: Rect, scene: &Scene) -> Option<(f32, f32)> {
        let moved = Rect { x: start.x + self.delta.0, y: start.y + self.delta.1, ..start };
        let dock = super::overlay::within(moved, scene.layout_overlay?.free);
        Some((dock.x, dock.y))
    }
}

pub(super) fn block(target: &Target) -> Option<&NodeId> {
    let Target::SettingsAction(Action::Layout(hit)) = target else { return None };
    match &hit.action {
        Press::Move(_, id, _) | Press::Select(id) | Press::Surface(id) | Press::Grip(id) => Some(id),
        _ => None,
    }
}

impl App {
    pub(in crate::ui::layout_editor) fn hold_layout(&mut self, gesture: Gesture, start: (f32, f32)) {
        let revision = self.workspace.editor_revision();
        self.ui_mut().drag = Some(Drag::Layout(Held { revision, start, gesture }));
    }

    pub(in crate::ui) fn aim_layout(&mut self, at: (f32, f32)) {
        let Some(Drag::Layout(held)) = &self.ui().drag else { return };
        let held = held.clone();
        if held.revision != self.workspace.editor_revision() || !self.workspace.layout_overlay() {
            self.cancel_drag();
            return;
        }
        let motion = Motion::from_start(held.start, at);
        let editor = &mut self.workspace.layouts.copies.editor;
        match &held.gesture {
            Gesture::Reorder(id, from) => {
                let to = reorder_target(&self.ui().scene, id, *from, &motion);
                let editor = &mut self.workspace.layouts.copies.editor;
                editor.reorder_to = to;
                editor.reorder_from = Some(*from);
            }
            Gesture::Dock(r) => self.workspace.layouts.copies.editor.moving_dock = motion.dock(*r, &self.ui().scene),
            Gesture::Resize(divider) => {
                self.workspace.layouts.copies.editor.resize =
                    motion.resize(&self.workspace, divider).map(|(preview, _)| preview);
            }
            Gesture::Move(id) => {
                editor.aiming = motion.distance() > DRAG_THRESHOLD;
                let landing = landing(&self.workspace, &self.ui().scene, id, &motion);
                self.workspace.layouts.copies.editor.drop = landing;
            }
        }
        self.redraw();
    }

    pub(in crate::ui) fn release_layout(&mut self) {
        let Some(Drag::Layout(held)) = self.ui_mut().drag.take() else { return };
        let at = self.ui().pointer;
        let motion = Motion::from_start(held.start, at);
        self.workspace.layouts.copies.editor.cancel_drag();
        if held.revision != self.workspace.editor_revision() || !self.workspace.layout_overlay() {
            self.redraw();
            return;
        }
        self.finish_layout_drag(held.gesture, motion);
        self.redraw();
    }

    fn finish_layout_drag(&mut self, gesture: Gesture, motion: Motion) {
        match gesture {
            Gesture::Move(from) => {
                let place = landing(&self.workspace, &self.ui().scene, &from, &motion);
                self.workspace.layouts.copies.editor.menu = None;
                if let Some((to, side)) = place {
                    self.workspace.edit_layout(Edit::Move { from, to, side });
                }
            }
            Gesture::Resize(divider) => {
                if let Some((preview, edit)) = motion.resize(&self.workspace, &divider)
                    && preview.delta != 0.
                {
                    self.workspace.edit_layout(edit);
                }
            }
            Gesture::Reorder(id, index) => {
                if let Some(to) = reorder_target(&self.ui().scene, &id, index, &motion) {
                    self.apply_layout(Press::Piece(id, super::pieces::Change::Move(index, to)));
                }
            }
            Gesture::Dock(r) => self.workspace.layouts.copies.editor.dock = motion.dock(r, &self.ui().scene),
        }
    }
}

fn reorder_target(scene: &Scene, id: &NodeId, from: usize, motion: &Motion) -> Option<usize> {
    let (x, y) = motion.at;
    // Row actions take precedence on click. A held piece can land under them.
    scene.hits.iter().rev().find_map(|hit| {
        let Target::SettingsAction(Action::Layout(hit_action)) = &hit.target else { return None };
        let Press::Reorder(target, position) = &hit_action.action else { return None };
        (target == id && from != *position && hit.rect.contains(x, y)).then_some(*position)
    })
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

pub(super) fn can_land(source: &super::Node, target: &NodeId) -> bool {
    !source.walk().any(|node| node.id == *target)
}

fn landing(w: &Workspace, scene: &Scene, from: &NodeId, motion: &Motion) -> Option<(NodeId, Side)> {
    if motion.distance() <= DRAG_THRESHOLD || !movable(w, from) {
        return None;
    }
    let (x, y) = motion.at;
    let hit = scene.hit(x, y)?;
    let id = block(&hit.target)?;
    let source = tree(w).walk().find(|n| n.id == *from)?;
    if !can_land(source, id) {
        return None;
    }
    let r = match &hit.target {
        Target::SettingsAction(Action::Layout(hit)) if matches!(hit.action, Press::Grip(_)) => {
            scene.places.spot(id)?.slot
        }
        _ => hit.rect,
    };
    Some((id.clone(), side(r, x, y)))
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
        let motion = Motion::from_start((0., 0.), at);
        let drop = |id: &str| landing(&w, &scene, &id.into(), &motion);
        assert_eq!(drop("panes"), Some(("files".into(), Side::Left)));
        assert_eq!(drop("column"), None);
        assert_eq!(drop("row"), None);
    }
}
