//! Capture the window until the person leaves editing. Naming and confirmation
//! use the same dialogs as copies made outside Settings.
use super::{Hit, NodeId, Press, Workspace, gestures::Gesture, pieces, tree};
use crate::model::layouts::editor::Edit;
use crate::ui::{App, input::KeyPress};
use yori_vt::KeyAction;

impl App {
    pub(in crate::ui) fn layout_captures(&self) -> bool {
        self.ui().scene.layout_overlay.is_some() || self.workspace.layout_overlay()
    }

    pub(in crate::ui) fn press_layout(&mut self, hit: Hit, start: (f32, f32)) {
        if hit.revision != self.workspace.editor_revision() || self.workspace.editing_layout() {
            return;
        }
        let anchor = self.ui().scene.hit(start.0, start.1).map(|h| h.rect).unwrap_or_default();
        let editor = &mut self.workspace.layouts.copies.editor;
        match hit.action {
            Press::Menu(kind) => editor.open_menu(kind, anchor),
            Press::ChooseSide(kind) => {
                if let Some((menu, _)) = &mut editor.menu {
                    *menu = kind;
                }
            }
            Press::Select(id) if matches!(editor.menu, Some((super::Menu::Tree, _))) => {
                editor.select(id.clone());
                self.hold_layout(Gesture::Move(id), start);
            }
            action => {
                editor.menu = None;
                self.press_layout_action(action, start);
            }
        }
        self.redraw();
    }

    fn press_layout_action(&mut self, action: Press, start: (f32, f32)) {
        let editor = &mut self.workspace.layouts.copies.editor;
        match action {
            Press::Start => editor.live = true,
            Press::DuplicateToEdit => self.workspace.name_layout_copy(crate::model::layouts::Copying::ToEdit),
            Press::Done => self.leave_overlay(),
            Press::Dismiss => {}
            Press::Command(command) => {
                let _ = self.run_command(command, &[]);
            }
            Press::BlockTab | Press::PiecesTab => {
                editor.pieces = action == Press::PiecesTab;
                editor.scroll = 0.;
            }
            action => self.press_layout_control(action, start),
        }
    }

    fn press_layout_control(&mut self, action: Press, start: (f32, f32)) {
        match action {
            Press::Preview(id) => self.workspace.layouts.copies.editor.select(id),
            Press::Select(id) | Press::Surface(id) | Press::Grip(id) => {
                self.workspace.layouts.copies.editor.select(id.clone());
                if super::movable(&self.workspace, &id) {
                    self.hold_layout(Gesture::Move(id), start);
                }
            }
            Press::Resize(id, side) => self.start_resize(id, side, start),
            Press::Reorder(id, index) => self.hold_layout(Gesture::Reorder(id, index), start),
            Press::Dock => {
                if let Some(overlay) = self.ui().scene.layout_overlay {
                    self.hold_layout(Gesture::Dock(overlay.dock), start);
                }
            }
            action => self.apply_layout(action),
        }
    }

    fn start_resize(&mut self, id: NodeId, side: super::Side, start: (f32, f32)) {
        let node = super::selected(&self.workspace);
        if node.id == id
            && let Some(divider) = super::divider::Divider::at(&self.workspace, &self.ui().scene.places, node, side)
        {
            self.hold_layout(Gesture::Resize(divider), start);
        }
    }

    pub(in crate::ui::layout_editor) fn apply_layout(&mut self, action: Press) {
        if let Some(edit) = layout_edit(&self.workspace, action) {
            self.workspace.edit_layout(edit);
        }
    }

    pub(in crate::ui) fn layout_overlay_key(&mut self, press: &KeyPress) -> bool {
        if !self.layout_captures() {
            return false;
        }
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return true;
        }
        self.app_keys.insert(press.code);
        if press.chord_key() == Some("escape") && press.action == KeyAction::Press {
            if !self.dismiss_layout_message() && self.workspace.layouts.copies.editor.menu.take().is_none() {
                self.leave_overlay();
            }
        } else if let Some(delta) = scroll_key(press) {
            self.scroll_layout(None, delta);
        }
        self.redraw();
        true
    }

    pub(in crate::ui) fn scroll_layout(&mut self, at: Option<(f32, f32)>, delta: f32) {
        let Some(overlay) = self.ui().scene.layout_overlay else { return };
        let editor = &mut self.workspace.layouts.copies.editor;
        let (scroll, wanted) = match overlay.menu {
            Some(menu) => (menu, &mut editor.menu_scroll),
            None => (overlay.body, &mut editor.scroll),
        };
        if at.is_none_or(|(x, y)| scroll.view.contains(x, y)) {
            *wanted = (scroll.offset + delta).clamp(0., scroll.most);
            self.redraw();
        }
    }

    fn leave_overlay(&mut self) {
        if self.workspace.layout_has_panes() {
            self.workspace.layouts.copies.editor.live = false;
            if let Some(pane) = self.workspace.settings_tab {
                self.workspace.focus(pane);
            }
        } else if let Err(why) = self.workspace.close_settings_page() {
            self.workspace.say(why);
        }
        self.redraw();
    }
}

fn scroll_key(press: &KeyPress) -> Option<f32> {
    Some(match press.chord_key()? {
        "home" => f32::NEG_INFINITY,
        "end" => f32::INFINITY,
        "down" => 38.,
        "up" => -38.,
        "pageup" => -160.,
        "pagedown" => 160.,
        _ => return None,
    })
}

fn layout_edit(w: &Workspace, action: Press) -> Option<Edit> {
    let node = |id: NodeId| tree(w).walk().find(|n| n.id == id);
    Some(match action {
        Press::Change(id, field) => w.change_layout_field(node(id)?, field),
        Press::Save => Edit::Save,
        Press::Undo => return w.previous_layout().cloned().map(Edit::Undo),
        Press::Add(id, block, side) => Edit::Add(id, block, side),
        Press::Move(from, to, side) => Edit::Move { from, to, side },
        Press::Remove(id) => Edit::Remove(id),
        Press::Piece(id, change) => return piece_edit(w, node(id)?, change),
        _ => unreachable!("only edits reach the writer"),
    })
}

fn piece_edit(w: &Workspace, node: &super::Node, change: pieces::Change) -> Option<Edit> {
    Some(w.change_layout_field(node, pieces::apply(node, change)?))
}
