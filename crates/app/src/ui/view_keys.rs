//! Keys a view of the window's own takes: the settings form's font field,
//! a viewer, the settings tab's App section, and the window's own text
//! field (the viewer's find, a group's name). Its own module as the keys
//! that never reach a program.

use super::field_text::FieldText;
use super::input::KeyPress;
use super::viewer_controls::Zoom;
use super::{App, viewer};
use crate::model::commands::Command;
use crate::model::layout::PaneId;

/// A text field of the window's own over the model: the viewer's find, a
/// group's new name, or an inline sidebar create/rename field.
pub(super) struct Field {
    pub(super) what: FieldFor,
    pub(super) text: FieldText,
    /// Inline error message shown after a rejected submit (keeps field open).
    pub(super) error: Option<crate::language::Said>,
    /// The operation its text was sent as, until it is answered: nothing is
    /// sent twice, and no other's answer is this field's.
    pub(super) asked: Option<u64>,
}

/// What a [`Field`] is for.
#[derive(Clone)]
pub(super) enum FieldFor {
    /// Find in this viewer.
    Find(PaneId),
    /// A new name for this group of this machine.
    Rename(crate::model::machines::MachineId, yori_client::GroupId),
    /// Create a new file or folder inside `parent` on `machine`.
    NewEntry {
        machine: crate::model::machines::MachineId,
        pin: Option<yori_client::PinId>,
        parent: String,
        folder: bool,
    },
    /// Rename an existing file or folder row in the sidebar.
    RenameEntry { at: crate::model::files::InTree, folder: bool },
}

impl App {
    /// A key while the settings form's font field has the keyboard.
    pub(super) fn field_key(&mut self, press: &KeyPress) {
        self.redraw();
        let Some(field) = self.font_field.as_mut() else { return };
        match press.chord_key() {
            Some("escape") => self.font_field = None,
            Some("enter") => {
                let family = field.trim().to_string();
                self.font_field = None;
                if !family.is_empty() && family != self.settings.terminal_font {
                    let _ = self.save_setting("terminal_font", toml::Value::String(family));
                }
            }
            Some("backspace") => {
                field.pop();
            }
            _ if press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead => {
                let room = 128usize.saturating_sub(field.chars().count());
                field.extend(press.text.chars().filter(|c| !c.is_control()).take(room));
            }
            _ => {}
        }
    }

    /// The line and character of viewer `pane` at `(x, y)`, if it shows text.
    pub(super) fn viewer_position(&self, pane: PaneId, x: f32, y: f32) -> Option<(usize, usize)> {
        let g = self.workspace.win().geometry?;
        let v = self.workspace.viewers.get(&pane)?;
        v.doc()?;
        let (_, rect) = self.workspace.pane_rects().into_iter().find(|(p, _)| *p == pane)?;
        Some(viewer::position(v, g.terminal_rect(rect), self.cell, x, y))
    }

    /// A key in a viewer: edits when editable; otherwise scrolls text/Markdown
    /// or zooms an image/SVG canvas, and Escape ends its search.
    pub(super) fn viewer_key(&mut self, pane: PaneId, press: &KeyPress) {
        if self.editor_key(pane, press) {
            return;
        }
        let Some(v) = self.workspace.viewers.get(&pane) else { return };
        let taken = if v.shows_image_canvas() {
            self.picture_key(pane, press)
        } else if v.shows_markdown_preview() {
            self.markdown_key(pane, press)
        } else {
            self.file_text_key(pane, press)
        };
        if taken {
            self.redraw();
        }
    }

    /// A key in a viewer showing a picture: whether it is one that zooms it.
    fn picture_key(&mut self, pane: PaneId, press: &KeyPress) -> bool {
        let zoom = match press.chord_key() {
            Some("equal") | Some("plus") => Zoom::In,
            Some("minus") => Zoom::Out,
            Some("0") => Zoom::ToggleFit,
            _ => return false,
        };
        self.zoom_viewer(pane, zoom);
        true
    }

    /// A key in a Markdown preview: whether it is one that scrolls it.
    fn markdown_key(&mut self, pane: PaneId, press: &KeyPress) -> bool {
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return false };
        let line = self.cell.1.max(1.0) * 2.0;
        let page = (v.rows.max(2) as f32 * self.cell.1).max(line);
        match press.chord_key() {
            Some("up") => v.scroll_markdown(-line),
            Some("down") => v.scroll_markdown(line),
            Some("pageup") => v.scroll_markdown(-page),
            Some("pagedown") | Some("space") => v.scroll_markdown(page),
            Some("home") => v.md_scroll = 0.0,
            Some("end") => v.md_scroll = v.md_max_scroll,
            _ => return false,
        }
        true
    }

    /// A key in a viewer showing text that isn't edited: whether it is one that
    /// scrolls it, or ends its search.
    fn file_text_key(&mut self, pane: PaneId, press: &KeyPress) -> bool {
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return false };
        let page = v.rows.max(2) as isize - 1;
        match press.chord_key() {
            Some("up") => v.scroll(-1),
            Some("down") => v.scroll(1),
            Some("pageup") => v.scroll(-page),
            Some("pagedown") | Some("space") => v.scroll(page),
            Some("home") => v.scroll(isize::MIN / 2),
            Some("end") => v.scroll(isize::MAX / 2),
            Some("escape") => v.find = None,
            _ => return false,
        }
        true
    }

    /// A key in the settings tab's App section: arrows, Page Up and Down,
    /// Home and End scroll it, as in a viewer; over the snippets, some are
    /// their rows'.
    pub(super) fn settings_key(&mut self, press: &KeyPress) {
        if self.snippet_row_key(press) {
            return;
        }
        let line = self.cell.1.max(1.0) * 2.0;
        let page = (self.workspace.settings_page - line).max(line);
        let to = match press.chord_key() {
            Some("up") => self.workspace.settings_scroll - line,
            Some("down") => self.workspace.settings_scroll + line,
            Some("pageup") => self.workspace.settings_scroll - page,
            Some("pagedown") | Some("space") => self.workspace.settings_scroll + page,
            Some("home") => 0.0,
            Some("end") => self.workspace.settings_most,
            _ => return,
        };
        self.workspace.settings_scroll = to.clamp(0.0, self.workspace.settings_most);
        self.redraw();
    }

    /// A key in the window's own field (the viewer's find, a group's name, or
    /// an inline sidebar create/rename field).
    pub(super) fn text_field_key(&mut self, press: &KeyPress) {
        self.redraw();
        let Some(field) = self.ui_mut().field.as_mut() else { return };
        match press.chord_key() {
            Some("escape") => self.ui_mut().field = None,
            _ if field.asked.is_some() => {}
            Some("enter") => self.field_enter(),
            _ => {
                if edit(&mut field.text, press) {
                    field.error = None;
                    self.find_as_typed();
                }
            }
        }
    }

    /// The viewer's find field changed: search as typed, unless the file
    /// is too big to search on every key (`Viewer::finds_as_typed`), when
    /// Enter searches; an emptied field always ends the search.
    fn find_as_typed(&mut self) {
        let Some(Field { what: FieldFor::Find(pane), text, .. }) = &self.ui().field else { return };
        let text = text.as_str();
        let small = self.workspace.viewers.get(pane).is_none_or(|v| v.finds_as_typed());
        if small || text.is_empty() {
            let query = text.to_string();
            let _ = self.workspace.run(Command::ViewerFind, &[query]);
        }
    }

    /// Enter in the window's field: the next match, the group's new name, or
    /// submitting an inline sidebar create/rename.
    pub(super) fn field_enter(&mut self) {
        let waiting = self.ui().field.as_ref().filter(|f| f.asked.is_none());
        let Some((what, text)) = waiting.map(|f| (f.what.clone(), f.text.as_str().to_string())) else { return };
        match what {
            FieldFor::Find(_) => {
                let same =
                    self.workspace.shown_viewer().and_then(|(_, v)| v.find.as_ref()).is_some_and(|f| f.query == text);
                let command = if same { Command::ViewerFindNext } else { Command::ViewerFind };
                let args = if same { Vec::new() } else { vec![text] };
                let _ = self.run_command(command, &args);
            }
            FieldFor::Rename(machine, group) => {
                self.ui_mut().field = None;
                if let Err(why) = self.workspace.rename_group(&machine, group, &text) {
                    self.workspace.say(why);
                }
            }
            FieldFor::NewEntry { machine, pin, parent, folder } => {
                let asked = if folder {
                    self.workspace.create_folder_in(&machine, &parent, &text, pin)
                } else {
                    self.workspace.create_file_in(&machine, &parent, &text)
                };
                self.field_sent(asked.map(Some));
            }
            FieldFor::RenameEntry { at, folder } => {
                let asked = self.workspace.rename_entry(&at.machine, &at.path, &text, folder);
                self.field_sent(asked);
            }
        }
        self.redraw();
    }

    /// The sidebar's field was sent as an operation, was refused before it
    /// was, or had nothing to change, and closes.
    fn field_sent(&mut self, asked: Result<Option<u64>, crate::language::Said>) {
        let ui = self.ui_mut();
        let Some(field) = ui.field.as_mut() else { return };
        match asked {
            Ok(Some(op)) => field.asked = Some(op),
            Ok(None) => ui.field = None,
            Err(why) => field.error = Some(why),
        }
    }

    /// Operation `op` was answered: the field it was typed in closes, or says
    /// why it wasn't done.
    pub(super) fn field_answered(&mut self, op: u64, refused: Option<crate::language::Said>) {
        let asked = |field: &&mut Option<Field>| field.as_ref().is_some_and(|f| f.asked == Some(op));
        let Some(field) = self.wins.values_mut().map(|ui| &mut ui.field).find(asked) else { return };
        match (field.as_mut(), refused) {
            (Some(f), Some(why)) => (f.asked, f.error) = (None, Some(why)),
            _ => *field = None,
        }
    }
}

/// Put into `text` what `press` types, or edit it as the key does: whether it
/// is such a press.
fn edit(text: &mut FieldText, press: &KeyPress) -> bool {
    let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
    press.chord_key().is_some_and(|key| text.press(key)) || plain && text.insert(&press.text)
}
