//! The composer at the panel's foot: the message being
//! written in a rounded field, wrapped, at most six lines shown (those
//! around the caret), its placeholder while empty, the send button, and
//! the hint under it, or why the last message wasn't sent.

use super::super::canvas::{Canvas, Type};
use super::super::scene::Target;
use super::super::text::Face;
use super::Sizes;
use super::panel::Place;
use crate::language::Theirs;
use crate::language::messages::chat as says;
use crate::model::chat::panel::Hit;
use crate::model::chat::words;
use crate::model::layout::Rect;

/// The most lines of the message shown at once.
const LINES: usize = 6;

fn text_set(c: &Canvas, z: Sizes) -> Type {
    Type { face: Face::Ui, size: z.px(13.5), colour: c.ui().text }
}

/// How tall the composer is in a panel `width` wide, its padding included.
pub(super) fn height(c: &mut Canvas, at: &Place, width: f32) -> f32 {
    let z = Sizes::of(c.look);
    let shown = lines(c, at.chat.composer.text(), text_room(width, z), z).len().clamp(1, LINES);
    z.px(10.0) + field_height(shown, z) + z.px(6.0) + z.px(15.0) + z.px(12.0)
}

fn text_room(width: f32, z: Sizes) -> f32 {
    (width - z.px(24.0) - z.px(14.0) - z.px(6.0) - z.px(32.0) - z.px(8.0)).max(z.px(40.0))
}

fn field_height(lines: usize, z: Sizes) -> f32 {
    (lines as f32 * z.px(20.0)).max(z.px(32.0)) + z.px(12.0)
}

/// Draw the composer in `area`.
pub(super) fn draw(c: &mut Canvas, at: &Place, area: Rect) {
    let z = Sizes::of(c.look);
    let ui = c.ui();
    let chat = at.chat;
    let room = text_room(area.w, z);
    let text = chat.composer.text();
    let laid = lines(c, text, room, z);
    let shown = laid.len().clamp(1, LINES);
    let field = Rect::new(area.x + z.px(12.0), area.y + z.px(10.0), area.w - z.px(24.0), field_height(shown, z));
    c.s.boxed(field, ui.field, ui.button_border, 1.0, z.px(20.0));
    c.s.hit_area(field, Target::Chat(Hit::Composer), c.look.show(says::message()));
    let text_x = field.x + z.px(14.0);
    let text_top = field.y + z.px(6.0) + ((z.px(32.0) - shown as f32 * z.px(20.0)) / 2.0).max(0.0);
    if text.is_empty() {
        let hint = c.look.show(words::hint(chat, &at.session(), &at.machine()));
        let set = Type { colour: ui.label, ..text_set(c, z) };
        c.fitted_shown(Rect::new(text_x, text_top, room, z.px(20.0)), set, hint);
    }
    let caret = chat.composer.caret();
    let caret_line = laid.iter().rposition(|(start, _)| *start <= caret).unwrap_or(0);
    let first = (caret_line + 1).saturating_sub(LINES).min(laid.len().saturating_sub(LINES));
    for (i, (start, end)) in laid.iter().enumerate().skip(first).take(LINES) {
        let row = Rect::new(text_x, text_top + (i - first) as f32 * z.px(20.0), room, z.px(20.0));
        let words = c.look.show(Theirs::typed(text[*start..*end].trim_end_matches('\n')));
        c.text(row, text_set(c, z), words);
        if i == caret_line && at.w.chat_typing() && c.look.focused && c.look.blink_on {
            let x = text_x + c.measure(text_set(c, z), &text[*start..caret.min(*end)]);
            c.s.rect(Rect::new(x.round(), row.y + z.px(3.0), z.px(1.5), z.px(14.0)), ui.accent, 0.0);
        }
    }
    send_button(c, at, field, z);
    let foot = Rect::new(area.x + z.px(16.0), field.bottom() + z.px(6.0), area.w - z.px(32.0), z.px(15.0));
    let (said, colour) = match &chat.said {
        Some(said) => (said.clone(), ui.needs_you_text),
        None => (says::keys(Theirs::keys("↵"), Theirs::keys("⇧↵")).into(), ui.label),
    };
    let said = c.look.show(said);
    c.fitted_shown(foot, Type { face: Face::Ui, size: z.px(11.0), colour }, said);
}

fn send_button(c: &mut Canvas, at: &Place, field: Rect, z: Sizes) {
    let ui = c.ui();
    let can = at.chat.can_write() && !at.chat.composer.is_blank();
    let side = z.px(32.0);
    let rect = Rect::new(field.right() - z.px(6.0) - side, field.bottom() - z.px(6.0) - side, side, side);
    c.s.rect(rect, if can { ui.accent } else { ui.selected }, side / 2.0);
    let set = Type { face: Face::UiSemibold, size: z.px(15.0), colour: if can { ui.text_on_accent } else { ui.label } };
    let w = c.measure(set, "↑");
    c.text(Rect::new(rect.x + (side - w) / 2.0, rect.y, w, side), set, c.look.show(Theirs::keys("↑")));
    c.s.hit_area(rect, Target::Chat(Hit::Send), c.look.show(says::send()));
}

/// `text` over lines at most `room` wide, at spaces (a word wider than a
/// line broken where it must), and at its line breaks: each line's byte
/// range, a line break kept at its line's end.
fn lines(c: &mut Canvas, text: &str, room: f32, z: Sizes) -> Vec<(usize, usize)> {
    let set = text_set(c, z);
    let mut out = Vec::new();
    let (mut start, mut end) = (0, 0);
    for (i, ch) in text.char_indices() {
        let next = i + ch.len_utf8();
        if ch == '\n' {
            out.push((start, next));
            (start, end) = (next, next);
            continue;
        }
        if c.measure(set, &text[start..next]) > room && next - start > ch.len_utf8() {
            // Back to the last space, if there's one on the line.
            let cut = text[start..i].rfind(' ').map_or(i, |s| start + s + 1);
            out.push((start, cut));
            start = cut;
        }
        end = next;
    }
    if start < end || out.is_empty() || text.ends_with('\n') {
        out.push((start, text.len()));
    }
    out
}
