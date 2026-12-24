//! Keys a view of the window's own takes: the settings form's font field,
//! a viewer, the settings tab's App section, and the window's own text
//! field (the viewer's find, a group's name). Its own module as the keys
//! that never reach a program.

use super::input::KeyPress;
use super::{App, Field, FieldFor, viewer};
use crate::model::commands::Command;
use crate::model::layout::PaneId;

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

    /// A key in a viewer: edits when editable; otherwise arrows, Page Up/Down,
    /// Home and End scroll it, and Escape ends its search.
    pub(super) fn viewer_key(&mut self, pane: PaneId, press: &KeyPress) {
        if self.editor_key(pane, press) {
            return;
        }
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return };
        let page = v.rows.max(2) as isize - 1;
        match press.chord_key() {
            Some("up") => v.scroll(-1),
            Some("down") => v.scroll(1),
            Some("pageup") => v.scroll(-page),
            Some("pagedown") | Some("space") => v.scroll(page),
            Some("home") => v.scroll(isize::MIN / 2),
            Some("end") => v.scroll(isize::MAX / 2),
            Some("escape") => v.find = None,
            _ => return,
        }
        self.redraw();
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

    /// A key in the window's own field (the viewer's find, a group's name).
    pub(super) fn text_field_key(&mut self, press: &KeyPress) {
        self.redraw();
        let Some(field) = self.ui_mut().field.as_mut() else { return };
        match press.chord_key() {
            Some("escape") => self.ui_mut().field = None,
            Some("enter") => self.field_enter(),
            Some("backspace") => {
                field.text.pop();
                self.find_as_typed();
            }
            _ if press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead => {
                let room = 128usize.saturating_sub(field.text.chars().count());
                field.text.extend(press.text.chars().filter(|c| !c.is_control()).take(room));
                self.find_as_typed();
            }
            _ => {}
        }
    }

    /// The viewer's find field changed: search as typed, unless the file
    /// is too big to search on every key (`Viewer::finds_as_typed`), when
    /// Enter searches; an emptied field always ends the search.
    fn find_as_typed(&mut self) {
        let Some(Field { what: FieldFor::Find(pane), text }) = &self.ui().field else { return };
        let small = self.workspace.viewers.get(pane).is_none_or(|v| v.finds_as_typed());
        if small || text.is_empty() {
            let query = text.clone();
            let _ = self.workspace.run(Command::ViewerFind, &[query]);
        }
    }

    /// Enter in the window's field: the next match, or the group's new name.
    pub(super) fn field_enter(&mut self) {
        let Some(field) = self.ui().field.as_ref() else { return };
        match field.what.clone() {
            FieldFor::Find(_) => {
                let query = field.text.clone();
                let same =
                    self.workspace.shown_viewer().and_then(|(_, v)| v.find.as_ref()).is_some_and(|f| f.query == query);
                let command = if same { Command::ViewerFindNext } else { Command::ViewerFind };
                let args = if same { Vec::new() } else { vec![query] };
                let _ = self.run_command(command, &args);
            }
            FieldFor::Rename(machine, group) => {
                let name = field.text.clone();
                self.ui_mut().field = None;
                if let Err(why) = self.workspace.rename_group(&machine, group, &name) {
                    self.workspace.say(why);
                }
            }
        }
        self.redraw();
    }
}
