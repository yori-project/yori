//! The shown worktree's files: its tree, as the sidebar's
//! folder tree draws its rows, each changed file with its mark and each
//! folder with how many it holds; and the selected file, a changed one
//! drawn by the changes view's diff, an unchanged one as the file viewer
//! draws its text. Read-only.

use super::super::canvas::Type;
use super::super::changes::sizes::Sizes;
use super::super::changes::{DiffAt, diff};
use super::super::files::tree_entry::{Entry, Lit, entry_x, words};
use super::super::machines::wrap_shown;
use super::super::scene::Item;
use super::super::scene::Target;
use super::super::text::Face;
use super::super::viewer::{TextArea, file_text};
use super::{HEAD, Tab};
use crate::language::messages::{changes, files, words as says, worktrees};
use crate::language::{Said, Theirs};
use crate::model::changes::Hit as DiffHit;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;

use crate::model::workspace::Workspace;
use crate::model::worktrees::Hit;
use crate::model::worktrees::detail::Detail;
use crate::model::worktrees::rows::folder_name;
use crate::model::worktrees::tree::{FileMark, TreeRow};

/// A line of why there is no diff.
const LINE: f32 = 20.0;
/// A row of the tree.
const ROW: f32 = 24.0;

/// The tree in `card`: the worktree's name over its rows.
pub(super) fn tree(tab: &mut Tab, detail: &Detail, card: Rect) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let target = tab.target(Hit::Tree);
    tab.c.s.unnamed_area(card, target);
    let marks = detail.marks();
    let name = tab.c.look.show(Theirs::name(folder_name(detail.path())));
    let changed = tab.c.look.show(worktrees::changed(marks.len() as u64));
    let cw = tab.c.fonts.measure(Face::Ui, z.label, changed.text());
    let head = (card.y + 1.0, HEAD);
    tab.c.fitted_shown(
        Rect::new(card.x + 12.0, head.0, card.w - 36.0 - cw, head.1),
        Type { face: Face::UiMedium, size: z.base, colour: ui.text },
        name,
    );
    tab.c.text(
        Rect::new(card.right() - 12.0 - cw, head.0, 0.0, head.1),
        Type { face: Face::Ui, size: z.label, colour: ui.label },
        changed,
    );
    let body = Rect::new(card.x + 6.0, card.y + HEAD + 6.0, card.w - 12.0, (card.h - HEAD - 10.0).max(0.0));
    if detail.gone {
        let words = tab.c.look.show(worktrees::its_folder_gone());
        tab.c.fitted_shown(
            Rect::new(body.x + 6.0, body.y, body.w - 12.0, ROW),
            Type { face: Face::Ui, size: z.small, colour: ui.label },
            words,
        );
        return;
    }
    tab.c.s.items.push(Item::Clip(Some(body)));
    let selected = detail.selected();
    for (i, row) in detail.tree_rows().iter().skip(detail.tree_scroll()).enumerate() {
        let r = Rect::new(body.x, body.y + i as f32 * ROW, body.w, ROW - 2.0);
        if r.y > body.bottom() {
            break;
        }
        tree_row(tab, row, r, selected);
    }
    tab.c.s.items.push(Item::Clip(None));
}

/// One row of the tree in `row`, drawn as the sidebar draws its own.
fn tree_row(tab: &mut Tab, entry: &TreeRow, row: Rect, selected: Option<&str>) {
    let ui = tab.c.ui();
    let small = Sizes::of(tab.c.look).small;
    let (path, name, folder, expanded, depth) = match entry {
        TreeRow::Note { text, depth } => {
            let set = Type { face: Face::Ui, size: small, colour: ui.label };
            let said = tab.c.look.show(text.clone());
            return words(&mut tab.c, row, *depth, set, said);
        }
        TreeRow::More { .. } => return more(tab, row, entry),
        TreeRow::Entry { path, name, folder, expanded, depth, .. } => (path, name, *folder, *expanded, *depth),
    };
    let hit = Hit::Entry { path: path.clone(), folder };
    let lit = match (selected == Some(path.as_str()), tab.hovered(&hit)) {
        (true, _) => Lit::Shown,
        (false, true) => Lit::Hovered,
        (false, false) => Lit::Plain,
    };
    let drawn = Entry { row, x: entry_x(row, depth), name, folder, expanded, lit };
    let x = drawn.icons(&mut tab.c);
    let right = tree_mark(tab, entry, row);
    let base = Sizes::of(tab.c.look).base;
    drawn.name(&mut tab.c, base, x, right - 6.0);
    let at = Theirs::path(path);
    let name = tab.c.look.show(if folder { worktrees::folder(at) } else { worktrees::file(at) });
    let target = tab.target(hit);
    tab.c.s.hit_area(row, target, name);
}

/// "N more" after a folder's first rows: a click shows them all.
fn more(tab: &mut Tab, row: Rect, entry: &TreeRow) {
    let TreeRow::More { folder, hidden, depth } = entry else { return };
    let ui = tab.c.ui();
    let hit = Hit::More(folder.clone());
    let colour = if tab.hovered(&hit) { ui.text } else { ui.label };
    let hidden = *hidden as u64;
    let said = tab.c.look.show(says::more(hidden));
    let set = Type { face: Face::Ui, size: Sizes::of(tab.c.look).small, colour };
    words(&mut tab.c, row, *depth, set, said);
    let shown = match folder.is_empty() {
        true => worktrees::show_more_at_top(hidden),
        false => worktrees::show_more(hidden, Theirs::path(folder)),
    };
    let shown = tab.c.look.show(shown);
    let target = tab.target(hit);
    tab.c.s.hit_area(row, target, shown);
}

/// A changed file's mark, or how many a folder holds, at the row's
/// right: where it starts.
fn tree_mark(tab: &mut Tab, entry: &TreeRow, row: Rect) -> f32 {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let (words, colour): (Said, Rgba) = match entry {
        TreeRow::Entry { mark: Some(FileMark::New), .. } => (changes::new().into(), ui.diff_new),
        TreeRow::Entry { mark: Some(mark), .. } => (Theirs::code(mark.letter()).into(), mark_colour(tab, *mark)),
        TreeRow::Entry { folder: true, changed, .. } if *changed > 0 => (Theirs::number(changed).into(), ui.label),
        _ => return row.right() - 6.0,
    };
    let words = tab.c.look.show(words);
    let x = row.right() - 8.0 - tab.c.fonts.measure(Face::Mono, z.mono_small, words.text());
    tab.c.text(Rect::new(x, row.y, 0.0, row.h), Type { face: Face::Mono, size: z.mono_small, colour }, words);
    x
}

/// A mark's colour: the diff's own for what was added, removed and new.
fn mark_colour(tab: &Tab, mark: FileMark) -> Rgba {
    let ui = tab.c.ui();
    match mark {
        FileMark::Added => ui.diff_count_added,
        FileMark::Deleted => ui.diff_count_removed,
        FileMark::New => ui.diff_new,
        FileMark::Modified | FileMark::Renamed => ui.accent,
    }
}

/// The selected file in `card`: a changed file's diff, an unchanged
/// file's text, or why there is nothing to show.
pub(super) fn file(tab: &mut Tab, w: &Workspace, detail: &Detail, card: Rect) {
    if detail.text.is_some() {
        return as_text(tab, w, detail, card);
    }
    let no_diff = match (&detail.unreadable, detail.gone) {
        (_, true) => Some(worktrees::gone_kept()),
        (Some(why), false) => Some(worktrees::no_diff(why.clone())),
        (None, false) => None,
    };
    if let Some(words) = no_diff {
        let set = Type { face: Face::Ui, size: Sizes::of(tab.c.look).small, colour: tab.c.ui().muted };
        let words = tab.c.look.show(words);
        let lines = wrap_shown(tab.c.fonts, set.face, set.size, &words, card.w - 28.0);
        for (i, line) in lines.into_iter().enumerate() {
            tab.c.text(Rect::new(card.x + 14.0, card.y + 1.0 + i as f32 * LINE, 0.0, HEAD), set, line);
        }
        return;
    }
    let pane = tab.pane;
    let target = |hit: DiffHit| Target::Worktrees(pane, Hit::Diff(hit));
    tab.c.s.unnamed_area(card, target(DiffHit::Diff));
    diff(tab.c.s, w, tab.c.look, tab.c.fonts, &DiffAt { pane, view: &detail.changes, card, target: &target });
}

/// The text `detail` shows in `card` (an unchanged file's, or a new
/// one's), as the file viewer shows it: its
/// path and what there is to say of it, then its lines.
fn as_text(tab: &mut Tab, w: &Workspace, detail: &Detail, card: Rect) {
    let Some((path, viewer)) = &detail.text else { return };
    // A new file the changes' read listed by name only is shown whole.
    let what = if detail.marks().contains_key(path) { changes::new() } else { worktrees::unchanged() };
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let target = tab.target(Hit::Text);
    tab.c.s.unnamed_area(card, target);
    let of_file = viewer.doc().map(|d| d.notes()).unwrap_or_default();
    let state: Said = says::joined(what, files::read_only()).into();
    let notes = tab.c.look.show(of_file.into_iter().rfold(state, |after, note| says::joined(note, after).into()));
    let nw = tab.c.fonts.measure(Face::Ui, z.label, notes.text());
    let head = (card.y + 1.0, HEAD);
    let named = tab.c.look.show(Theirs::path(path));
    tab.c.fitted_shown(
        Rect::new(card.x + 12.0, head.0, card.w - 36.0 - nw, head.1),
        Type { face: Face::Mono, size: z.small, colour: ui.text },
        named,
    );
    tab.c.text(
        Rect::new(card.right() - 12.0 - nw, head.0, 0.0, head.1),
        Type { face: Face::Ui, size: z.label, colour: ui.label },
        notes,
    );
    let inner = Rect::new(card.x + 8.0, card.y + HEAD + 8.0, card.w - 16.0, (card.h - HEAD - 14.0).max(0.0));
    let machine = w.machines.get(&viewer.machine).map(|m| m.name.as_str()).unwrap_or_default();
    let rows = ((inner.h / tab.c.look.cell.1.max(1.0)).floor() as usize).max(1);
    file_text(tab.c.s, tab.c.look, tab.c.fonts, viewer, &TextArea { inner, machine, rows, focused: false });
}
