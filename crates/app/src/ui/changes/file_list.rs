//! A changes view's left card: its head, the Compare buttons, each list
//! under its heading with a row for each file (its checkbox, its path and
//! counts), and the foot with the commit message, the commit button and
//! what the last change said.

use super::icons::{BUTTON, Icon, IconButton, icon_button};
use super::sizes::Sizes;
use super::{Clipped, blocks, checkbox, head, segments, text};
use crate::language::Theirs;
use crate::language::messages::{changes, commands};
use crate::model::changes::{Hit, List, View, discard_label};
use crate::model::layout::{PaneId, Rect};
use crate::ui::canvas::Canvas;
use crate::ui::scene::{Item, Target, baseline};
use crate::ui::text::Face;
use yori_client::git::Compare;
use yori_client::git::diff::{Change, FileDiff};

/// A file's row's height, and the step from one row to the next.
const ROW: f32 = 30.0;
const ROW_STEP: f32 = 32.0;
/// The Compare buttons' height.
const COMPARE: f32 = 34.0;

/// The changes view in pane `pane`, as the left card draws it.
#[derive(Clone, Copy)]
pub(super) struct Card<'a> {
    /// Its pane.
    pub pane: PaneId,
    /// Its view.
    pub view: &'a View,
    /// The window is asking a question: no row shows its Discard.
    pub asking: bool,
}

/// Draw `card`'s view in `rect`: head, Compare, the lists, the foot.
pub(super) fn draw(c: &mut Canvas, card: Card, rect: Rect) {
    let Card { pane: id, view, .. } = card;
    let ui = c.ui();
    let mut y = head::draw(c, id, view, rect) + 10.0;
    y = compare(c, card, rect, y);

    let foot_h = 12.0 + 18.0 + 8.0 + 34.0 + 8.0 + 34.0 + 12.0 + if view.said.is_some() { 22.0 } else { 0.0 };
    let foot_rect = Rect::new(rect.x, rect.bottom() - foot_h, rect.w, foot_h);
    let list = Rect::new(rect.x + 8.0, y + 8.0, rect.w - 16.0, (foot_rect.y - y - 8.0 - blocks::PAD).max(0.0));
    c.s.rect(Rect::new(rect.x, y, rect.w, foot_rect.y - blocks::PAD - y), blocks::card_fill(ui), blocks::CARD_RADIUS);
    lists(c, card, list);
    super::foot::draw(c, card, foot_rect);
}

/// Uncommitted or Branch vs main, from `y`: where the lists start.
fn compare(c: &mut Canvas, card: Card, rect: Rect, y: f32) -> f32 {
    let Card { pane: id, view, .. } = card;
    let z = Sizes::of(c.look);
    let base = view.read.as_ref().and_then(|r| r.base()).unwrap_or("main");
    let options = [
        (
            c.look.show(changes::uncommitted()),
            view.compare == Compare::Uncommitted,
            Target::Changes(id, Hit::Compare(Compare::Uncommitted)),
        ),
        (
            c.look.show(changes::branch_vs(Theirs::name(base))),
            view.compare == Compare::Branch,
            Target::Changes(id, Hit::Compare(Compare::Branch)),
        ),
    ];
    segments(c.s, c.look, c.fonts, Rect::new(rect.x, y, rect.w, COMPARE), 28.0, z.small, &options, true);
    y + COMPARE + 12.0
}

/// The lists, each under its heading, the rows scrolled, clipped to `list`.
fn lists(c: &mut Canvas, card: Card, list: Rect) {
    let view = card.view;
    let clipped = Clipped::start(c.s, list);
    let mut y = list.y - view.list_scroll as f32 * ROW_STEP;
    for (i, l) in view.lists().iter().enumerate() {
        let icon;
        (y, icon) = heading(c, card, *l, Rect::new(list.x, y, list.w, 0.0), i == 0);
        all_icon(c, card, *l, icon);
        for f in view.files(*l) {
            let row = Rect::new(list.x, y, list.w, ROW);
            y += ROW_STEP;
            if row.bottom() < list.y || row.y > list.bottom() {
                continue;
            }
            file_row(c, card, *l, f, row);
        }
    }
    clipped.end(c.s);
}

/// The heading of list `l` ("NOT STAGED · 5") from the top of `at`: where
/// its rows start, and where its Stage all or Unstage all goes.
fn heading(c: &mut Canvas, card: Card, l: List, at: Rect, first: bool) -> (f32, Rect) {
    let z = Sizes::of(c.look);
    let count = card.view.files(l).len() as u64;
    let title = match l {
        List::Staged => changes::staged(count),
        List::Unstaged => changes::unstaged(count),
        List::Branch | List::WorkingTree => changes::on_branch(count),
        List::Conflicts => changes::conflicts(count),
    };
    let pad = if first { 6.0 } else { 10.0 };
    c.s.items.push(Item::Text {
        x: at.x + 6.0,
        baseline: baseline(c.fonts, Face::Ui, z.label, at.y + pad, 14.0),
        face: Face::Ui,
        size: z.label,
        spacing: 0.8,
        colour: c.ui().label,
        text: c.look.show(title),
    });
    let icon = Rect::new(at.right() - BUTTON, at.y + pad + 7.0 - BUTTON / 2.0, BUTTON, BUTTON);
    (at.y + pad + 14.0 + 4.0, icon)
}

/// Stage all (Not staged) or Unstage all (Staged) in `at`, where `l`'s
/// heading draws one.
fn all_icon(c: &mut Canvas, card: Card, l: List, at: Rect) {
    let Some(button) = card.view.all_button(l) else { return };
    let (hit, icon, label) = match l {
        List::Unstaged => (Hit::StageAll, Icon::StageAll, commands::stage_all()),
        _ => (Hit::UnstageAll, Icon::UnstageAll, commands::unstage_all()),
    };
    let target = Target::Changes(card.pane, hit);
    let dimmed = button.dimmed.is_some();
    icon_button(c, at, IconButton { icon, target, label: button.dimmed.unwrap_or_else(|| label.into()), dimmed });
}

/// One file's row of list `l`: lit, its checkbox, its counts, its path and tag.
fn file_row(c: &mut Canvas, card: Card, l: List, f: &FileDiff, row: Rect) {
    let Card { pane: id, view, .. } = card;
    let ui = c.ui();
    let selected = view.selected.as_ref() == Some(&(l, f.path.clone()));
    let file_target = Target::Changes(id, Hit::File(l, f.path.clone()));
    if selected {
        c.s.rect(row, ui.selected, crate::ui::row_look::RADIUS);
    } else if c.look.hover.as_ref() == Some(&file_target) {
        c.s.rect(row, ui.selected.with_alpha(0.5), crate::ui::row_look::RADIUS);
    }
    c.s.hit_area(row, file_target, c.look.show(Theirs::path(&f.path)));
    if !l.read_only() {
        row_checkbox(c, id, l, f, row);
    }
    let tx = row.x + 6.0 + if !l.read_only() { 13.0 + 8.0 } else { 0.0 };
    let right = row_discard(c, card, (l, f), row);
    let right = counts(c, f, row, right);
    path_and_tag(c, l, f, Rect::new(tx, row.y, right - tx, row.h));
}

/// A hovered Not staged row's Discard changes, Delete file or Restore
/// file at its end, as the read offers; none while the window asks a
/// question. Where what is left of the row ends.
fn row_discard(c: &mut Canvas, card: Card, file: (List, &FileDiff), row: Rect) -> f32 {
    let (l, f) = file;
    let end = row.right() - 6.0;
    let target = Target::Changes(card.pane, Hit::Discard(f.path.clone()));
    // By the pointer too: a type change's two rows share their targets.
    let (x, y) = c.look.pointer;
    let hovered = row.contains(x, y)
        && [Hit::File(l, f.path.clone()), Hit::Check(l, f.path.clone()), Hit::Discard(f.path.clone())]
            .into_iter()
            .any(|h| c.look.hover.as_ref() == Some(&Target::Changes(card.pane, h)));
    let offer = (l == List::Unstaged && hovered && !card.asking).then(|| card.view.offer(&f.path)).flatten();
    let Some(offer) = offer else { return end };
    let at = Rect::new(end - BUTTON, row.y + (row.h - BUTTON) / 2.0, BUTTON, BUTTON);
    let dimmed = offer.dimmed.is_some();
    let label = offer.dimmed.unwrap_or_else(|| discard_label(offer.kind).into());
    icon_button(c, at, IconButton { icon: Icon::of(offer.kind), target, label, dimmed });
    at.x - 6.0
}

/// A row's checkbox: stages or unstages its file (marks a conflict resolved).
fn row_checkbox(c: &mut Canvas, id: PaneId, l: List, f: &FileDiff, row: Rect) {
    let check = Target::Changes(id, Hit::Check(l, f.path.clone()));
    let hovered = c.look.hover.as_ref() == Some(&check);
    checkbox(c.s, c.look, row.x + 6.0, row.y + row.h / 2.0, l == List::Staged, hovered);
    let path = Theirs::path(&f.path);
    let label = match l {
        List::Staged => changes::unstage_path(path),
        List::Conflicts => changes::mark_resolved(path),
        _ => changes::stage_path(path),
    };
    c.s.hit_area(Rect::new(row.x, row.y, 6.0 + 13.0 + 4.0, row.h), check, c.look.show(label));
}

/// A row's counts ("+9 −4"), "binary" or "renamed", ending at `right`: where they start.
fn counts(c: &mut Canvas, f: &FileDiff, row: Rect, mut right: f32) -> f32 {
    let ui = c.ui();
    let z = Sizes::of(c.look);
    let (added, removed) = f.counts();
    let word = if f.binary {
        Some(changes::binary())
    } else if f.change == Change::Renamed && f.hunks.is_empty() {
        Some(changes::renamed())
    } else {
        None
    };
    if let Some(word) = word {
        let word = c.look.show(word);
        let tw = c.fonts.measure(Face::Ui, z.label, word.text());
        text(c.s, c.fonts, Face::Ui, z.label, right - tw, row.y, row.h, ui.muted, word);
        return right - tw - 8.0;
    }
    let space = c.fonts.measure(Face::Mono, z.mono_small, " ");
    if removed > 0 || f.change != Change::New {
        let t = format!("−{removed}");
        let tw = c.fonts.measure(Face::Mono, z.mono_small, &t);
        text(
            c.s,
            c.fonts,
            Face::Mono,
            z.mono_small,
            right - tw,
            row.y,
            row.h,
            ui.diff_count_removed,
            c.look.show(Theirs::code(t)),
        );
        right -= tw + space;
    }
    let t = format!("+{added}");
    let tw = c.fonts.measure(Face::Mono, z.mono_small, &t);
    text(
        c.s,
        c.fonts,
        Face::Mono,
        z.mono_small,
        right - tw,
        row.y,
        row.h,
        ui.diff_count_added,
        c.look.show(Theirs::code(t)),
    );
    right - tw - 8.0
}

/// A row's path (`old → new` for a rename) and its tag ("new", "deleted",
/// "conflict"), cut to fit `room`.
fn path_and_tag(c: &mut Canvas, l: List, f: &FileDiff, room: Rect) {
    let ui = c.ui();
    let z = Sizes::of(c.look);
    let shown = match (&f.from, f.change) {
        (Some(from), Change::Renamed | Change::Copied) => format!("{from} → {}", f.path),
        _ => f.path.clone(),
    };
    let tag = match f.change {
        _ if l == List::Conflicts => Some(changes::conflict()),
        Change::New => Some(changes::new()),
        Change::Deleted => Some(changes::deleted()),
        _ => None,
    };
    let tag = tag.map(|tag| c.look.show(tag));
    let tag_w = tag.as_ref().map(|t| c.fonts.measure(Face::Ui, z.label, t.text()) + 6.0).unwrap_or(0.0);
    let shown = c.fonts.fit(Face::Mono, z.small, &shown, (room.w - tag_w).max(0.0));
    let pw = c.fonts.measure(Face::Mono, z.small, &shown);
    text(c.s, c.fonts, Face::Mono, z.small, room.x, room.y, room.h, ui.text, c.look.show(Theirs::path(shown)));
    if let Some(tag) = tag {
        let colour = if f.change == Change::New { ui.diff_new } else { ui.diff_count_removed };
        text(c.s, c.fonts, Face::Ui, z.label, room.x + pw + 6.0, room.y, room.h, colour, tag);
    }
}
