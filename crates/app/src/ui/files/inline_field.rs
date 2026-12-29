//! Inline sidebar input field for creating a new file/folder or renaming an
//! existing entry, with selected-prefix highlight (for filename stem on rename)
//! and an inline error message below when a submit is rejected.

use super::super::canvas::Canvas;
use super::super::scene::{Target, baseline};
use super::super::text::Face;
use super::{Editing, InlineEntryField, NewEntryField, file_icon, folder_icon, text};
use crate::language::Theirs;
use crate::model::files::InTree;
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::settings::FolderMode;
use crate::model::sidebar::{CHILD, FOLDER_ROW, INDENT, Placed, Row, TREE_GAP};
use crate::model::workspace::Workspace;
use yori_client::PinId;

const ICON: f32 = 11.0;
const ERROR_HEIGHT: f32 = 18.0;

/// How much taller the rows are drawn than they are laid out, for the field
/// open among them.
pub(in crate::ui) fn extra_height(w: &Workspace, rows: &[Placed], editing: &Editing<'_>) -> f32 {
    rows.iter().map(|p| extra_under(w, &p.row, editing)).sum()
}

/// What is drawn between `row` and the next: the new entry's row in it, or
/// why its own field's text was refused.
pub(in crate::ui) fn extra_under(w: &Workspace, row: &Row, editing: &Editing<'_>) -> f32 {
    let renaming = editing.renaming_entry.as_ref().filter(|(at, _)| is_entry(row, at));
    let creating = editing.new_entry.as_ref().filter(|n| new_entry_after(w, row, n).is_some());
    renaming.map_or(0.0, |(_, field)| error_height(field)) + creating.map_or(0.0, new_entry_height)
}

fn is_entry(row: &Row, at: &InTree) -> bool {
    matches!(row, Row::Entry { machine, pin, path, .. }
        if machine == &at.machine && *pin == at.pin && path == &at.path)
}

fn new_entry_height(new_entry: &NewEntryField<'_>) -> f32 {
    FOLDER_ROW + error_height(&new_entry.field) + TREE_GAP
}

fn error_height(field: &InlineEntryField<'_>) -> f32 {
    if field.error.is_some() { ERROR_HEIGHT } else { 0.0 }
}

/// Draw the new entry's row where `below` is, the room right under `parent`,
/// if it goes there and is in `view`.
pub(in crate::ui) fn draw_new_entry_under(c: &mut Canvas, w: &Workspace, parent: &Placed, below: Rect, view: Rect) {
    let Some(new_entry) = &c.look.files.new_entry else { return };
    let Some((depth, indent)) = new_entry_after(w, &parent.row, new_entry) else { return };
    if below.y + new_entry_height(new_entry) <= view.y || below.y >= view.bottom() {
        return;
    }
    let x = below.x + parent.indent + indent;
    draw_new_entry(c, Rect::new(x, below.y, (below.right() - x).max(0.0), FOLDER_ROW), depth, new_entry);
}

/// Draw an inline text input inside `row`, starting at `text_x`, with accent
/// ring (or error border), optional selected prefix highlight, and caret.
pub(in crate::ui) fn draw_input(c: &mut Canvas, row: Rect, text_x: f32, field: &InlineEntryField<'_>) {
    let ui = c.ui();
    let base = super::super::sidebar::text_size(c.look);
    let box_rect =
        Rect::new(text_x - 4.0, row.y + (row.h - 22.0) / 2.0, (row.right() - 6.0 - text_x + 4.0).max(20.0), 22.0);
    let border = if field.error.is_some() { ui.needs_you_text } else { ui.accent };
    c.s.boxed(box_rect, ui.field, border, 1.0, 5.0);

    let shown = c.fonts.fit(Face::Ui, base, field.text, (box_rect.w - 12.0).max(0.0));
    // Cut to fit, the caret is at most where the text is cut.
    let before = shown.get(..field.caret).unwrap_or(&shown);
    let caret_x = c.fonts.measure(Face::Ui, base, before);
    if field.selected {
        let selection = Rect::new(text_x, box_rect.y + 3.0, caret_x, box_rect.h - 6.0);
        c.s.rect(selection, ui.accent.with_alpha(0.28), 3.0);
    }
    let b = baseline(c.fonts, Face::Ui, base, row.y, row.h);
    text(c.s, text_x, b, Face::Ui, base, ui.text, c.look.show(Theirs::typed(shown)));
    c.s.rect(Rect::new(text_x + caret_x + 1.0, row.y + (row.h - 14.0) / 2.0, 1.5, 14.0), border, 0.0);
    c.s.unnamed_area(box_rect, Target::SidebarInlineField);

    if let Some(why) = field.error {
        let small = base * 11.0 / 13.0;
        let err_rect = Rect::new(box_rect.x, box_rect.bottom() + 2.0, box_rect.w, ERROR_HEIGHT - 2.0);
        let msg = c.fonts.fit_shown(Face::Ui, small, c.look.show(why.clone()), err_rect.w);
        let eb = baseline(c.fonts, Face::Ui, small, err_rect.y, err_rect.h);
        text(c.s, err_rect.x + 2.0, eb, Face::Ui, small, ui.needs_you_text, msg);
    }
}

/// Whether `row` is the parent directly above which `new_entry` should appear,
/// returning the child tree depth for the inline creation row.
fn new_entry_after(w: &Workspace, row: &Row, new_entry: &NewEntryField<'_>) -> Option<(usize, f32)> {
    if let Row::FolderNav { machine, pin, current, .. } = row {
        return goes_in(new_entry, machine, *pin, current).then_some((0, 0.0));
    }
    if w.files.folder_mode != FolderMode::Tree {
        return None;
    }
    tree_new_entry_after(w, row, new_entry)
}

fn tree_new_entry_after(w: &Workspace, row: &Row, new_entry: &NewEntryField<'_>) -> Option<(usize, f32)> {
    match row {
        Row::Machine(machine) if goes_in(new_entry, machine, None, &w.active_folder(machine)) => Some((0, 0.0)),
        Row::Pin { machine, pin, folder, group, .. }
            if goes_in(new_entry, machine, Some(*pin), &folder.to_string_lossy()) =>
        {
            Some((0, if group.is_some() { 2.0 * CHILD } else { CHILD }))
        }
        Row::Entry { machine, pin, path, folder: true, depth, .. } if goes_in(new_entry, machine, *pin, path) => {
            Some((*depth + 1, 0.0))
        }
        _ => None,
    }
}

/// Whether `new_entry` is made in the folder `path` of the tree under `pin`,
/// or under `machine` itself.
fn goes_in(new_entry: &NewEntryField<'_>, machine: &MachineId, pin: Option<PinId>, path: &str) -> bool {
    machine == new_entry.machine && pin == new_entry.pin && path == new_entry.parent
}

/// Draw the transient inline row for creating a new file or folder.
fn draw_new_entry(c: &mut Canvas, row: Rect, depth: usize, new_entry: &NewEntryField<'_>) {
    let x = row.x + INDENT * (depth as f32);
    let r = Rect::new(x, row.y, (row.right() - x).max(0.0), FOLDER_ROW);
    let icon_x = r.x + 6.0 + 14.0;
    let icon_y = r.y + (r.h - ICON) / 2.0;
    if new_entry.folder {
        folder_icon(c.s, icon_x, icon_y, ICON, c.ui().accent);
    } else {
        file_icon(c.s, icon_x, icon_y, ICON, c.ui().accent);
    }
    draw_input(c, r, icon_x + 18.0, &new_entry.field);
}
