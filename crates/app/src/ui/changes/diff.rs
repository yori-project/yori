//! The selected file's diff card: its header with the layout's buttons,
//! then its hunks, each line with its numbers, its words marked and its
//! syntax colours. Its own module as the card the worktrees tab draws too.

use super::icons::{BUTTON, Icon, IconButton, icon_button};
use super::sizes::Sizes;
use super::{Clipped, blocks, button, file_title, segments, segments_width, syntax, text};
use crate::language::messages::{changes, commands, files};
use crate::language::{Said, Theirs};
use crate::model::changes::syntax::Column;
use crate::model::changes::{Cell, DiffLayout, Hit, List, Row, View, discard_label};
use crate::model::highlight::Span;
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;
use crate::ui::canvas::Canvas;
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};
use yori_client::git::DiscardKind;
use yori_client::git::diff::LineKind;

/// One side of a line to draw: its gutter's numbers, the line, and its
/// syntax spans when it is highlighted.
struct Side<'a> {
    gutter: String,
    cell: &'a Cell,
    syntax: Option<&'a [Span]>,
}

/// One side of a line: its number, then its text with its words marked,
/// in its syntax colours when it is highlighted.
#[allow(clippy::too_many_arguments)] // a line: where, how wide, and what
fn cell(s: &mut Scene, look: &Look, fonts: &mut Fonts, z: &Sizes, x: f32, y: f32, width: f32, side: Side) {
    let ui = &look.theme.ui;
    let (c, gutter) = (side.cell, side.gutter.as_str());
    let (bg, number, colour, word) = match c.kind {
        LineKind::Context => (None, ui.diff_number, ui.secondary, None),
        LineKind::Removed => {
            (Some(ui.diff_removed), ui.diff_removed_number, ui.diff_removed_text, Some(ui.diff_removed_word))
        }
        LineKind::Added => (Some(ui.diff_added), ui.diff_added_number, ui.diff_added_text, Some(ui.diff_added_word)),
    };
    if let Some(bg) = bg {
        s.rect(Rect::new(x, y, width, z.line), bg, 0.0);
    }
    let gw = fonts.measure(Face::Mono, z.mono, gutter);
    text(s, fonts, Face::Mono, z.mono, x, y, z.line, number, look.show(Theirs::code(gutter)));
    let mark = match c.kind {
        LineKind::Context => " ",
        LineKind::Removed => "-",
        LineKind::Added => "+",
    };
    let shown = syntax::Shown::of(&c.text);
    let line = &shown.line;
    let tx = x + gw;
    let mw = fonts.measure(Face::Mono, z.mono, mark);
    if let Some(word) = word {
        for r in c.words.iter().filter_map(|(a, b)| shown.range(*a, *b)) {
            let x0 = tx + mw + fonts.measure(Face::Mono, z.mono, &line[..r.start]);
            let x1 = tx + mw + fonts.measure(Face::Mono, z.mono, &line[..r.end]);
            s.rect(Rect::new(x0, y + 1.0, x1 - x0, z.line - 2.0), word, 2.0);
        }
    }
    let Some(spans) = side.syntax else {
        return text(
            s,
            fonts,
            Face::Mono,
            z.mono,
            tx,
            y,
            z.line,
            colour,
            look.show(Theirs::code(format!("{mark}{line}"))),
        );
    };
    text(s, fonts, Face::Mono, z.mono, tx, y, z.line, ui.text, look.show(Theirs::code(mark)));
    for (run, colour) in shown.runs(spans, look.theme, ui.text) {
        let rx = tx + mw + fonts.measure(Face::Mono, z.mono, &line[..run.start]);
        text(s, fonts, Face::Mono, z.mono, rx, y, z.line, colour, look.show(Theirs::code(&line[run])));
    }
}

fn number(n: Option<u32>) -> String {
    n.map(|n| format!("{n:>4}")).unwrap_or_else(|| "    ".into())
}

/// Where a diff is drawn, and whose it is.
#[derive(Clone, Copy)]
pub(crate) struct DiffAt<'a> {
    /// The pane showing it: its key hunk is marked while that has the focus.
    pub pane: PaneId,
    /// The view whose shown file's diff it is.
    pub view: &'a View,
    /// Its card.
    pub card: Rect,
    /// What a click on something of it is: the changes view's own
    /// target, or a worktrees tab's.
    pub target: &'a dyn Fn(Hit) -> Target,
}

/// The selected file's diff in `card`: its header with the layout's
/// buttons, then its hunks. The worktrees tab draws its own with it.
pub(crate) fn diff(s: &mut Scene, w: &crate::model::workspace::Workspace, look: &Look, fonts: &mut Fonts, at: &DiffAt) {
    let DiffAt { pane: id, view, card, target } = *at;

    let ui = &look.theme.ui;
    let z = Sizes::of(look);
    let layout = w.diff_layout;
    // The header: the file and its counts, Layout, Stage file.
    let head = Rect::new(card.x + 6.0, card.y + 4.0, card.w - 12.0, 40.0);
    s.rect(Rect::new(card.x, head.bottom(), card.w, 1.0), ui.divider, 0.0);
    let file = view.file();
    let mut right = head.right() - 10.0;
    if let Some((list, f)) = file
        && !list.read_only()
    {
        let label = if list == List::Staged { commands::unstage_file() } else { commands::stage_file() };
        right = button(s, look, fonts, right, head.y + 4.0, 32.0, z.small, label, target(Hit::StageFile)) - 10.0;
        let _ = f;
    }
    let options = [
        (look.show(changes::unified()), layout == DiffLayout::Unified, target(Hit::Layout(DiffLayout::Unified))),
        (
            look.show(changes::side_by_side()),
            layout == DiffLayout::SideBySide,
            target(Hit::Layout(DiffLayout::SideBySide)),
        ),
    ];
    let lw = segments_width(fonts, z.small, &options);
    segments(s, look, fonts, Rect::new(right - lw, head.y + 4.0, lw, 32.0), 26.0, z.small, &options, false);
    right -= lw + 10.0;
    file_title::draw(s, look, fonts, view, Rect::new(head.x, head.y, right - head.x, head.h));

    // The body: only the rows in view.
    let body =
        Rect::new(card.x + 12.0, head.bottom() + 1.0, card.w - 24.0, (card.bottom() - head.bottom() - 2.0).max(0.0));
    let clipped = Clipped::start(s, body);
    let mut y = body.y + 10.0;
    // Why there's nothing, or a part missing (no git, not a repository, cut).
    let mut notes: Vec<(Said, Rgba)> = Vec::new();
    if let Some(p) = &view.problem {
        notes.push((p.clone(), if view.read.is_some() { ui.needs_you_text } else { ui.muted }));
    }
    if view.read.as_ref().is_some_and(|r| r.cut()) {
        notes.push((changes::cut().into(), ui.label));
    }
    if view.read.is_none() && view.problem.is_none() {
        notes.push((files::reading().into(), ui.label));
    }
    for (note, colour) in notes {
        let t = fonts.fit_shown(Face::Ui, z.small, look.show(note), body.w - 20.0);
        text(s, fonts, Face::Ui, z.small, body.x + 10.0, y + 6.0, 24.0, colour, t);
        y += 36.0;
    }
    let rows = view.rows(layout);
    let asking = w.win().prompt.is_some();
    let colours = view.file_syntax();
    let sided =
        |gutter: String, cell, column| Side { gutter, cell, syntax: colours.and_then(|f| f.line(cell, column)) };
    let start = view.scroll.min(rows.len().saturating_sub(1));
    let half = (body.w / 2.0).floor();
    for (i, row) in rows.iter().enumerate().skip(start) {
        if y > body.bottom() {
            break;
        }
        match row {
            Row::Hunk { index, header } => {
                // Each hunk a block of its own, the one before ended.
                y += if i > start { blocks::BLOCK_FOOT + blocks::BLOCK_GAP } else { 0.0 };
                let keyed = view.hunk == *index && w.layout.focused() == Some(id);
                let block = Rect::new(body.x, y, body.w, blocks::hunk_height(&rows, i, &z));
                let mut c = Canvas { s: &mut *s, look, fonts: &mut *fonts };
                y = hunk_header(&mut c, at, Hunk { index: *index, header, keyed, block, asking });
            }
            Row::Line(c) => {
                let gutter = format!("{} {} ", number(c.old), number(c.new));
                cell(s, look, fonts, &z, body.x, y, body.w, sided(gutter, c, Column::Old));
                y += z.line;
            }
            Row::Pair(l, r) => {
                for (side, x, width) in [(l, body.x, half), (r, body.x + half, body.w - half)] {
                    if let Some(c) = side {
                        let (n, column) = if x == body.x { (c.old, Column::Old) } else { (c.new, Column::New) };
                        cell(s, look, fonts, &z, x, y, width, sided(format!("{} ", number(n)), c, column));
                    } else {
                        s.rect(Rect::new(x, y, width, z.line), ui.window.with_alpha(0.35), 0.0);
                    }
                }
                s.rect(Rect::new(body.x + half, y, 1.0, z.line), ui.selected, 0.0);
                y += z.line;
            }
            Row::Fold { before, lines } => {
                let r = Rect::new(body.x, y, body.w, z.line);
                let target = target(Hit::Fold(*before));
                if look.hover.as_ref() == Some(&target) {
                    s.rect(r, ui.selected.with_alpha(0.5), 0.0);
                }
                let gutter = look.show(Theirs::code("     ⋯    "));
                let gw = fonts.measure(Face::Mono, z.mono, gutter.text());
                text(s, fonts, Face::Mono, z.mono, r.x, r.y, r.h, ui.diff_number, gutter);
                let what = changes::unchanged_lines(u64::from(*lines));
                text(s, fonts, Face::Mono, z.mono, r.x + gw, r.y, r.h, ui.label, look.show(what));
                s.hit_area(r, target, look.show(changes::show_lines(u64::from(*lines))));
                y += z.line;
            }
            Row::Note(note) => {
                let t = fonts.fit_shown(Face::Ui, z.small, look.show(note.clone()), body.w - 20.0);
                text(s, fonts, Face::Ui, z.small, body.x + 10.0, y + 8.0, 24.0, ui.muted, t);
                y += 40.0;
            }
            Row::Big(n) => {
                let t = look.show(changes::big(*n));
                text(s, fonts, Face::Ui, z.small, body.x + 10.0, y + 8.0, 24.0, ui.muted, t.clone());
                let tw = fonts.measure(Face::Ui, z.small, t.text());
                let bw = fonts.measure(Face::Ui, z.label, look.show(changes::show_them()).text()) + 16.0;
                let right = body.x + 10.0 + tw + 12.0 + bw;
                button(s, look, fonts, right, y + 9.0, 22.0, z.label, changes::show_them(), target(Hit::Open));
                y += 40.0;
            }
        }
    }
    clipped.end(s);
}

/// One hunk as its header draws it: its place, its header, whether the
/// keys are on it, its block (header and lines), and whether the window
/// is asking a question (no hunk shows its Discard hunk then).
struct Hunk<'a> {
    index: usize,
    header: &'a str,
    keyed: bool,
    block: Rect,
    asking: bool,
}

/// A hunk's block and header, with Stage hunk (Unstage hunk) on a staged
/// or not-staged file's: where its lines start.
fn hunk_header(c: &mut Canvas, at: &DiffAt, hunk: Hunk) -> f32 {
    let (ui, z) = (c.ui(), Sizes::of(c.look));
    let h = blocks::header_height(&z);
    let r = Rect::new(hunk.block.x, hunk.block.y, hunk.block.w, h);
    blocks::block(c.s, ui, hunk.block, h);
    let not_staged = at.view.file().filter(|(l, _)| *l == List::Unstaged).map(|(_, f)| f.path.as_str());
    if not_staged.is_some() {
        // Hovered anywhere, the hunk shows its Discard hunk.
        c.s.hit_area(hunk.block, (at.target)(Hit::Hunk(hunk.index)), "");
    }
    let mut hx = r.right() - 10.0;
    if let Some((list, _)) = at.view.file()
        && matches!(list, List::Staged | List::Unstaged)
    {
        let label = if list == List::Staged { commands::unstage_hunk() } else { commands::stage_hunk() };
        let target = (at.target)(Hit::StageHunk(hunk.index));
        hx = button(c.s, c.look, c.fonts, hx, r.y + (h - 22.0) / 2.0, 22.0, z.label, label, target) - 10.0;
    }
    if let Some(path) = not_staged {
        hx = discard_hunk(c, at, (path, &hunk), Rect::new(hx - BUTTON, r.y + (h - BUTTON) / 2.0, BUTTON, BUTTON));
    }
    let header = c.fonts.fit(Face::Mono, z.mono, hunk.header, (hx - r.x - 20.0).max(0.0));
    let colour = if hunk.keyed { ui.secondary } else { ui.label };
    text(c.s, c.fonts, Face::Mono, z.mono, r.x + 10.0, r.y, h, colour, c.look.show(Theirs::typed(header)));
    if hunk.keyed {
        c.s.rect(Rect::new(r.x, r.y, 2.0, h), ui.accent, 0.0);
    }
    r.y + h + blocks::UNDER_HEADER
}

/// Discard hunk in `at`, left of Stage hunk, while the hunk `of` a path is
/// hovered and the read offers it: where the header's text must end.
fn discard_hunk(c: &mut Canvas, diff: &DiffAt, of: (&str, &Hunk), at: Rect) -> f32 {
    let (path, hunk) = of;
    let i = hunk.index;
    let hovered = [Hit::Hunk(i), Hit::StageHunk(i), Hit::DiscardHunk(i)]
        .into_iter()
        .any(|h| c.look.hover.as_ref() == Some(&(diff.target)(h)));
    if hunk.asking || !hovered || !diff.view.hunk_offered(path, i) {
        return at.right();
    }
    let dimmed = diff.view.unreachable.clone();
    let button = IconButton {
        icon: Icon::Eraser,
        target: (diff.target)(Hit::DiscardHunk(i)),
        label: dimmed.clone().unwrap_or_else(|| discard_label(DiscardKind::Hunk).into()),
        dimmed: dimmed.is_some(),
    };
    icon_button(c, at, button);
    at.x - 10.0
}
