//! Drawing a changes view from `model::changes`: in
//! its pane's rectangle, its two cards
//! side by side. On the left the branch button with ahead and behind, the
//! Compare buttons, the staged and not-staged files with their checkboxes
//! and counts ("new", "renamed"), and the commit message and button; on
//! the right the file's header with Unified / Side by side and Stage file,
//! then its hunks, each with Stage hunk, the changed words marked, lines
//! in their syntax colours (`syntax`) and unchanged lines folded. Only the
//! rows in view are drawn, so a 1 MiB diff costs as a screenful.
//!
//! And the branch switcher, which has no board: as the owner
//! answered.

mod file_title;
mod syntax;

use super::scene::{Item, Look, Scene, Target, baseline, over};
use super::text::{Face, Fonts};
use crate::model::changes::{Hit, List, View};
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;
use yori_client::git::Compare;
use yori_client::git::diff::Change;

mod blocks;
mod diff;
mod head;
pub(super) mod sizes;
mod switcher;
pub(super) use diff::{DiffAt, diff};
use sizes::Sizes;
pub use switcher::switcher;

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(s: &mut Scene, fonts: &Fonts, face: Face, size: f32, x: f32, y: f32, h: f32, colour: Rgba, t: String) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t,
    });
}

/// A pill button (`Stage file`, `Stage hunk`).
#[allow(clippy::too_many_arguments)] // a control: where, what it says, what it does
fn button(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    right: f32,
    y: f32,
    h: f32,
    size: f32,
    label: &str,
    target: Target,
) -> f32 {
    let ui = &look.theme.ui;
    let w = fonts.measure(Face::UiMedium, size, label) + 24.0;
    let r = Rect::new(right - w, y, w, h);
    let hovered = look.hover.as_ref() == Some(&target);
    s.rect(r, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, h / 2.0);
    text(s, fonts, Face::UiMedium, size, r.x + 12.0, r.y, r.h, ui.text, label.to_string());
    s.hit_area(r, target, label.to_string());
    r.x
}

/// Two or three pills on a track, one lifted (Compare, Layout).
#[allow(clippy::too_many_arguments)] // a control: where, its options, and how it looks
fn segments(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    rect: Rect,
    inner_h: f32,
    size: f32,
    options: &[(&str, bool, Target)],
    fill: bool,
) {
    let ui = &look.theme.ui;
    s.rect(rect, ui.field, rect.h / 2.0);
    let pad = (rect.h - inner_h) / 2.0;
    let widths: Vec<f32> = if fill {
        let each = (rect.w - 2.0 * pad - 4.0 * (options.len() as f32 - 1.0)) / options.len() as f32;
        vec![each; options.len()]
    } else {
        options.iter().map(|(l, _, _)| fonts.measure(Face::Ui, size, l) + 16.0).collect()
    };
    let mut x = rect.x + pad;
    for ((label, on, target), w) in options.iter().zip(widths) {
        let b = Rect::new(x, rect.y + pad, w, inner_h);
        if *on {
            s.rect(b, over(ui.text.with_alpha(0.14), ui.field), b.h / 2.0);
        } else if look.hover.as_ref() == Some(target) {
            s.rect(b, ui.selected, b.h / 2.0);
        }
        let tw = fonts.measure(Face::Ui, size, label);
        let tx = if fill { b.x + (b.w - tw) / 2.0 } else { b.x + 8.0 };
        text(s, fonts, Face::Ui, size, tx, b.y, b.h, if *on { ui.text } else { ui.muted }, label.to_string());
        s.hit_area(b, target.clone(), label.to_string());
        x += w + if fill { 4.0 } else { 2.0 };
    }
}

/// The width of the Layout buttons, for placing them from the right.
fn segments_width(fonts: &mut Fonts, size: f32, labels: &[&str]) -> f32 {
    labels.iter().map(|l| fonts.measure(Face::Ui, size, l) + 16.0).sum::<f32>()
        + 2.0 * (labels.len() as f32 - 1.0)
        + 4.0
}

/// The branch icon (the board's: two commits and a branch), in strokes:
/// here, and before the pane bar's branch.
pub(super) fn branch_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    let stroke = super::files::STROKE;
    for (x, y) in [(6.0, 5.0), (6.0, 19.0), (18.0, 8.0)] {
        let r = 2.0 * k + stroke / 2.0;
        let (px, py) = p(x, y);
        s.boxed(Rect::new(px - r, py - r, 2.0 * r, 2.0 * r), Rgba::default(), colour, stroke, r);
    }
    s.line(p(6.0, 7.0), p(6.0, 17.0), stroke, colour);
    s.line(p(18.0, 10.0), p(17.0, 13.5), stroke, colour);
    s.line(p(17.0, 13.5), p(8.0, 17.5), stroke, colour);
}

/// A checkbox, ticked in the accent (the board's `accent-color`).
pub(super) fn checkbox(s: &mut Scene, look: &Look, x: f32, cy: f32, checked: bool, hovered: bool) {
    let ui = &look.theme.ui;
    let r = Rect::new(x, cy - 6.5, 13.0, 13.0);
    if checked {
        s.rect(r, ui.accent, 4.5);
        s.line((r.x + 3.0, cy), (r.x + 5.5, cy + 2.5), 1.6, ui.text_on_accent);
        s.line((r.x + 5.5, cy + 2.5), (r.x + 10.0, cy - 2.5), 1.6, ui.text_on_accent);
    } else {
        s.boxed(r, if hovered { ui.selected } else { ui.field }, ui.label, 1.0, 4.5);
    }
}

/// Draw the changes view in pane `id`, in `rect`.
pub fn draw(
    s: &mut Scene,
    w: &crate::model::workspace::Workspace,
    look: &Look,
    fonts: &mut Fonts,
    id: PaneId,
    rect: Rect,
    focused: bool,
) {
    let Some(view) = w.changes.get(&id) else { return };
    let ui = &look.theme.ui;
    let border = if focused { super::scene::over(ui.focus, ui.pane) } else { ui.border };
    s.boxed(rect, ui.pane, border, 1.0, look.theme.pane.radius);
    let (rect, gap) = (rect.inset(blocks::PAD, blocks::PAD, blocks::PAD, blocks::PAD), blocks::PAD);
    let left_w = (rect.w * 0.3).clamp(240.0, 360.0).min(rect.w * 0.5);
    let left = Rect::new(rect.x, rect.y, left_w, rect.h);
    let right = Rect::new(rect.x + left_w + gap, rect.y, (rect.w - left_w - gap).max(0.0), rect.h);
    s.rect(right, blocks::card_fill(ui), blocks::CARD_RADIUS);
    s.hit_area(left, Target::Changes(id, Hit::Files), "");
    s.hit_area(right, Target::Changes(id, Hit::Diff), "");
    files(s, look, fonts, id, view, left);
    let target = |hit: Hit| Target::Changes(id, hit);
    diff(s, w, look, fonts, &DiffAt { pane: id, view, card: right, target: &target });
}

fn files(s: &mut Scene, look: &Look, fonts: &mut Fonts, id: PaneId, view: &View, card: Rect) {
    let ui = &look.theme.ui;
    let z = Sizes::of(look);

    // The branch button, the sync button and the git menu's.
    let mut canvas = super::canvas::Canvas { s, look, fonts };
    let mut y = head::draw(&mut canvas, id, view, card) + 10.0;

    // Compare: Uncommitted or Branch vs main.
    let base = view.read.as_ref().and_then(|r| r.base.clone()).unwrap_or_else(|| "main".into());
    let vs = format!("Branch vs {base}");
    let options = [
        ("Uncommitted", view.compare == Compare::Uncommitted, Target::Changes(id, Hit::Compare(Compare::Uncommitted))),
        (vs.as_str(), view.compare == Compare::Branch, Target::Changes(id, Hit::Compare(Compare::Branch))),
    ];
    segments(s, look, fonts, Rect::new(card.x, y, card.w, 34.0), 28.0, z.small, &options, true);
    y += 34.0 + 12.0;

    // The commit message and button, at the foot.
    let foot_h = 12.0 + 18.0 + 8.0 + 34.0 + 8.0 + 34.0 + 12.0 + if view.said.is_some() { 22.0 } else { 0.0 };
    let foot = Rect::new(card.x, card.bottom() - foot_h, card.w, foot_h);
    let list = Rect::new(card.x + 8.0, y + 8.0, card.w - 16.0, (foot.y - y - 8.0 - blocks::PAD).max(0.0));
    s.rect(Rect::new(card.x, y, card.w, foot.y - blocks::PAD - y), blocks::card_fill(ui), blocks::CARD_RADIUS);

    // The lists, each under its label, the rows scrolled.
    s.items.push(Item::Clip(Some(list)));
    let mut ly = list.y - view.list_scroll as f32 * 30.0;
    for l in view.lists() {
        let files = view.files(*l);
        let title = match l {
            List::Staged => format!("STAGED · {}", files.len()),
            List::Unstaged => format!("NOT STAGED · {}", files.len()),
            List::Branch | List::WorkingTree => format!("ON THIS BRANCH · {}", files.len()),
            List::Conflicts => format!("CONFLICTS · {}", files.len()),
        };
        let pad = if *l == view.lists()[0] { 6.0 } else { 10.0 };
        s.items.push(Item::Text {
            x: list.x + 6.0,
            baseline: baseline(fonts, Face::Ui, z.label, ly + pad, 14.0),
            face: Face::Ui,
            size: z.label,
            spacing: 0.8,
            colour: ui.label,
            text: title,
        });
        ly += pad + 14.0 + 4.0;
        for f in files {
            let row = Rect::new(list.x, ly, list.w, 30.0);
            ly += 32.0;
            if row.bottom() < list.y || row.y > list.bottom() {
                continue;
            }
            let selected = view.selected.as_ref() == Some(&(*l, f.path.clone()));
            let file_target = Target::Changes(id, Hit::File(*l, f.path.clone()));
            if selected {
                s.rect(row, ui.selected, super::row_look::RADIUS);
            } else if look.hover.as_ref() == Some(&file_target) {
                s.rect(row, ui.selected.with_alpha(0.5), super::row_look::RADIUS);
            }
            s.hit_area(row, file_target, f.path.clone());
            let mid = row.y + row.h / 2.0;
            if !l.read_only() {
                let check = Target::Changes(id, Hit::Check(*l, f.path.clone()));
                let hovered = look.hover.as_ref() == Some(&check);
                checkbox(s, look, row.x + 6.0, mid, *l == List::Staged, hovered);
                let label = match l {
                    List::Staged => format!("Unstage {}", f.path),
                    List::Conflicts => format!("Mark {} resolved", f.path),
                    _ => format!("Stage {}", f.path),
                };
                s.hit_area(Rect::new(row.x, row.y, 6.0 + 13.0 + 4.0, row.h), check, label);
            }
            let tx = row.x + 6.0 + if !l.read_only() { 13.0 + 8.0 } else { 0.0 };
            // The counts, or "renamed".
            let (added, removed) = f.counts();
            let mut right = row.right() - 6.0;
            if f.binary {
                let t = "binary".to_string();
                let tw = fonts.measure(Face::Ui, z.label, &t);
                text(s, fonts, Face::Ui, z.label, right - tw, row.y, row.h, ui.muted, t);
                right -= tw + 8.0;
            } else if f.change == Change::Renamed && f.hunks.is_empty() {
                let t = "renamed".to_string();
                let tw = fonts.measure(Face::Ui, z.label, &t);
                text(s, fonts, Face::Ui, z.label, right - tw, row.y, row.h, ui.muted, t);
                right -= tw + 8.0;
            } else {
                let space = fonts.measure(Face::Mono, z.mono_small, " ");
                if removed > 0 || f.change != Change::New {
                    let t = format!("−{removed}");
                    let tw = fonts.measure(Face::Mono, z.mono_small, &t);
                    text(s, fonts, Face::Mono, z.mono_small, right - tw, row.y, row.h, ui.diff_count_removed, t);
                    right -= tw + space;
                }
                let t = format!("+{added}");
                let tw = fonts.measure(Face::Mono, z.mono_small, &t);
                text(s, fonts, Face::Mono, z.mono_small, right - tw, row.y, row.h, ui.diff_count_added, t);
                right -= tw + 8.0;
            }
            let shown = match (&f.from, f.change) {
                (Some(from), Change::Renamed | Change::Copied) => format!("{from} → {}", f.path),
                _ => f.path.clone(),
            };
            let tag = match f.change {
                _ if *l == List::Conflicts => Some("conflict"),
                Change::New => Some("new"),
                Change::Deleted => Some("deleted"),
                _ => None,
            };
            let tag_w = tag.map(|t| fonts.measure(Face::Ui, z.label, t) + 6.0).unwrap_or(0.0);
            let shown = fonts.fit(Face::Mono, z.small, &shown, (right - tx - tag_w).max(0.0));
            let pw = fonts.measure(Face::Mono, z.small, &shown);
            text(s, fonts, Face::Mono, z.small, tx, row.y, row.h, ui.text, shown);
            if let Some(tag) = tag {
                let colour = if f.change == Change::New { ui.diff_new } else { ui.diff_count_removed };
                text(s, fonts, Face::Ui, z.label, tx + pw + 6.0, row.y, row.h, colour, tag.into());
            }
        }
    }
    s.items.push(Item::Clip(None));

    // The foot: the message, the button, and what the last change said.
    s.rect(foot, blocks::card_fill(ui), blocks::CARD_RADIUS);
    let inner = foot.inset(0.0, 12.0, 0.0, 12.0);
    let mut fy = foot.y + 12.0;
    text(s, fonts, Face::Ui, z.small, inner.x, fy, 18.0, ui.muted, "Commit message".into());
    fy += 18.0 + 8.0;
    let field = Rect::new(inner.x, fy, inner.w, 34.0);
    let editing = view.editing && view.compare == Compare::Uncommitted;
    s.boxed(field, ui.field, if editing { ui.accent } else { ui.dialog_border }, 1.0, 10.0);
    let (shown, colour) = if view.message.is_empty() && !editing {
        ("What this commit does".to_string(), ui.label)
    } else {
        // The end of a long message, so what's typed shows.
        let room = field.w - 20.0;
        let mut m = view.message.replace('\n', " ⏎ ");
        while fonts.measure(Face::Ui, z.base, &m) > room && !m.is_empty() {
            m.remove(0);
        }
        (m, ui.text)
    };
    let sw = fonts.measure(Face::Ui, z.base, &shown);
    text(s, fonts, Face::Ui, z.base, field.x + 10.0, field.y, field.h, colour, shown);
    if editing && look.focused {
        let x = if view.message.is_empty() { field.x + 10.0 } else { field.x + 11.0 + sw };
        s.rect(Rect::new(x.round(), field.y + 8.0, 1.5, field.h - 16.0), ui.accent, 0.0);
    }
    s.hit_area(field, Target::Changes(id, Hit::Message), "Commit message");
    fy += 34.0 + 8.0;
    let commit = Rect::new(inner.x, fy, inner.w, 34.0);
    let label = if view.busy() { "Working…".to_string() } else { view.commit_label() };
    let can = view.staged_count() > 0 && view.compare == Compare::Uncommitted && view.files(List::Conflicts).is_empty();
    let target = Target::Changes(id, Hit::Commit);
    let fill = if !can {
        ui.accent.with_alpha(0.35)
    } else if look.hover.as_ref() == Some(&target) {
        super::scene::over(ui.text.with_alpha(0.12), ui.accent)
    } else {
        ui.accent
    };
    s.rect(commit, fill, commit.h / 2.0);
    let lw = fonts.measure(Face::UiSemibold, z.base, &label);
    text(
        s,
        fonts,
        Face::UiSemibold,
        z.base,
        commit.x + (commit.w - lw) / 2.0,
        commit.y,
        commit.h,
        ui.text_on_accent,
        label.clone(),
    );
    s.hit_area(commit, target, label);
    fy += 34.0 + 6.0;
    if let Some(said) = &view.said {
        let colour = if said.ok { ui.running } else { ui.needs_you_text };
        let t = fonts.fit(Face::Ui, z.small, &said.text, inner.w);
        text(s, fonts, Face::Ui, z.small, inner.x, fy, 18.0, colour, t);
    }
}
