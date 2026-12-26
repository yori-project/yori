//! Pointer, keyboard, IME, and command handling for Settings → Quick actions,
//! plus `quick_action.run` and `quick_action.add-icon`.

use super::Hit;
use crate::model::keymap::Platform;
use crate::model::quick_actions::{ChosenIcon, Placed, QuickStart, Surface};
use crate::model::workspace::{MoveTo, QuickOp};
use crate::ui::App;
use crate::ui::drag::Drag;
use crate::ui::ime::ImeEvent;
use crate::ui::input::KeyPress;
use crate::ui::scene::Target;
use crate::ui::user_event::PasteTo;
use crate::ui::viewer_keys::{EditorMods, apply_delete, apply_nav};
use std::path::PathBuf;
use yori_vt::KeyAction;

impl App {
    /// Handle a click inside Settings → Quick actions.
    pub(in crate::ui) fn press_quick_actions_settings(&mut self, hit: Hit, at: (f32, f32)) {
        self.font_field = None;
        if self.press_quick_list_hit(&hit, at) {
            return;
        }
        self.press_quick_form_hit(hit, at);
    }

    fn press_quick_list_hit(&mut self, hit: &Hit, at: (f32, f32)) -> bool {
        let surface = self.workspace.quick_actions.surface;
        match hit {
            Hit::Surface(s) => self.workspace.select_quick_action_surface(*s),
            Hit::Reset => self.workspace.quick_action_op(QuickOp::Reset(surface)),
            Hit::New => {
                self.read_installed_extensions();
                self.workspace.start_quick_action_draft(QuickStart::New { surface });
            }
            Hit::NewGroup => {
                self.read_installed_extensions();
                self.workspace.start_quick_action_draft(QuickStart::NewGroup { surface });
            }
            Hit::Edit(id) => self.open_quick_action_edit(id),
            Hit::Row(placed) => {
                self.ui_mut().drag =
                    Some(Drag::QuickActionRow { surface, placed: placed.clone(), from: at, moved: false });
            }
            other => return self.press_quick_row_op(surface, other),
        }
        true
    }

    fn press_quick_row_op(&mut self, surface: Surface, hit: &Hit) -> bool {
        match hit {
            Hit::MoveUp(placed) => {
                self.workspace.quick_action_op(QuickOp::Move { surface, placed: placed.clone(), to: MoveTo::Step(-1) });
            }
            Hit::MoveDown(placed) => {
                self.workspace.quick_action_op(QuickOp::Move { surface, placed: placed.clone(), to: MoveTo::Step(1) });
            }
            Hit::Remove(placed) => self.workspace.quick_action_op(QuickOp::Remove { surface, placed: placed.clone() }),
            Hit::Add(placed) => self.workspace.quick_action_op(QuickOp::Add { surface, placed: placed.clone() }),
            _ => return false,
        }
        true
    }

    fn open_quick_action_edit(&mut self, id: &str) {
        self.read_installed_extensions();
        if let Some(action) = self.workspace.quick_actions.file.find(id).cloned() {
            self.workspace.start_quick_action_draft(QuickStart::Edit(action));
        }
    }

    /// Finish a placed-row press or drag-to-reorder in Settings → Quick actions (M9).
    pub(in crate::ui) fn quick_action_row_released(&mut self, surface: Surface, placed: Placed, moved: bool, y: f32) {
        if !moved {
            if let Placed::Action(id) = placed {
                self.open_quick_action_edit(&id);
            }
            self.redraw();
            return;
        }
        let rows: Vec<(Placed, f32)> = self
            .ui()
            .scene
            .hits
            .iter()
            .filter_map(|h| match &h.target {
                Target::QuickActionsSettings(Hit::Row(p)) => Some((p.clone(), h.rect.y + h.rect.h / 2.0)),
                _ => None,
            })
            .collect();
        if let Some(dest) = drag_drop_index(&rows, &placed, y) {
            self.workspace.quick_action_op(QuickOp::Move { surface, placed, to: MoveTo::Index(dest) });
        }
        self.redraw();
    }

    fn press_quick_form_hit(&mut self, hit: Hit, at: (f32, f32)) {
        match hit {
            Hit::LabelField => self.click_quick_label_field(at.0),
            Hit::Kind(kind) => {
                self.workspace.change_quick_action_draft(|d| d.set_kind(kind));
            }
            Hit::Target(target) => {
                self.workspace.change_quick_action_draft(|d| d.set_target(target));
            }
            Hit::GroupAddTab(tab) => {
                self.workspace.change_quick_action_draft(|d| d.group_add_tab = tab);
            }
            Hit::GroupAddItem(item) => {
                self.workspace.change_quick_action_draft(|d| d.add_group_item(item));
            }
            Hit::GroupRemoveItem(index) => {
                self.workspace.change_quick_action_draft(|d| d.remove_group_item(index));
            }
            Hit::GroupMoveItem(from, to) => {
                self.workspace.change_quick_action_draft(|d| d.move_group_item(from, to));
            }
            Hit::InPane(mode) => {
                self.workspace.change_quick_action_draft(|d| d.in_pane = mode);
            }
            Hit::SurfaceToggle(s) => {
                self.workspace.change_quick_action_draft(|d| d.toggle_surface(s));
            }
            Hit::MachineToggle(name) => {
                self.workspace.change_quick_action_draft(|d| d.toggle_machine(&name));
            }
            other => self.press_quick_icon_or_action_hit(other),
        }
    }

    fn press_quick_icon_or_action_hit(&mut self, hit: Hit) {
        match hit {
            Hit::Glyph(glyph) => {
                self.workspace.change_quick_action_draft(|d| d.icon = ChosenIcon::Glyph(glyph));
            }
            Hit::CustomIcon(file) => {
                self.workspace.change_quick_action_draft(|d| d.icon = ChosenIcon::File(file));
            }
            Hit::Tint(tint) => {
                self.workspace.change_quick_action_draft(|d| d.tint = tint);
            }
            Hit::AddIconFile => self.open_icon_file_chooser(),
            Hit::Save => self.workspace.save_quick_action_draft(self.paste_reading),
            Hit::Cancel => self.workspace.cancel_quick_action_draft(),
            Hit::Delete(id) => self.workspace.ask_to_delete_quick_action(&id),
            _ => {}
        }
    }

    /// Launch the native OS file chooser to pick an SVG or PNG icon. Only one
    /// chooser may be open at a time, tagged with the active draft number (M6).
    fn open_icon_file_chooser(&mut self) {
        if self.workspace.quick_actions.icon_chooser_draft.is_some() {
            return;
        }
        let Some(draft) = self.workspace.quick_actions.draft.as_ref().map(|d| d.number) else { return };
        self.workspace.quick_actions.icon_chooser_draft = Some(draft);
        let folder = self.paths.config.join(crate::model::quick_actions::icon_file::FOLDER);
        crate::ui::icon_chooser::pick_icon_file(self.proxy.clone(), folder, draft);
    }

    /// Keyboard handling for Settings → Quick actions (form typing + list navigation/reorder).
    pub(in crate::ui) fn quick_actions_key(&mut self, press: &KeyPress) -> bool {
        if !self.workspace.quick_actions_shown() || press.action == KeyAction::Release {
            return false;
        }
        if self.workspace.quick_actions.draft.is_some() {
            return self.quick_action_draft_key(press);
        }
        self.quick_action_list_key(press)
    }

    fn click_quick_label_field(&mut self, x: f32) {
        let Some(box_x) = self
            .ui()
            .scene
            .hits
            .iter()
            .find(|h| h.target == Target::QuickActionsSettings(Hit::LabelField))
            .map(|h| h.rect.x + 10.0)
        else {
            return;
        };
        let Some(text) = self.workspace.quick_actions.draft.as_ref().map(|d| d.label.editor.text()) else { return };
        let rel = (x - box_x).max(0.0);
        let size = self.settings.ui_font_size;
        let mut best_col = 0usize;
        let mut best_dist = rel;
        let mut prefix = String::new();
        for (i, ch) in text.chars().enumerate() {
            prefix.push(ch);
            let w = self.fonts.measure(crate::ui::text::Face::Ui, size, &prefix);
            let dist = (w - rel).abs();
            if dist <= best_dist {
                best_dist = dist;
                best_col = i + 1;
            }
        }
        self.workspace.change_quick_action_draft(|d| d.label.editor.click(0, best_col, false, false));
    }

    /// Selected text in the quick actions form's label field (⌘C, M8).
    pub(in crate::ui) fn quick_action_label_selection(&self) -> Option<String> {
        let draft = self.workspace.quick_actions.draft.as_ref()?;
        draft.label.editor.selection_text().filter(|text| !text.is_empty())
    }

    /// Paste target when the quick actions form is focused (⌘V, M8).
    pub(in crate::ui) fn quick_action_form_paste(&self) -> Option<PasteTo> {
        let draft = self.workspace.quick_actions.draft.as_ref().filter(|_| self.workspace.quick_action_form_shown())?;
        Some(PasteTo::QuickAction { draft: draft.number })
    }

    /// Insert clipboard text into the quick actions form's label field if the
    /// same draft is still open (M8).
    pub(in crate::ui) fn paste_into_quick_action(&mut self, number: u64, text: &str) {
        if self.workspace.quick_actions.draft.as_ref().is_some_and(|d| d.number == number) {
            let clean: String = text.lines().next().unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
            if !clean.is_empty() {
                self.workspace.change_quick_action_draft(|d| d.label.editor.insert_text(&clean));
            }
        }
        self.redraw();
    }

    fn quick_action_draft_key(&mut self, press: &KeyPress) -> bool {
        let mods = EditorMods::of(press, self.platform);
        let key = press.chord_key();
        if key == Some("enter") && mods.primary {
            self.workspace.save_quick_action_draft(self.paste_reading);
            self.redraw();
            return true;
        }
        if key == Some("escape") {
            self.workspace.cancel_quick_action_draft();
            self.redraw();
            return true;
        }
        if mods.primary && self.quick_label_shortcut(key, mods) {
            self.redraw();
            return true;
        }
        self.quick_label_edit_key(key, press, mods)
    }

    fn quick_label_shortcut(&mut self, key: Option<&str>, mods: EditorMods) -> bool {
        let mac = self.platform == Platform::Mac;
        let result = match key {
            Some("a") => {
                self.workspace.change_quick_action_draft(|d| d.label.editor.select_all());
                Ok(())
            }
            Some("z") => {
                self.workspace.change_quick_action_draft(|d| {
                    if mods.shift { d.label.editor.redo() } else { d.label.editor.undo() }
                });
                Ok(())
            }
            Some("y") if !mac => {
                self.workspace.change_quick_action_draft(|d| d.label.editor.redo());
                Ok(())
            }
            Some("x") => self.quick_label_cut(),
            Some("c") => self.copy(),
            Some("v") => self.paste(),
            _ => return false,
        };
        if let Err(why) = result {
            self.workspace.say(why);
        }
        true
    }

    fn quick_label_cut(&mut self) -> Result<(), crate::language::Said> {
        let clipboard = self.clipboard.as_ref().map_err(|why| why.clone())?;
        match self.workspace.change_quick_action_draft(|d| d.label.editor.cut()).flatten() {
            Some(text) => clipboard.write(&text),
            None => Ok(()),
        }
    }

    fn quick_label_edit_key(&mut self, key: Option<&str>, press: &KeyPress, mods: EditorMods) -> bool {
        if let Some(k @ ("backspace" | "delete")) = key {
            self.workspace.change_quick_action_draft(|d| apply_delete(&mut d.label.editor, k == "delete", mods));
            self.redraw();
            return true;
        }
        if let Some(k) = key
            && self.workspace.change_quick_action_draft(|d| apply_nav(&mut d.label.editor, k, 1, mods)) == Some(true)
        {
            self.redraw();
            return true;
        }
        let plain = !press.dead && !mods.primary && press.mods.ctrl.is_none() && press.mods.super_.is_none();
        if plain && !press.text.is_empty() {
            let text: String = press.text.chars().filter(|c| !c.is_control()).collect();
            if !text.is_empty() {
                self.workspace.change_quick_action_draft(|d| d.label.editor.insert_text(&text));
                self.redraw();
            }
            return true;
        }
        false
    }

    fn quick_action_list_key(&mut self, press: &KeyPress) -> bool {
        let alt = press.mods.alt.is_some();
        match press.chord_key() {
            Some("up") if alt => self.workspace.move_quick_action_row(-1),
            Some("down") if alt => self.workspace.move_quick_action_row(1),
            Some("up") => self.workspace.step_quick_action_row(-1),
            Some("down") => self.workspace.step_quick_action_row(1),
            Some("enter") => {
                self.read_installed_extensions();
                self.workspace.open_selected_quick_action_row();
            }
            _ => return false,
        }
        self.redraw();
        true
    }

    /// IME input for the Quick actions form label field.
    pub(in crate::ui) fn quick_actions_ime(&mut self, event: &ImeEvent) -> bool {
        if !self.workspace.quick_action_form_shown() {
            return false;
        }
        match event {
            ImeEvent::Preedit(text) => {
                self.workspace.change_quick_action_draft(|d| {
                    d.label.editor.marked = (!text.is_empty()).then(|| text.clone());
                });
            }
            ImeEvent::Commit(text) => {
                let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                self.workspace.change_quick_action_draft(|d| {
                    d.label.editor.marked = None;
                    if !clean.is_empty() {
                        d.label.editor.insert_text(&clean);
                    }
                });
            }
        }
        self.redraw();
        true
    }

    /// `quick_action.run <id>`: run a quick action as Jump anywhere would.
    pub(in crate::ui) fn run_quick_action_command(&mut self, args: &[String]) -> Result<(), String> {
        if self.paste_reading {
            return Err("a paste is still being sent".into());
        }
        let outcome = self.workspace.run_quick_action_id(args)?;
        self.finish_quick_outcome(Ok(outcome));
        Ok(())
    }

    /// `quick_action.add-icon <path>`: validate and copy an icon file via the
    /// config thread (same path as the native chooser).
    pub(in crate::ui) fn add_quick_action_icon_command(&mut self, args: &[String]) -> Result<(), String> {
        let [path] = args else {
            return Err("say which icon file: quick_action.add-icon <path>".into());
        };
        self.config.add_icon(PathBuf::from(path))
    }

    /// Handle a path returned by the native icon file chooser for `draft`.
    pub(in crate::ui) fn icon_file_picked(&mut self, draft: u64, path: Option<PathBuf>) {
        if self.workspace.quick_actions.icon_chooser_draft == Some(draft) {
            self.workspace.quick_actions.icon_chooser_draft = None;
        }
        let Some(path) = path else { return };
        if self.workspace.quick_actions.draft.as_ref().is_none_or(|d| d.number != draft) {
            return;
        }
        self.workspace.quick_actions.pending_icon_draft = Some(draft);
        if let Err(why) = self.config.add_icon(path) {
            self.workspace.quick_actions.pending_icon_draft = None;
            self.workspace.on_action_icon_added(Err(why), Some(draft));
            self.redraw();
        }
    }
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
