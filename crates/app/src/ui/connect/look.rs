//! How Add a machine's card looks beyond its words and buttons: each of
//! its sections (waiting nearby, your SSH hosts, a run's steps) on a soft
//! card of its own, and a pairing's code as a box for each digit.

use crate::language::Theirs;
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::ui::scene::{Item, Scene, baseline, over};
use crate::ui::text::{Face, Fonts};

/// How far a section's card reaches past its rows, either side.
const SECTION_PAD: (f32, f32) = (14.0, 6.0);
/// A section card's corners.
const SECTION_RADIUS: f32 = 14.0;
/// A digit's box, and the gap between boxes (wider between halves).
const DIGIT: (f32, f32) = (46.0, 58.0);
const DIGIT_GAP: (f32, f32) = (8.0, 18.0);

/// A section's soft card under what was drawn from item `under` on, its
/// rows in `rows` (the card reaches a little past them).
pub(super) fn section(s: &mut Scene, ui: &UiColours, under: usize, rows: Rect) {
    let (px, py) = SECTION_PAD;
    let rect = Rect::new(rows.x - px, rows.y - py, rows.w + 2.0 * px, rows.h + 2.0 * py);
    let fill = over(ui.text.with_alpha(0.045), ui.dialog);
    let card = Item::Rect { rect, fill, border: Rgba::default(), border_width: 0.0, radius: SECTION_RADIUS };
    s.items.insert(under.min(s.items.len()), card);
}

/// `code`'s digits, a box each, centred in `area`'s width from its top;
/// where they end.
pub(super) fn code(s: &mut Scene, fonts: &mut Fonts, ui: &UiColours, area: Rect, code: &str) -> f32 {
    let digits: Vec<char> = code.chars().filter(|c| !c.is_whitespace()).collect();
    let (w, h) = DIGIT;
    let half = digits.len() / 2;
    let gaps = digits.len().saturating_sub(1) as f32 * DIGIT_GAP.0 + (DIGIT_GAP.1 - DIGIT_GAP.0);
    let mut x = area.x + ((area.w - digits.len() as f32 * w - gaps) / 2.0).round();
    let size = (h * 0.5).round();
    for (i, digit) in digits.iter().enumerate() {
        let rect = Rect::new(x, area.y, w, h);
        s.boxed(rect, ui.field, ui.dialog_border, 1.0, 12.0);
        let t = digit.to_string();
        let dw = fonts.measure(Face::Mono, size, &t);
        let at = baseline(fonts, Face::Mono, size, rect.y, rect.h);
        s.items.push(Item::Text {
            x: (x + (w - dw) / 2.0).round(),
            baseline: at,
            face: Face::Mono,
            size,
            spacing: 0.0,
            colour: ui.text,
            text: Theirs::code(t).into(),
        });
        x += w + if i + 1 == half { DIGIT_GAP.1 } else { DIGIT_GAP.0 };
    }
    area.y + h
}
