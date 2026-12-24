//! The sidebar's files under each machine: its pins and groups (a hovered
//! pin's quick actions), and the expanded folder tree, which has no board:
//! 26 px rows indented 12 px a level, a chevron and folder mark for
//! folders, a page mark for files, and on hover a folder's Pin, New
//! terminal tab here and Copy path. Renaming a group is a field in its
//! row; dragging a pin onto another outlines the row it would join.

use super::canvas::{Canvas, Type};
use super::scene::{Item, Look, Scene, Target};
use super::text::{Face, Fonts};
use crate::language::messages::{files, words as says};
use crate::language::{Shown, Theirs};
use crate::model::files::InTree;
use crate::model::layout::Rect;
use crate::model::sidebar::Row;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use entry_row::{EntryRow, entry_row};
use group_row::{GroupRow, group_row};
pub(super) use icons::{STROKE, chevron, code_icon, eye_icon, file_icon, folder_icon, pin_icon};
use icons::{copy_icon, group_icon};
pub(crate) use icons::{prompt_icon, terminal_icon};
pub use pin_drop::{PinDrop, drop_target, in_group, joins, pin_drop};
use pin_row::{PinRow, pin_row};
use tree_entry::words;
use yori_client::{GroupId, PinId, PinItem};

mod entry_row;
mod group_row;
mod icons;
mod pin_drop;
mod pin_row;
pub(super) mod tree_entry;

/// What the sidebar draws besides the model: the field a group is being
/// renamed in, and the pin being dragged and what it's over.
#[derive(Debug, Clone, Default)]
pub struct Editing<'a> {
    /// A group being renamed, and the text so far.
    pub renaming: Option<(GroupId, &'a str)>,
    /// A pin being dragged, and the pin or group it would join.
    pub dragging: Option<(PinId, Option<PinItem>)>,
    /// Where a pin or group being dragged would go between rows: the
    /// accent's line drawn there.
    pub line: Option<Rect>,
}

fn text(s: &mut Scene, x: f32, baseline: f32, face: Face, size: f32, colour: Rgba, text: Shown) {
    s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text });
}

/// One files row of the sidebar, in `row`.
pub(super) fn row(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, r: &Row, row: Rect, e: &Editing) {
    let ui = &look.theme.ui;
    let base = super::sidebar::text_size(look);
    let small = base * 11.0 / 13.0;
    let name_of = |m: &crate::model::machines::MachineId| w.machines.get(m).map(|m| m.name.clone()).unwrap_or_default();
    match r {
        Row::Pin { machine, pin, folder, group, open } => {
            let p = PinRow { machine, pin: *pin, folder, group: *group, open: *open };
            pin_row(&mut Canvas { s, look, fonts }, w, row, &p, e);
        }
        Row::Group { machine, group, name, .. } => {
            let g = GroupRow { machine, group: *group, name };
            group_row(&mut Canvas { s, look, fonts }, row, &g, e, &name_of(machine));
        }
        Row::Entry { machine, pin, path, name, folder, expanded, depth } => {
            let at = InTree { machine: machine.clone(), pin: *pin, path: path.clone() };
            let entry = EntryRow { at, name, folder: *folder, expanded: *expanded, depth: *depth };
            entry_row(&mut Canvas { s, look, fonts }, w, row, &entry);
        }
        Row::EntryMore { machine, pin, folder, hidden, depth } => {
            let target = Target::EntryMore(InTree { machine: machine.clone(), pin: *pin, path: folder.clone() });
            let more = look.show(says::more(*hidden as u64));
            let colour = if look.hover.as_ref() == Some(&target) { ui.text } else { ui.label };
            words(&mut Canvas { s, look, fonts }, row, *depth, Type { face: Face::Ui, size: small, colour }, more);
            let shown = if folder.is_empty() { "~".to_string() } else { folder.clone() };
            s.hit_area(
                row,
                target,
                look.show(files::show_more(*hidden as u64, Theirs::path(shown), Theirs::name(name_of(machine)))),
            );
        }
        Row::EntryNote { text, depth, .. } => {
            let set = Type { face: Face::Ui, size: small, colour: ui.label };
            words(&mut Canvas { s, look, fonts }, row, *depth, set, look.show(text.clone()));
        }
        _ => {}
    }
}

/// A folder button on a machine's row (the board's): filled while its
/// folders are shown.
pub(super) fn folders_button(s: &mut Scene, look: &Look, b: Rect, shown: bool, hovered: bool) {
    let ui = &look.theme.ui;
    if shown || hovered {
        s.rect(b, ui.selected, 5.0);
    }
    folder_icon(s, b.x + 5.0, b.y + 5.0, 12.0, if shown || hovered { ui.text } else { ui.label });
}
