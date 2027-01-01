//! An entry of a machine's folder tree in the sidebar: lit while hovered
//! or shown in the viewer, its chevron and mark, its name, and, hovered,
//! its quick actions (resolved from `actions.toml` for `folder` or `file`,
//! capped at 4 or 3 narrow, with `···` for the rest).

use super::super::canvas::Canvas;
use super::super::row_look::RADIUS;
use super::super::scene::Target;
use super::super::sidebar_drop::DropHighlight;
use super::Editing;
use super::inline_field;
use super::pin_row::{ButtonsRow, draw_placed, place_buttons, push_placed_hits};
use super::tree_entry::{Entry, FolderMark, Lit, entry_x};
use crate::language::Theirs;
use crate::language::messages::files;
use crate::model::files::InTree;
use crate::model::layout::Rect;
use crate::model::settings::FolderMode;
use crate::model::sidebar::INDENT;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionRow, MoreAnchor, PressedAt};

/// The entry a row draws.
pub(in crate::ui) struct EntryRow<'a> {
    /// Where it is.
    pub at: InTree,
    /// Its name.
    pub name: &'a str,
    /// It is a folder.
    pub folder: bool,
    /// A folder drawn open.
    pub expanded: bool,
    /// How deep it is.
    pub depth: usize,
}

/// One entry's row in `row`.
pub(super) fn entry_row(c: &mut Canvas, w: &Workspace, row: Rect, e: &EntryRow, editing: &Editing) {
    let on = w.machines.get(&e.at.machine).map(|m| m.name.clone()).unwrap_or_default();
    // Home's entries under the machine's name, each level's chevron under
    // its folder's icon.
    let x = row.x + INDENT * (e.depth as f32);
    let r = Rect::new(x, row.y, (row.right() - x).max(0.0), row.h);
    let drop_on = editing.drop_highlight.is_some_and(|h| matches!(h, DropHighlight::Entry(at) if at == &e.at));
    if drop_on {
        c.s.boxed(r, c.ui().selected.with_alpha(0.8), c.ui().accent, 1.0, RADIUS);
    }
    let mark = folder_mark(w, e.expanded);
    if let Some((at, field)) = &editing.renaming_entry
        && *at == &e.at
    {
        let entry = Entry { row: r, x: entry_x(r, 0), name: e.name, folder: e.folder, mark, lit: Lit::Plain };
        let nx = entry.icons(c);
        inline_field::draw_input(c, r, nx, field);
        return;
    }
    let action_row = ActionRow::Entry { at: e.at.clone(), folder: e.folder };
    let target = Target::Entry { at: e.at.clone(), folder: e.folder };
    let row_menu_open = w.row_has_quick_menu(&action_row);
    let more_open = w.win().quick_more.as_ref().is_some_and(|m| m.from == MoreAnchor::Row(action_row.clone()));
    let buttons = ButtonsRow { row: &action_row, rect: r, name: e.name, on: &on };
    let placed = place_buttons(w, c.s.list_slot(), buttons);
    let hovered = row_menu_open
        || c.look.hover.as_ref() == Some(&target)
        || placed.0.iter().any(|s| c.look.hover.as_ref() == Some(&s.target));
    let shown = w.shown_viewer().is_some_and(|(_, v)| w.same_file(&v.machine, &v.path, (&e.at.machine, &e.at.path)));
    let lit = lit_of(shown, hovered);
    let entry = Entry { row: r, x: entry_x(r, 0), name: e.name, folder: e.folder, mark, lit };
    let nx = entry.icons(c);
    let open_group = w.win().quick_group.as_ref().filter(|g| g.at == PressedAt::Row(action_row)).map(|g| g.id.as_str());
    let name_end = if hovered && !placed.is_empty() {
        draw_placed(c, &placed, more_open, open_group);
        placed.leftmost() - 4.0
    } else {
        r.right() - 6.0
    };
    let base = super::super::sidebar::text_size(c.look);
    entry.name(c, base, nx, name_end);
    let (name, machine) = (Theirs::name(e.name), Theirs::name(&on));
    let label = if e.folder { files::folder_on(name, machine) } else { files::file_on(name, machine) };
    c.s.hit_area(r, target, c.look.show(label));
    push_placed_hits(c.s, c.look, &placed);
}

fn folder_mark(w: &Workspace, expanded: bool) -> FolderMark {
    match w.files.folder_mode {
        FolderMode::Browse => FolderMark::Flat,
        FolderMode::Tree => FolderMark::Tree { expanded },
    }
}

fn lit_of(shown: bool, hovered: bool) -> Lit {
    match (shown, hovered) {
        (true, _) => Lit::Shown,
        (false, true) => Lit::Hovered,
        (false, false) => Lit::Plain,
    }
}
