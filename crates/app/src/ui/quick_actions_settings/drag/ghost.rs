//! What is dragged, beside the pointer: its icon and name, and what letting it
//! go now does.

use super::super::controls::{Shades, set, text};
use super::{QuickDrag, Verdict};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::canvas::Canvas;
use crate::ui::quick_actions::draw_action_look;
use crate::ui::text::Face;

/// The most of it that is drawn.
const WIDEST: f32 = 290.0;
const HEIGHT: f32 = 56.0;

/// Draw `drag` beside the pointer.
pub(in super::super) fn draw(c: &mut Canvas, w: &Workspace, drag: &QuickDrag) {
    let ui = c.ui();
    let file = &w.quick_actions.file;
    let item = w.quick_item(file, drag.lifted.placed());
    let inside = match file.items_of(drag.lifted.placed()).len() {
        0 => String::new(),
        n => format!(" and {n} inside"),
    };
    let name = format!("{}{inside}", item.name);
    let words = drag.words(w);
    let colour = match drag.verdict() {
        Verdict::Goes(_) => ui.focus,
        Verdict::Refused(..) => ui.needs_you_text,
        Verdict::Nowhere | Verdict::Stays => ui.label,
    };
    let (bold, small) = (set(c, Face::UiSemibold, 13.0, ui.text), set(c, Face::UiMedium, 12.0, colour));
    let longest = c.measure(bold, &name).max(c.measure(small, &words));
    let size = (longest + 57.0).min(WIDEST);
    let (px, py) = c.look.pointer;
    let (ww, wh) = c.s.size;
    let card = Rect::new((px + 16.0).min(ww - size - 8.0), (py + 14.0).min(wh - HEIGHT - 8.0), size, HEIGHT);
    c.s.boxed(card, ui.dialog, Shades::of(ui).edge, 1.0, 12.0);
    if let Some(look) = &item.look {
        draw_action_look(c, look, Rect::new(card.x + 11.0, card.y + 18.0, 20.0, 20.0), false);
    }
    let row = Rect::new(card.x + 42.0, card.y + 9.0, card.w - 55.0, 19.0);
    text(c, row, bold, &name);
    text(c, Rect { y: row.bottom(), ..row }, small, &words);
}
