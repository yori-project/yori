//! Pointer, keyboard, IME, and command handling for Settings → Quick actions,
//! plus `quick_action.run` and `quick_action.add-icon`.

use super::Hit;
use crate::model::quick_actions::{ChosenIcon, QuickStart};
use crate::model::workspace::QuickOp;
use crate::ui::App;
use crate::ui::ime::ImeEvent;
use crate::ui::input::KeyPress;
use std::path::PathBuf;
use yori_vt::KeyAction;

impl App {
    /// Handle a click inside Settings → Quick actions.
    pub(in crate::ui) fn press_quick_actions_settings(&mut self, hit: Hit) {
        self.font_field = None;
        if self.press_quick_list_hit(&hit) {
            return;
        }
        self.press_quick_form_hit(hit);
    }

    fn press_quick_list_hit(&mut self, hit: &Hit) -> bool {
        let surface = self.workspace.quick_actions.surface;
        match hit {
            Hit::Surface(s) => self.workspace.select_quick_action_surface(*s),
            Hit::Reset => self.workspace.quick_action_op(QuickOp::Reset(surface)),
            Hit::New => {
                self.read_installed_extensions();
                self.workspace.start_quick_action_draft(QuickStart::New { surface });
            }
            Hit::Edit(id) => {
                self.read_installed_extensions();
                if let Some(action) = self.workspace.quick_actions.file.find(id).cloned() {
                    self.workspace.start_quick_action_draft(QuickStart::Edit(action));
                }
            }
            Hit::MoveUp(i) => {
                self.workspace.quick_action_op(QuickOp::Move { surface, from: *i, to: i.saturating_sub(1) });
            }
            Hit::MoveDown(i) => {
                self.workspace.quick_action_op(QuickOp::Move { surface, from: *i, to: i + 1 });
            }
            Hit::Remove(placed) => self.workspace.quick_action_op(QuickOp::Remove { surface, placed: placed.clone() }),
            Hit::Add(placed) => self.workspace.quick_action_op(QuickOp::Add { surface, placed: placed.clone() }),
            _ => return false,
        }
        true
    }

    fn press_quick_form_hit(&mut self, hit: Hit) {
        match hit {
            Hit::Kind(kind) => {
                self.workspace.change_quick_action_draft(|d| d.set_kind(kind));
            }
            Hit::Target(target) => {
                self.workspace.change_quick_action_draft(|d| d.set_target(target));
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

    /// Launch the native OS file chooser to pick an SVG or PNG icon.
    fn open_icon_file_chooser(&mut self) {
        let folder = self.paths.config.join(crate::model::quick_actions::icon_file::FOLDER);
        crate::ui::icon_chooser::pick_icon_file(self.proxy.clone(), folder);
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

    fn quick_action_draft_key(&mut self, press: &KeyPress) -> bool {
        let primary = if self.platform == crate::model::keymap::Platform::Mac {
            press.mods.super_.is_some()
        } else {
            press.mods.ctrl.is_some()
        };
        let key = press.chord_key();
        match key {
            Some("escape") => {
                self.workspace.cancel_quick_action_draft();
                self.redraw();
                true
            }
            Some("enter") if primary => {
                self.workspace.save_quick_action_draft(self.paste_reading);
                self.redraw();
                true
            }
            Some("backspace") => {
                self.workspace.change_quick_action_draft(|d| d.label.editor.backspace());
                self.redraw();
                true
            }
            Some("delete") => {
                self.workspace.change_quick_action_draft(|d| d.label.editor.delete_forward());
                self.redraw();
                true
            }
            Some("left") => {
                self.workspace.change_quick_action_draft(|d| d.label.editor.move_left(press.mods.shift.is_some()));
                self.redraw();
                true
            }
            Some("right") => {
                self.workspace.change_quick_action_draft(|d| d.label.editor.move_right(press.mods.shift.is_some()));
                self.redraw();
                true
            }
            _ if !press.dead
                && !primary
                && press.mods.ctrl.is_none()
                && press.mods.super_.is_none()
                && !press.text.is_empty() =>
            {
                let text: String = press.text.chars().filter(|c| !c.is_control()).collect();
                if !text.is_empty() {
                    self.workspace.change_quick_action_draft(|d| d.label.editor.insert_text(&text));
                    self.redraw();
                }
                true
            }
            _ => false,
        }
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
}
