//! The languages on the first card of the quick start, after a globe, so
//! that someone who can't read the card finds their own: a pill each, the
//! chosen one lit, over as many lines as they need.

use crate::language::{Offer, Shown};
use crate::model::layout::Rect;
use crate::model::quick_start::Hit;
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Target, globe, over};
use crate::ui::text::Face;

/// The most lines of them, which the card has room for in the smallest
/// window: Settings has them all.
const MOST_LINES: usize = 3;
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
    let offers = w.languages.offers();
    let set = words(c);
    let labels: Vec<Shown> = offers
        .iter()
        .map(|offer| {
            let label = c.look.show(offer.label());
            c.fonts.fit_first_value(set.face, set.size, label, room - 2.0 * PILL_PAD)
        })
        .collect();
    let widths: Vec<f32> =
        labels.iter().map(|label| (c.measure(set, label.text()) + 2.0 * PILL_PAD).ceil().min(room)).collect();
    let chosen = offers.iter().position(|offer| offer.tag == *w.language_chosen());
    let mut bottom = at.y;
    for Place { of, x, line } in places(&widths, chosen, room) {
        let pill_at = Rect::new(left + x, at.y + line as f32 * (PILL_H + GAP), widths[of], PILL_H);
        pill(c, pill_at, &offers[of], labels[of].clone(), chosen == Some(of));
        bottom = pill_at.bottom();
    }
    bottom
}

/// Where a pill goes: which language's, how far along and on which line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    of: usize,
    x: f32,
    line: usize,
}

/// The places of pills `widths` wide in lines `room` wide, in order: as many
/// as [`MOST_LINES`] hold, the last leaving first, but never the `chosen`.
fn places(widths: &[f32], chosen: Option<usize>, room: f32) -> Vec<Place> {
    let mut kept: Vec<usize> = (0..widths.len()).collect();
    loop {
        let placed = in_lines(&kept, widths, room);
        let fits = placed.last().is_none_or(|last| last.line < MOST_LINES);
        match kept.iter().rposition(|of| Some(*of) != chosen) {
            Some(last) if !fits => kept.remove(last),
            _ => return placed,
        };
    }
}

/// Each of `kept` after the one before it, or on a new line when it wouldn't
/// fit.
fn in_lines(kept: &[usize], widths: &[f32], room: f32) -> Vec<Place> {
    let (mut x, mut line) = (0.0, 0);
    let place = |&of: &usize| {
        if x > 0.0 && x + widths[of] > room {
            (x, line) = (0.0, line + 1);
        }
        let placed = Place { of, x, line };
        x += widths[of] + GAP;
        placed
    };
    kept.iter().map(place).collect()
}

/// `offer` at `at` as `label`, a click on which uses it.
fn pill(c: &mut Canvas, at: Rect, offer: &Offer, label: Shown, chosen: bool) {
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
    c.text(Rect::new(at.x + PILL_PAD, at.y, at.w - 2.0 * PILL_PAD, at.h), set, label);
    c.s.hit_area(at, target, c.look.show(offer.label()));
}

/// How a pill's words look.
fn words(c: &Canvas) -> Type {
    Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(widths: &[f32], chosen: usize) -> Vec<(usize, usize)> {
        places(widths, Some(chosen), 100.0).iter().map(|place| (place.of, place.line)).collect()
    }

    #[test]
    fn the_first_languages_are_kept_and_the_one_chosen() {
        assert_eq!(kept(&[40.0, 40.0, 40.0], 0), [(0, 0), (1, 0), (2, 1)]);
        assert_eq!(kept(&[90.0; 5], 0), [(0, 0), (1, 1), (2, 2)]);
        assert_eq!(kept(&[90.0; 5], 4), [(0, 0), (1, 1), (4, 2)]);
    }
}
