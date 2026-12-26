//! The Share dialog's pieces in the Float look:
//! a choice as segments on a track,
//! a key code with each of its parts on a box of its own, and the soft
//! cards its key code panel and its people sit on.

use super::Hit;
use crate::language::{Message, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::ui::scene::{Item, Look, Scene, Target, baseline, over};
use crate::ui::text::{Face, Fonts};

/// A segment's height, and the track's padding around the segments.
const SEGMENT: f32 = 30.0;
const TRACK_PAD: f32 = 3.0;
/// The least room beside a segment's words, both sides together.
const SEGMENT_PAD: f32 = 16.0;
/// A key code part's box: its height, padding and the gap between boxes.
const PART: f32 = 46.0;
const PART_PAD: f32 = 12.0;
const PART_GAP: f32 = 8.0;
/// A soft card's corners.
const CARD_RADIUS: f32 = 14.0;

/// One segment: the words it shows, the name a click finds it by, what it
/// does, and whether it is the one chosen.
pub(super) struct Segment {
    pub shown: Message,
    pub name: Message,
    pub hit: Hit,
    pub chosen: bool,
}

/// A choice's two segments, and whether they take a click (not while a
/// key code is made or a join is asked about).
pub(super) struct Choice {
    pub options: [Segment; 2],
    pub enabled: bool,
}

/// `choice`'s segments side by side on a track at the top of `at`, the
/// chosen one filled. Its height.
pub(super) fn segments(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, choice: &Choice) -> f32 {
    let (options, enabled) = (&choice.options, choice.enabled);
    let ui = &look.theme.ui;
    let height = SEGMENT + 2.0 * TRACK_PAD;
    let track = Rect::new(at.x, at.y, at.w, height);
    s.rect(track, ui.field, height / 2.0);
    let size = look.ui_size;
    let needed = options
        .each_ref()
        .map(|option| fonts.measure(face_of(option), size, look.show(option.shown.clone()).text()) + SEGMENT_PAD);
    let widths = widths(needed, at.w - 2.0 * TRACK_PAD);
    let mut x = track.x + TRACK_PAD;
    for (option, width) in options.iter().zip(widths) {
        let r = Rect::new(x, track.y + TRACK_PAD, width, SEGMENT);
        x = r.right();
        let target = Target::Share(option.hit.clone());
        let hovered = enabled && look.hover.as_ref() == Some(&target);
        if option.chosen {
            s.rect(r, over(ui.text.with_alpha(0.16), ui.field), SEGMENT / 2.0);
        } else if hovered {
            s.rect(r, over(ui.text.with_alpha(0.07), ui.field), SEGMENT / 2.0);
        }
        let face = face_of(option);
        let colour = if option.chosen {
            ui.text
        } else if enabled {
            ui.muted
        } else {
            ui.label
        };
        let words = fonts.fit_shown(face, size, look.show(option.shown.clone()), r.w - SEGMENT_PAD);
        let tw = fonts.measure(face, size, words.text());
        let y = baseline(fonts, face, size, r.y, r.h);
        let x = (r.x + (r.w - tw) / 2.0).round();
        s.items.push(Item::Text { x, baseline: y, face, size, spacing: 0.0, colour, text: words });
        if enabled && !option.chosen {
            s.hit_area(r, target, look.show(option.name.clone()));
        }
    }
    height
}

fn face_of(option: &Segment) -> Face {
    if option.chosen { Face::UiSemibold } else { Face::UiMedium }
}

/// How wide each segment is in `room`: halves, unless one needs more than
/// its half; then each has what it needs and an even share of what is left.
fn widths(needed: [f32; 2], room: f32) -> [f32; 2] {
    let half = room / 2.0;
    if needed.iter().all(|width| *width <= half) {
        return [half; 2];
    }
    let left = room - needed[0] - needed[1];
    needed.map(|width| width + left / 2.0)
}

/// `code`'s parts (`otter-lamp-49-river`), each on a box, from `(x, y)`
/// and wrapping within `width`: the height they take.
pub(super) fn code(s: &mut Scene, fonts: &mut Fonts, look: &Look, at: Rect, code: &str) -> f32 {
    let ui = &look.theme.ui;
    let size = (look.ui_size * 20.0 / 13.0).round();
    let (mut x, mut y) = (at.x, at.y);
    for part in code.split(['-', ' ']).filter(|p| !p.is_empty()) {
        let w = fonts.measure(Face::Mono, size, part) + 2.0 * PART_PAD;
        if x > at.x && x + w > at.x + at.w {
            (x, y) = (at.x, y + PART + PART_GAP);
        }
        let r = Rect::new(x, y, w, PART);
        s.boxed(r, ui.field, ui.dialog_border, 1.0, 12.0);
        let b = baseline(fonts, Face::Mono, size, r.y, r.h);
        s.items.push(Item::Text {
            x: r.x + PART_PAD,
            baseline: b,
            face: Face::Mono,
            size,
            spacing: 0.0,
            colour: ui.text,
            text: look.show(Theirs::code(part)),
        });
        x = r.right() + PART_GAP;
    }
    y + PART - at.y
}

/// A soft card on the dialog at `rect`, under what was drawn from item
/// `under` on.
pub(super) fn soft_card(s: &mut Scene, ui: &UiColours, under: usize, rect: Rect) {
    let fill = over(ui.text.with_alpha(0.06), ui.dialog);
    let card = Item::Rect { rect, fill, border: Rgba::default(), border_width: 0.0, radius: CARD_RADIUS };
    s.items.insert(under.min(s.items.len()), card);
}

/// A track in the field's colour at `rect`, fully round, under what was
/// drawn from item `under` on: a choice's segments sit on it.
pub(super) fn track(s: &mut Scene, ui: &UiColours, under: usize, rect: Rect) {
    let card = Item::Rect { rect, fill: ui.field, border: Rgba::default(), border_width: 0.0, radius: rect.h / 2.0 };
    s.items.insert(under.min(s.items.len()), card);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_are_halves_unless_one_needs_more() {
        assert_eq!(widths([80.0, 40.0], 200.0), [100.0, 100.0]);
        assert_eq!(widths([120.0, 40.0], 200.0), [140.0, 60.0]);
    }
}
