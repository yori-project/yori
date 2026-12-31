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
use icons::group_icon;
pub(super) use icons::{STROKE, chevron, code_icon, copy_icon, file_icon, folder_icon, pin_icon};
pub(crate) use icons::{prompt_icon, terminal_icon};
pub use pin_drop::{PinDrop, drop_target, in_group, joins, pin_drop};
pub(super) use pin_row::{ButtonsRow, PlacedRow, draw_placed, place_buttons, push_placed_hits};
use pin_row::{PinRow, pin_row};
use tree_entry::words;
use yori_client::{GroupId, PinId, PinItem};

mod entry_row;
mod group_row;
mod icons;
pub(super) mod inline_field;
mod nav_row;
mod pin_drop;
mod pin_row;
pub(super) mod tree_entry;

/// Inline rename or creation text field state for a sidebar entry.
#[derive(Debug, Clone)]
pub(crate) struct InlineEntryField<'a> {
    pub text: &'a str,
    /// Its caret, in bytes from the start of `text`.
    pub caret: usize,
    /// What is before the caret is selected.
    pub selected: bool,
    pub error: Option<&'a crate::language::Said>,
}

/// Inline new-file or new-folder creation row in the sidebar.
#[derive(Debug, Clone)]
pub(crate) struct NewEntryField<'a> {
    pub machine: &'a crate::model::machines::MachineId,
    pub pin: Option<PinId>,
    pub parent: &'a str,
    pub folder: bool,
    pub field: InlineEntryField<'a>,
}

/// What the sidebar draws besides the model: the field a group or entry is
/// being renamed/created in, and any dragged pin or drop highlight.
#[derive(Debug, Clone, Default)]
pub struct Editing<'a> {
    /// A group being renamed, and the text so far.
    pub renaming: Option<(GroupId, &'a str)>,
    /// A file or folder entry being renamed inline.
    pub(crate) renaming_entry: Option<(&'a InTree, InlineEntryField<'a>)>,
    /// A new file or folder being created inline under a parent row.
    pub(crate) new_entry: Option<NewEntryField<'a>>,
    /// A pin being dragged, and the pin or group it would join.
    pub dragging: Option<(PinId, Option<PinItem>)>,
    /// A machine, pin, or entry highlighted as the active drag-drop target.
    pub(in crate::ui) drop_highlight: Option<&'a super::sidebar_drop::DropHighlight>,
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
            entry_row(&mut Canvas { s, look, fonts }, w, row, &entry, e);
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
        Row::FolderNav { machine, pin, current } => {
            let nav = nav_row::NavRow { machine, pin: *pin, current };
            nav_row::nav_row(&mut Canvas { s, look, fonts }, w, row, &nav, e);
        }
        Row::EntryGoHome { machine, pin, depth } => {
            nav_row::go_home_row(&mut Canvas { s, look, fonts }, row, machine, *pin, *depth);
        }
        _ => {}
    }
}
