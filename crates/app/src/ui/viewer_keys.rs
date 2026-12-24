//! Keyboard handling for an inline-editable viewer tab: multi-cursor motions,
//! word/line/document navigation, undo/redo, clipboard cut/copy/paste, and save.

use super::App;
use super::input::KeyPress;
use crate::model::keymap::Platform;
use crate::model::layout::PaneId;
use crate::model::viewer::Editor;

#[derive(Clone, Copy)]
pub(super) struct EditorMods {
    mac: bool,
    /// ⌘ on the Mac, Ctrl elsewhere.
    pub(super) primary: bool,
    word: bool,
    pub(super) shift: bool,
    alt: bool,
    cmd: bool,
}

impl EditorMods {
    /// Those held with `press`, as `platform` uses them.
    pub(super) fn of(press: &KeyPress, platform: Platform) -> EditorMods {
        let mac = platform == Platform::Mac;
        EditorMods {
            mac,
            primary: if mac { press.mods.super_.is_some() } else { press.mods.ctrl.is_some() },
            word: if mac { press.mods.alt.is_some() } else { press.mods.ctrl.is_some() },
            shift: press.mods.shift.is_some(),
            alt: press.mods.alt.is_some(),
            cmd: mac && press.mods.super_.is_some(),
        }
    }
}

impl App {
    /// Handle a key press inside an editable viewer tab. Returns `true` if the
    /// key was handled (so read-only scrolling does not run).
    pub(super) fn editor_key(&mut self, pane: PaneId, press: &KeyPress) -> bool {
        if !self.workspace.viewers.get(&pane).is_some_and(|v| v.is_editable()) {
            return false;
        }
        let mods = EditorMods::of(press, self.platform);
        let key = press.chord_key();
        if mods.primary && self.editor_shortcut(pane, key, mods) {
            return true;
        }
        if self.editor_nav(pane, key, mods) || self.editor_edit_key(pane, key, press, mods) {
            self.workspace.maybe_highlight_viewer(pane);
            self.redraw();
        }
        true
    }

    /// Primary-modifier shortcuts (`⌘`/`Ctrl`) inside the inline editor.
    fn editor_shortcut(&mut self, pane: PaneId, key: Option<&str>, m: EditorMods) -> bool {
        if m.alt {
            return self.editor_alt_arrow(pane, key);
        }
        if key == Some("z") {
            self.editor_undo_redo(pane, m.shift);
            return true;
        }
        if m.shift {
            return false;
        }
        self.editor_plain_shortcut(pane, key, m.mac)
    }

    fn editor_alt_arrow(&mut self, pane: PaneId, key: Option<&str>) -> bool {
        match key {
            Some("up") => self.editor_cursor_op(pane, |e| e.add_cursor_vertical(-1)),
            Some("down") => self.editor_cursor_op(pane, |e| e.add_cursor_vertical(1)),
            _ => return false,
        }
        true
    }

    fn editor_plain_shortcut(&mut self, pane: PaneId, key: Option<&str>, mac: bool) -> bool {
        match key {
            Some("s") => self.editor_save(pane),
            Some("x") => self.editor_cut(pane),
            Some("d") => self.editor_cursor_op(pane, |e| {
                e.select_next_occurrence();
            }),
            _ if !mac => return self.editor_non_mac_shortcut(pane, key),
            _ => return false,
        }
        true
    }

    fn editor_non_mac_shortcut(&mut self, pane: PaneId, key: Option<&str>) -> bool {
        match key {
            Some("y") => self.editor_undo_redo(pane, true),
            Some("c") => self.editor_copy(),
            Some("v") => self.editor_paste(),
            Some("a") => {
                if let Some(v) = self.workspace.viewers.get_mut(&pane) {
                    v.select_all();
                }
                self.redraw();
            }
            _ => return false,
        }
        true
    }

    fn editor_save(&mut self, pane: PaneId) {
        if let Err(why) = self.workspace.save_viewer(pane, false) {
            self.workspace.say(why);
        }
        self.redraw();
    }

    fn editor_undo_redo(&mut self, pane: PaneId, redo: bool) {
        if let Some(v) = self.workspace.viewers.get_mut(&pane) {
            v.edit(|e| if redo { e.redo() } else { e.undo() });
        }
        self.workspace.maybe_highlight_viewer(pane);
        self.redraw();
    }

    fn editor_cut(&mut self, pane: PaneId) {
        let cut = self.workspace.viewers.get_mut(&pane).and_then(|v| v.edit(|e| e.cut())).flatten();
        if let Some(text) = cut
            && let Ok(clipboard) = &self.clipboard
            && let Err(why) = clipboard.write(&text)
        {
            self.workspace.say(why);
        }
        self.workspace.maybe_highlight_viewer(pane);
        self.redraw();
    }

    fn editor_copy(&mut self) {
        if let Err(why) = self.copy() {
            self.workspace.say(why);
        }
        self.redraw();
    }

    fn editor_paste(&mut self) {
        if let Err(why) = self.paste() {
            self.workspace.say(why);
        }
        self.redraw();
    }

    fn editor_cursor_op(&mut self, pane: PaneId, op: impl FnOnce(&mut Editor)) {
        if let Some(v) = self.workspace.viewers.get_mut(&pane) {
            v.edit(op);
        }
        self.redraw();
    }

    /// Arrow, Home/End, and Page Up/Down cursor navigation.
    fn editor_nav(&mut self, pane: PaneId, key: Option<&str>, m: EditorMods) -> bool {
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return false };
        let page = v.rows.max(2) as isize - 1;
        let Some(k) = key else { return false };
        v.edit(|e| apply_nav(e, k, page, m)).unwrap_or(false)
    }

    /// Escape, Enter, Tab, Backspace, Delete, and printable text input.
    fn editor_edit_key(&mut self, pane: PaneId, key: Option<&str>, press: &KeyPress, m: EditorMods) -> bool {
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return false };
        match key {
            Some("escape") => {
                if !v.edit(|e| e.collapse_cursors()).unwrap_or(false) {
                    v.find = None;
                }
                true
            }
            Some("enter") => v.edit(|e| e.insert_newline()).is_some(),
            Some("tab") => v.edit(|e| if m.shift { e.outdent() } else { e.indent() }).is_some(),
            Some("backspace" | "delete") => v.edit(|e| apply_delete(e, key == Some("delete"), m)).is_some(),
            _ => editor_printable(v, press),
        }
    }
}

pub(super) fn apply_nav(e: &mut Editor, key: &str, page: isize, m: EditorMods) -> bool {
    match key {
        "left" => move_horizontal(e, false, m),
        "right" => move_horizontal(e, true, m),
        "up" => move_vertical_edge(e, false, m),
        "down" => move_vertical_edge(e, true, m),
        "home" => move_line_or_doc(e, false, m),
        "end" => move_line_or_doc(e, true, m),
        "pageup" => e.move_vertical(-page, m.shift),
        "pagedown" => e.move_vertical(page, m.shift),
        _ => return false,
    }
    true
}

fn move_horizontal(e: &mut Editor, right: bool, m: EditorMods) {
    match (right, m.cmd, m.word) {
        (false, true, _) => e.move_line_start(m.shift),
        (true, true, _) => e.move_line_end(m.shift),
        (false, false, true) => e.move_word_left(m.shift),
        (true, false, true) => e.move_word_right(m.shift),
        (false, false, false) => e.move_left(m.shift),
        (true, false, false) => e.move_right(m.shift),
    }
}

fn move_vertical_edge(e: &mut Editor, down: bool, m: EditorMods) {
    match (down, m.cmd) {
        (false, true) => e.move_doc_start(m.shift),
        (true, true) => e.move_doc_end(m.shift),
        (false, false) => e.move_vertical(-1, m.shift),
        (true, false) => e.move_vertical(1, m.shift),
    }
}

fn move_line_or_doc(e: &mut Editor, end: bool, m: EditorMods) {
    match (end, m.primary) {
        (false, true) => e.move_doc_start(m.shift),
        (true, true) => e.move_doc_end(m.shift),
        (false, false) => e.move_line_start(m.shift),
        (true, false) => e.move_line_end(m.shift),
    }
}

pub(super) fn apply_delete(e: &mut Editor, forward: bool, m: EditorMods) {
    match (forward, m.cmd, m.word) {
        (false, true, _) => e.backspace_line(),
        (false, false, true) => e.backspace_word(),
        (false, false, false) => e.backspace(),
        (true, _, true) => e.delete_word_forward(),
        (true, _, false) => e.delete_forward(),
    }
}

fn editor_printable(v: &mut crate::model::viewer::Viewer, press: &KeyPress) -> bool {
    if press.mods.ctrl.is_some() || press.mods.super_.is_some() || press.dead || press.text.is_empty() {
        return false;
    }
    let text: String = press.text.chars().filter(|c| !c.is_control()).collect();
    if text.is_empty() {
        return false;
    }
    v.edit(|e| e.insert_text(&text));
    true
}
