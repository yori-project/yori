//! One row of a folder tree, as the sidebar's folders and a worktrees
//! tab's file tree both draw it: an entry lit while it is hovered or
//! shown, a folder's chevron and icon or a file's, then its name; and the
//! words a folder says in place of entries ("reading…", "N more"). What
//! each puts at the row's right (the sidebar its buttons, the tab a
//! file's mark) is its own, so an entry is drawn in two steps around it.

use super::super::canvas::{Canvas, Type};
use super::super::text::Face;
use super::{chevron, file_icon, folder_icon};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::sidebar::INDENT;

/// A chevron or an icon, and the room each takes with its gap.
const ICON: f32 = 11.0;
const CHEVRON_ROOM: f32 = 14.0;
const ICON_ROOM: f32 = 18.0;
/// From a row's left edge to its first mark.
const PAD: f32 = 6.0;

/// Why an entry's row is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Lit {
    /// It isn't.
    Plain,
    /// The pointer is over it.
    Hovered,
    /// It is what is shown beside the tree.
    Shown,
}

/// How a folder's leading indicator is drawn: an expand/collapse chevron in
/// Tree mode, or no chevron in Browse mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum FolderMark {
    /// Inline tree mode: right chevron when collapsed, down chevron when expanded.
    Tree { expanded: bool },
    /// Single-folder Browse mode: no expand chevron.
    Flat,
}

/// An entry of a tree, to draw.
pub(in crate::ui) struct Entry<'a> {
    /// What lights up.
    pub row: Rect,
    /// Where its chevron starts.
    pub x: f32,
    /// Its name.
    pub name: &'a str,
    /// It is a folder.
    pub folder: bool,
    /// How a folder's leading mark is drawn.
    pub mark: FolderMark,
    /// Whether it is lit.
    pub lit: Lit,
}

impl Entry<'_> {
    /// Its light and its icons: where its name starts.
    pub fn icons(&self, c: &mut Canvas) -> f32 {
        let ui = c.ui();
        match self.lit {
            Lit::Plain => {}
            Lit::Hovered => c.s.rect(self.row, ui.selected.with_alpha(0.6), 7.0),
            Lit::Shown => c.s.rect(self.row, ui.selected, 7.0),
        }
        let y = self.row.y + (self.row.h - ICON) / 2.0;
        let icon_x = match self.mark {
            FolderMark::Tree { .. } => self.x + CHEVRON_ROOM,
            FolderMark::Flat => self.x,
        };
        if self.folder {
            if let FolderMark::Tree { expanded } = self.mark {
                chevron(c.s, self.x, y, ICON, expanded, ui.label);
            }
            folder_icon(c.s, icon_x, y, ICON, ui.label);
        } else {
            file_icon(c.s, icon_x, y, ICON, ui.label);
        }
        icon_x + ICON_ROOM
    }

    /// Its name from `x`, cut to end by `end`.
    pub fn name(&self, c: &mut Canvas, size: f32, x: f32, end: f32) {
        let ui = c.ui();
        let colour = if self.lit == Lit::Plain { ui.secondary } else { ui.text };
        let set = Type { face: Face::Ui, size, colour };
        let shown = c.fit(set, self.name, (end - x).max(0.0));
        let name = c.look.show(Theirs::name(shown));
        c.text(Rect::new(x, self.row.y, 0.0, self.row.h), set, name);
    }
}

/// Where the first mark of a row `depth` levels deep starts, in `row`.
pub(in crate::ui) fn entry_x(row: Rect, depth: usize) -> f32 {
    row.x + INDENT * (depth as f32) + PAD
}

/// What a folder `depth` levels deep says in `row`, in place of entries
/// or after them, under where their names start.
pub(in crate::ui) fn words(c: &mut Canvas, row: Rect, depth: usize, set: Type, words: Shown) {
    let x = entry_x(row, depth) + CHEVRON_ROOM;
    let shown = c.fonts.fit_shown(set.face, set.size, words, (row.right() - PAD - x).max(0.0));
    c.text(Rect::new(x, row.y, 0.0, row.h), set, shown);
}
