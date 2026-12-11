//! An entry of a machine's folder tree in the sidebar: lit while hovered
//! or shown in the viewer, its chevron and mark, its name, and, hovered,
//! Copy path, and for a folder New terminal tab here and Pin (Unpin, once
//! pinned), right to left.

use super::super::canvas::Canvas;
use super::super::scene::{Hit, Target};
use super::tree_entry::{Entry, Lit, entry_x};
use super::{copy_icon, pin_icon, terminal_icon};
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::sidebar::INDENT;
use crate::model::workspace::Workspace;

/// The entry a row draws.
pub(in crate::ui) struct EntryRow<'a> {
    /// Its machine.
    pub machine: &'a MachineId,
    /// Its path, as the tree has it.
    pub path: &'a str,
    /// Its name.
    pub name: &'a str,
    /// It is a folder.
    pub folder: bool,
    /// A folder drawn open.
    pub expanded: bool,
    /// How deep it is.
    pub depth: usize,
}

/// A hover button's mark.
enum Glyph {
    Copy,
    Terminal,
    Pin(bool),
}

/// One entry's row in `row`.
pub(super) fn entry_row(c: &mut Canvas, w: &Workspace, row: Rect, e: &EntryRow) {
    let on = w.machines.get(e.machine).map(|m| m.name.clone()).unwrap_or_default();
    // Home's entries under the machine's name, each level's chevron under
    // its folder's icon.
    let x = row.x + INDENT * (e.depth as f32);
    let r = Rect::new(x, row.y, (row.right() - x).max(0.0), row.h);
    let target = Target::Entry { machine: e.machine.clone(), path: e.path.to_string(), folder: e.folder };
    let buttons = buttons(w, e, &on);
    let hovered =
        std::iter::once(&target).chain(buttons.iter().map(|(t, ..)| t)).any(|t| c.look.hover.as_ref() == Some(t));
    let open = w.shown_viewer().is_some_and(|(_, v)| &v.machine == e.machine && v.path == e.path);
    let lit = match (open, hovered) {
        (true, _) => Lit::Shown,
        (false, true) => Lit::Hovered,
        (false, false) => Lit::Plain,
    };
    let entry = Entry { row: r, x: entry_x(r, 0), name: e.name, folder: e.folder, expanded: e.expanded, lit };
    let nx = entry.icons(c);
    let count = buttons.len();
    let end = draw_buttons(c, r, buttons, hovered);
    let name_end = if hovered { end } else { r.right() - 6.0 };
    let base = super::super::sidebar::text_size(c.look);
    entry.name(c, base, nx, name_end);
    let kind = if e.folder { "Folder" } else { "File" };
    // The row under its buttons, so they're on top.
    let at = c.s.hits.len() - count;
    c.s.hits.insert(at, Hit { rect: r, target, label: format!("{kind} {} on {on}", e.name) });
}

/// Its hover buttons, right to left: Copy path, and for a folder New
/// terminal tab here and Pin (Unpin, once pinned).
fn buttons(w: &Workspace, e: &EntryRow, on: &str) -> Vec<(Target, String, Glyph)> {
    let (machine, path, name) = (e.machine.clone(), e.path.to_string(), e.name);
    let copy = Target::EntryCopy { machine: machine.clone(), path: path.clone() };
    let mut buttons = vec![(copy, format!("Copy path of {name} on {on}"), Glyph::Copy)];
    if e.folder {
        let full = w.full_path(e.machine, e.path);
        let pinned = w.pin_of_folder(e.machine, &full).is_some();
        let terminal = Target::EntryTerminal { machine: machine.clone(), path: path.clone() };
        buttons.push((terminal, format!("New terminal tab here: {name} on {on}"), Glyph::Terminal));
        let label = if pinned { format!("Unpin {name} on {on}") } else { format!("Pin {name} on {on}") };
        buttons.push((Target::EntryPin { machine, path }, label, Glyph::Pin(pinned)));
    }
    buttons
}

/// The buttons, drawn while the row is hovered, their click areas always:
/// where the name must end.
fn draw_buttons(c: &mut Canvas, r: Rect, buttons: Vec<(Target, String, Glyph)>, hovered: bool) -> f32 {
    let ui = c.ui();
    let mut end = r.right() - 4.0;
    for (t, label, glyph) in buttons {
        let b = Rect::new(end - 22.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0);
        if hovered {
            if c.look.hover.as_ref() == Some(&t) {
                c.s.rect(b, ui.selected, 5.0);
            }
            match glyph {
                Glyph::Copy => copy_icon(c.s, b.x + 5.5, b.y + 5.5, 11.0, ui.muted),
                Glyph::Terminal => terminal_icon(c.s, b.x + 5.0, b.y + 5.0, 12.0, ui.muted),
                Glyph::Pin(on) => pin_icon(c.s, b.x + 5.0, b.y + 5.0, 12.0, on, ui.muted),
            }
        }
        c.s.hit_area(b, t, label);
        end = b.x - 2.0;
    }
    end
}
