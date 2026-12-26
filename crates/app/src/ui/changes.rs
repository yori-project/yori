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

use super::scene::{Item, Look, Scene, Target, baseline, clip, over};
use super::text::{Face, Fonts};
use crate::language::{Message, Shown};
use crate::model::changes::Hit;
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;

mod blocks;
mod diff;
mod file_list;
mod foot;
mod head;
mod icons;
pub(super) mod sizes;
mod switcher;
#[cfg(test)]
mod tests;
pub(super) use diff::{DiffAt, diff};
pub use switcher::switcher;

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(s: &mut Scene, fonts: &Fonts, face: Face, size: f32, x: f32, y: f32, h: f32, colour: Rgba, t: Shown) {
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
    label: Message,
    target: Target,
) -> f32 {
    let ui = &look.theme.ui;
    let label = look.show(label);
    let w = fonts.measure(Face::UiMedium, size, label.text()) + 24.0;
    let r = Rect::new(right - w, y, w, h);
    let hovered = look.hover.as_ref() == Some(&target);
    s.rect(r, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, h / 2.0);
    text(s, fonts, Face::UiMedium, size, r.x + 12.0, r.y, r.h, ui.text, label.clone());
    s.hit_area(r, target, label);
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
    options: &[(Shown, bool, Target)],
    fill: bool,
) {
    let ui = &look.theme.ui;
    s.rect(rect, ui.field, rect.h / 2.0);
    let pad = (rect.h - inner_h) / 2.0;
    let widths: Vec<f32> = if fill {
        let each = (rect.w - 2.0 * pad - 4.0 * (options.len() as f32 - 1.0)) / options.len() as f32;
        vec![each; options.len()]
    } else {
        options.iter().map(|(l, _, _)| fonts.measure(Face::Ui, size, l.text()) + 16.0).collect()
    };
    let mut x = rect.x + pad;
    for ((label, on, target), w) in options.iter().zip(widths) {
        let b = Rect::new(x, rect.y + pad, w, inner_h);
        if *on {
            s.rect(b, over(ui.text.with_alpha(0.14), ui.field), b.h / 2.0);
        } else if look.hover.as_ref() == Some(target) {
            s.rect(b, ui.selected, b.h / 2.0);
        }
        let tw = fonts.measure(Face::Ui, size, label.text());
        let tx = if fill { b.x + (b.w - tw) / 2.0 } else { b.x + 8.0 };
        text(s, fonts, Face::Ui, size, tx, b.y, b.h, if *on { ui.text } else { ui.muted }, label.clone());
        s.hit_area(b, target.clone(), label.clone());
        x += w + if fill { 4.0 } else { 2.0 };
    }
}

/// The width of the Layout buttons, for placing them from the right.
fn segments_width(fonts: &mut Fonts, size: f32, options: &[(Shown, bool, Target)]) -> f32 {
    options.iter().map(|(l, _, _)| fonts.measure(Face::Ui, size, l.text()) + 16.0).sum::<f32>()
        + 2.0 * (options.len() as f32 - 1.0)
        + 4.0
}

/// Drawing cut to an area, and the click areas made meanwhile with it:
/// a row scrolled partly out of a list must not be clicked where it isn't
/// shown, over what lies above or below the list.
struct Clipped {
    area: Rect,
    from: usize,
}

impl Clipped {
    /// Start cutting what `s` draws to `area`.
    fn start(s: &mut Scene, area: Rect) -> Self {
        s.items.push(Item::Clip(Some(area)));
        Clipped { area, from: s.hits.len() }
    }

    /// Stop cutting, and cut the click areas made since the start to the
    /// area, dropping those wholly out of it.
    fn end(self, s: &mut Scene) {
        s.items.push(Item::Clip(None));
        let made = s.hits.split_off(self.from);
        s.hits.extend(made.into_iter().filter_map(|mut h| {
            h.rect = clip(h.rect, self.area)?;
            Some(h)
        }));
    }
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
    s.unnamed_area(left, Target::Changes(id, Hit::Files));
    s.unnamed_area(right, Target::Changes(id, Hit::Diff));
    let mut canvas = super::canvas::Canvas { s: &mut *s, look, fonts: &mut *fonts };
    let asking = w.win().prompt.is_some();
    file_list::draw(&mut canvas, file_list::Card { pane: id, view, asking }, left);
    let target = |hit: Hit| Target::Changes(id, hit);
    diff(s, w, look, fonts, &DiffAt { pane: id, view, card: right, target: &target });
}
