//! The keys in Settings → Quick actions: the list walked and its entries
//! moved, a menu's rows, and typing in the form's name or the search.

use super::Hit;
use super::field::{INSET, column_at};
use super::panel::library::BEFORE as BEFORE_SEARCH;
use crate::language::Said;
use crate::model::keymap::Platform;
use crate::model::quick_actions::{Placed, Way};
use crate::model::snippets::Input;
use crate::model::workspace::quick_actions::{KeysIn, QuickOp, RowCommand};
use crate::ui::App;
use crate::ui::ime::ImeEvent;
use crate::ui::input::KeyPress;
use crate::ui::text::Face;
use crate::ui::user_event::PasteTo;
use crate::ui::viewer_keys::{EditorMods, apply_delete, apply_nav};
use yori_vt::KeyAction;

impl App {
    /// A key while the section is shown. Whether it was the section's.
    pub(in crate::ui) fn quick_actions_key(&mut self, press: &KeyPress) -> bool {
        if !self.workspace.quick_actions_shown() || press.action == KeyAction::Release {
            return false;
        }
        let mods = EditorMods::of(press, self.platform);
        let key = press.chord_key();
        let taken = self.quick_escape(key)
            || self.quick_menu_key(key)
            || self.quick_shortcut(key, mods)
            || if self.workspace.quick_action_field_shown() {
                self.quick_field_key(key, press, mods)
            } else {
                !mods.primary && self.quick_list_key(key, press.mods.alt.is_some())
            };
        if taken {
            self.redraw();
        }
        taken
    }

    /// Escape ends the innermost thing: a drag, a menu, then the panel.
    fn quick_escape(&mut self, key: Option<&str>) -> bool {
        if key != Some("escape") {
            return false;
        }
        if self.cancel_quick_drag() {
            return true;
        }
        let read = &mut self.workspace.quick_actions;
        if read.menu.take().is_some() {
            return true;
        }
        let open = read.draft.is_some() || read.panel_open || read.keys != KeysIn::List;
        if open {
            self.workspace.close_quick_panel();
        }
        open
    }

    fn quick_menu_key(&mut self, key: Option<&str>) -> bool {
        if self.workspace.quick_actions.menu.is_none() {
            return false;
        }
        match key {
            Some("up") => self.workspace.step_quick_row_menu(Way::Up),
            Some("down") => self.workspace.step_quick_row_menu(Way::Down),
            Some("enter") => self.workspace.pick_quick_row_menu(None),
            _ => return false,
        }
        true
    }

    /// Undo, redo and creating a new action, wherever the keys are.
    fn quick_shortcut(&mut self, key: Option<&str>, mods: EditorMods) -> bool {
        if !mods.primary {
            return false;
        }
        let redo = match key {
            Some("z") => mods.shift,
            Some("y") if self.platform != Platform::Mac => true,
            Some("enter") => {
                self.workspace.create_quick_action(self.paste_reading);
                return true;
            }
            _ => return false,
        };
        if self.types_unwritten() {
            self.change_quick_field(|input| if redo { input.editor.redo() } else { input.editor.undo() });
        } else {
            self.workspace.quick_action_op(if redo { QuickOp::Redo } else { QuickOp::Undo });
        }
        true
    }

    /// Whether the keys type something no edit writes, which has its own undo.
    fn types_unwritten(&self) -> bool {
        let read = &self.workspace.quick_actions;
        match read.keys {
            KeysIn::List => false,
            KeysIn::Name => read.draft.as_ref().is_some_and(|d| d.is_new()),
            KeysIn::Search => true,
        }
    }

    fn quick_list_key(&mut self, key: Option<&str>, alt: bool) -> bool {
        match key {
            Some("up") if alt => self.step_quick_action(Way::Up),
            Some("down") if alt => self.step_quick_action(Way::Down),
            Some("up") => self.walk_quick_actions(Way::Up),
            Some("down") => self.walk_quick_actions(Way::Down),
            Some(side @ ("left" | "right")) => self.fold_selected(side == "right"),
            Some("enter") => self.run_on_selected(RowCommand::Edit),
            Some("backspace" | "delete") => self.run_on_selected(RowCommand::Remove),
            _ => return false,
        }
        true
    }

    fn walk_quick_actions(&mut self, way: Way) {
        self.read_installed_extensions();
        self.workspace.walk_quick_rows(way);
    }

    fn step_quick_action(&mut self, way: Way) {
        let surface = self.workspace.quick_actions.surface;
        if let Some(row) = self.workspace.quick_actions.selected.clone() {
            self.workspace.quick_action_op(QuickOp::Step(surface, row, way));
        }
    }

    /// Open the selected group, or close it or the one its entry is in.
    fn fold_selected(&mut self, open: bool) {
        let read = &self.workspace.quick_actions;
        let Some(row) = &read.selected else { return };
        let group = match (&row.parent, &row.placed) {
            (Some(parent), _) => parent.clone(),
            (None, Placed::Action(handle)) if read.file.is_group(&row.placed) => handle.clone(),
            _ => return,
        };
        if read.shut.contains(&group) == open {
            self.workspace.fold_quick_group(&group);
        }
    }

    /// Change what is typed in the field with the keys.
    fn change_quick_field<T>(&mut self, change: impl FnOnce(&mut Input) -> T) -> Option<T> {
        match self.workspace.quick_actions.keys {
            KeysIn::List => None,
            KeysIn::Name => self.workspace.type_quick_action_name(change),
            KeysIn::Search => {
                let read = &mut self.workspace.quick_actions;
                read.panel_scroll = 0.0;
                Some(change(&mut read.search))
            }
        }
    }

    fn quick_field_key(&mut self, key: Option<&str>, press: &KeyPress, mods: EditorMods) -> bool {
        if mods.primary && self.quick_field_shortcut(key) {
            return true;
        }
        if let Some(k @ ("backspace" | "delete")) = key {
            self.change_quick_field(|input| apply_delete(&mut input.editor, k == "delete", mods));
            return true;
        }
        if key == Some("enter") {
            self.workspace.quick_actions.keys = KeysIn::List;
            return true;
        }
        if let Some(k) = key
            && self.change_quick_field(|input| apply_nav(&mut input.editor, k, 1, mods)) == Some(true)
        {
            return true;
        }
        self.quick_field_typed(press)
    }

    fn quick_field_typed(&mut self, press: &KeyPress) -> bool {
        let plain = !press.dead && press.mods.ctrl.is_none() && press.mods.super_.is_none();
        let types = plain && !press.text.is_empty();
        if types {
            self.type_in_quick_field(&press.text);
        }
        types
    }

    fn type_in_quick_field(&mut self, text: &str) {
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        if !clean.is_empty() {
            self.change_quick_field(|input| input.editor.insert_text(&clean));
        }
    }

    fn quick_field_shortcut(&mut self, key: Option<&str>) -> bool {
        let result = match key {
            Some("a") => {
                self.change_quick_field(|input| input.editor.select_all());
                Ok(())
            }
            Some("x") => self.cut_quick_field(),
            Some("c") => self.copy(),
            Some("v") => self.paste(),
            _ => return false,
        };
        if let Err(why) = result {
            self.workspace.say(why);
        }
        true
    }

    fn cut_quick_field(&mut self) -> Result<(), Said> {
        self.copy()?;
        self.change_quick_field(|input| input.editor.cut());
        Ok(())
    }

    /// A press on the field `hit`, at `x`: the keys go to it, before the
    /// character there.
    pub(super) fn click_quick_field(&mut self, hit: &Hit, x: f32) {
        let (keys, before, face) = match hit {
            Hit::SearchField => (KeysIn::Search, BEFORE_SEARCH, Face::UiMedium),
            _ => (KeysIn::Name, 0.0, Face::UiSemibold),
        };
        let had_keys = self.workspace.quick_actions.keys == keys;
        self.workspace.quick_actions.keys = keys;
        let (Some(at), Some(input)) = (self.quick_hit_rect(hit), self.workspace.quick_actions.field()) else { return };
        let (start, size) = (at.x + INSET + before, self.settings.ui_font_size);
        let room = if had_keys { at.right() - INSET - start } else { f32::INFINITY };
        let _guard = self.workspace.keyboard_pane().and_then(|id| self.pane_set(id)).map(|s| self.fonts.enter(s.id));
        let column = column_at(input, x - start, room, |t| self.fonts.measure(face, size, t));
        self.change_quick_field(|input| input.editor.click(0, column, false, false));
    }

    /// The text selected in the field with the keys (⌘C).
    pub(in crate::ui) fn quick_action_field_selection(&self) -> Option<String> {
        self.workspace.quick_actions.field()?.editor.selection_text().filter(|text| !text.is_empty())
    }

    /// Where a paste goes while a field of the section has the keys (⌘V).
    pub(in crate::ui) fn quick_action_form_paste(&self) -> Option<PasteTo> {
        if !self.workspace.quick_action_field_shown() {
            return None;
        }
        let draft = self.workspace.quick_actions.draft.as_ref().map(|d| d.number);
        Some(draft.map_or(PasteTo::QuickSearch, |draft| PasteTo::QuickAction { draft }))
    }

    /// The first line of `text` into the name of the form `draft`, or into the
    /// search for none, if that has the keys still.
    pub(in crate::ui) fn paste_into_quick_action(&mut self, draft: Option<u64>, text: &str) {
        let open = self.workspace.quick_actions.draft.as_ref().map(|d| d.number);
        if open == draft && self.workspace.quick_action_field_shown() {
            self.type_in_quick_field(text.lines().next().unwrap_or_default());
        }
        self.redraw();
    }

    /// What an input method composes for the field with the keys. Whether one
    /// has them.
    pub(in crate::ui) fn quick_actions_ime(&mut self, event: &ImeEvent) -> bool {
        if !self.workspace.quick_action_field_shown() {
            return false;
        }
        match event {
            ImeEvent::Preedit(text) => {
                let marked = (!text.is_empty()).then(|| text.clone());
                self.change_quick_field(|input| input.editor.marked = marked);
            }
            ImeEvent::Commit(text) => {
                self.change_quick_field(|input| input.editor.marked = None);
                self.type_in_quick_field(text);
            }
        }
        self.redraw();
        true
    }
}
