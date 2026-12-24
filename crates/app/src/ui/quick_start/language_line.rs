//! The languages on the first card of the quick start, after a globe, so
//! that someone who can't read the card finds their own: a pill each, the
//! chosen one lit, over as many lines as they need.

use crate::language::Offer;
use crate::model::layout::Rect;
use crate::model::quick_start::Hit;
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Target, globe, over};
use crate::ui::text::Face;

/// The most languages on the card, those built in first: Settings has them
/// all.
const MOST: usize = 6;
/// A pill's height, what it has either side of its words, and what is
/// between two of them.
const PILL_H: f32 = 26.0;
const PILL_PAD: f32 = 11.0;
const GAP: f32 = 6.0;
/// The globe, and from its left to the first pill.
const GLOBE: f32 = 15.0;
const GLOBE_IN: f32 = 23.0;

/// The languages from `at`'s top, across it; where they end.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, at: Rect) -> f32 {
    let colour = c.ui().label;
    globe(c.s, at.x, at.y + (PILL_H - GLOBE) / 2.0, GLOBE, colour);
    let left = at.x + GLOBE_IN;
    let room = at.right() - left;
    let (mut x, mut y) = (left, at.y);
    for offer in w.languages.offers().iter().take(MOST) {
        let label = c.look.show(offer.label());
        let width = (c.measure(words(c), label.text()) + 2.0 * PILL_PAD).ceil().min(room);
        if x > left && x + width > at.right() {
            (x, y) = (left, y + PILL_H + GAP);
        }
        pill(c, Rect::new(x, y, width, PILL_H), offer, offer.tag == *w.language_chosen());
        x += width + GAP;
    }
    y + PILL_H
}

/// `offer` at `at`, a click on which uses it.
fn pill(c: &mut Canvas, at: Rect, offer: &Offer, chosen: bool) {
    let ui = c.ui();
    let target = Target::QuickStart(Hit::Language(offer.tag.clone()));
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = match (chosen, hovered) {
        (true, _) => ui.selected,
        (false, true) => ui.selected.with_alpha(0.6),
        (false, false) => over(ui.selected.with_alpha(0.25), ui.dialog),
    };
    c.s.boxed(at, fill, if chosen { ui.accent } else { ui.border }, 1.0, PILL_H / 2.0);
    let set = Type { colour: if chosen || hovered { ui.text } else { ui.secondary }, ..words(c) };
    let label = c.look.show(offer.label());
    c.fitted_shown(Rect::new(at.x + PILL_PAD, at.y, at.w - 2.0 * PILL_PAD, at.h), set, label.clone());
    c.s.hit_area(at, target, label);
}

/// How a pill's words look.
fn words(c: &Canvas) -> Type {
    Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text }
}
