//! The snippets' keys: the form's while it is open, else the rows'. None of
//! them reaches a program. Text gets here by keys, by a paste asked in a
//! field, and by input methods, and by nothing else.

use crate::language::Said;
use crate::model::commands::{Command, CommandGroup};
use crate::model::keymap::Platform;
use crate::model::snippets::Field;
use crate::ui::App;
use crate::ui::ime::ImeEvent;
use crate::ui::input::KeyPress;
use crate::ui::user_event::PasteTo;
use crate::ui::viewer_keys::{EditorMods, apply_delete, apply_nav};
use yori_vt::KeyAction;

/// The field a key was pressed in, and in which draft: a held key's repeats
/// are typed only there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) struct PressedIn {
    code: yori_vt::Key,
    draft: u64,
    field: Field,
}

impl App {
    /// `press`, if the open form took it. An app key it has no use for runs
    /// as anywhere, the draft kept.
    pub(in crate::ui) fn snippet_form_took_key(&mut self, press: &KeyPress) -> bool {
        if !self.workspace.snippet_form_shown() || press.action == KeyAction::Release {
            return false;
        }
        if !self.pressed_in_this_field(press) {
            self.app_keys.insert(press.code);
            return true;
        }
        let mods = EditorMods::of(press, self.platform);
        let saves = press.chord_key() == Some("enter") && mods.primary;
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if !saves && bound.is_some_and(runs_over_the_form) {
            return false;
        }
        // The form's keys never reach a program, released either.
        self.app_keys.insert(press.code);
        self.redraw();
        if saves {
            self.workspace.save_draft(self.paste_reading);
        } else if !(mods.primary && self.form_shortcut(press.chord_key(), mods)) {
            self.form_key(press, mods);
        }
        true
    }

    /// Whether `press` is new, or repeats one made in the field that has the
    /// keys. Else it is held since before: the Enter that opened the form, or
    /// that left Name.
    fn pressed_in_this_field(&mut self, press: &KeyPress) -> bool {
        let Some(draft) = &self.workspace.snippets.draft else { return false };
        let pressed = PressedIn { code: press.code, draft: draft.number, field: draft.field };
        if press.action == KeyAction::Press {
            self.snippet_press = Some(pressed);
        }
        self.snippet_press == Some(pressed)
    }

    /// The editor's own shortcuts with ⌘ (Ctrl off the Mac), where the keymap
    /// has none on them.
    fn form_shortcut(&mut self, key: Option<&str>, mods: EditorMods) -> bool {
        let mac = self.platform == Platform::Mac;
        let result = match key {
            Some("z") => {
                self.workspace.change_draft(|d| if mods.shift { d.focused().redo() } else { d.focused().undo() });
                Ok(())
            }
            Some("x") => self.form_cut(),
            Some("y") if !mac => {
                self.workspace.change_draft(|d| d.focused().redo());
                Ok(())
            }
            _ => match clipboard_command(key).filter(|_| !mac) {
                Some(command) => self.run_command(command, &[]),
                None => return false,
            },
        };
        if let Err(why) = result {
            self.workspace.say(why);
        }
        true
    }

    /// A key typed in the form.
    fn form_key(&mut self, press: &KeyPress, mods: EditorMods) {
        let Some(field) = self.workspace.snippets.draft.as_ref().map(|d| d.field) else { return };
        if let Some(next) = field_after(press.chord_key(), field, mods.shift) {
            return self.focus_snippet_field(next);
        }
        match press.chord_key() {
            Some("escape") => self.workspace.cancel_draft(),
            Some("enter") => {
                self.workspace.change_draft(|d| d.focused().insert_newline());
            }
            Some("tab") => {
                self.workspace.change_draft(|d| d.type_text("\t"));
            }
            Some(key @ ("backspace" | "delete")) => {
                self.workspace.change_draft(|d| apply_delete(d.focused(), key == "delete", mods));
            }
            key => self.form_move_or_type(key, press, mods),
        }
    }

    fn form_move_or_type(&mut self, key: Option<&str>, press: &KeyPress, mods: EditorMods) {
        let page = 10;
        let moved = key.and_then(|k| self.workspace.change_draft(|d| apply_nav(d.focused(), k, page, mods)));
        let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
        if moved != Some(true) && plain {
            self.workspace.change_draft(|d| d.type_text(&press.text.replace(char::is_control, "")));
        }
    }

    /// Give `field` the keys. An input method composing in the other is
    /// reset, so what it had goes nowhere.
    pub(super) fn focus_snippet_field(&mut self, field: Field) {
        if self.workspace.change_draft(|d| d.focus(field)) == Some(true) {
            self.reset_ime();
        }
    }

    /// ⌘C in the form: what is selected in the field with the keys.
    pub(in crate::ui) fn form_selection(&self) -> Option<String> {
        let draft = self.workspace.snippets.draft.as_ref()?;
        draft.input(draft.field).editor.selection_text().filter(|text| !text.is_empty())
    }

    fn form_cut(&mut self) -> Result<(), Said> {
        let clipboard = self.clipboard.as_ref().map_err(|why| why.clone())?;
        match self.workspace.change_draft(|d| d.focused().cut()).flatten() {
            Some(text) => clipboard.write(&text),
            None => Ok(()),
        }
    }

    /// Where a paste asked now goes, with the form open: this draft and the
    /// field that has the keys, whatever has them once it is read.
    pub(in crate::ui) fn form_paste(&self) -> Option<PasteTo> {
        let draft = self.workspace.snippets.draft.as_ref().filter(|_| self.workspace.snippet_form_shown())?;
        Some(PasteTo::Snippet { draft: draft.number, field: draft.field })
    }

    /// The clipboard was read for `field` of draft `number`: dropped if that
    /// draft has gone.
    pub(in crate::ui) fn paste_into_snippet(&mut self, number: u64, field: Field, text: &str) {
        if self.workspace.snippets.draft.as_ref().is_some_and(|d| d.number == number) {
            self.workspace.change_draft(|d| {
                d.error = d.paste(field, text).err();
                d.input_mut(field).follow_caret();
            });
        }
        self.redraw();
    }

    /// What an input method said, for the field with the keys.
    pub(in crate::ui) fn ime_into_snippet(&mut self, event: ImeEvent) {
        self.workspace.change_draft(|d| match event {
            ImeEvent::Preedit(text) => d.focused().marked = (!text.is_empty()).then_some(text),
            ImeEvent::Commit(text) => {
                d.focused().marked = None;
                d.type_text(&text);
            }
        });
    }

    /// A key with no form open: the arrows move over "New snippet" and the
    /// rows, Enter opens one, Delete asks to delete it. Whether it was one.
    pub(in crate::ui) fn snippet_row_key(&mut self, press: &KeyPress) -> bool {
        if !self.workspace.snippets_shown() {
            return false;
        }
        match press.chord_key() {
            Some("up") => self.workspace.step_snippet_row(-1),
            Some("down") => self.workspace.step_snippet_row(1),
            // The same key held must not go on to answer or type in what
            // it opened.
            Some("enter") if press.action == KeyAction::Press => self.workspace.open_snippet_row(),
            Some("delete" | "backspace") if press.action == KeyAction::Press => {
                if let Some(row) = self.workspace.snippets.row.clone() {
                    self.workspace.ask_to_delete_snippet(&row);
                }
            }
            _ => return false,
        }
        self.redraw();
        true
    }
}

/// The command `key` with Ctrl means in a text field off the Mac, where the
/// app's own keys for them have Shift too.
fn clipboard_command(key: Option<&str>) -> Option<Command> {
    match key? {
        "a" => Some(Command::SelectAll),
        "c" => Some(Command::Copy),
        "v" => Some(Command::Paste),
        _ => None,
    }
}

/// The field that `key`, pressed in `field`, gives the keys to: Enter and Tab
/// go on from Name, and Shift+Tab goes back to it.
fn field_after(key: Option<&str>, field: Field, shift: bool) -> Option<Field> {
    match (key?, field) {
        ("tab", _) if shift => Some(Field::Name),
        ("enter" | "tab", Field::Name) => Some(Field::Command),
        _ => None,
    }
}

/// Whether `command` runs as anywhere while the form is open: all but what
/// types into or scrolls a terminal, whose keys the field uses.
fn runs_over_the_form(command: Command) -> bool {
    let edits = matches!(command, Command::Copy | Command::Paste | Command::SelectAll | Command::CreateSnippet);
    edits || command.group() != CommandGroup::Typing
}
