//! What waits for the person in a chat (a lime card): an
//! offered welcome to accept, a waiting device to add, a stuck chat to
//! drop; and the amber banner above the composer: the machine not
//! answering, where this home stands when it isn't in the chat, why the
//! chat is over here. Each button asks once; while it's asked it says so.

use super::super::canvas::{Canvas, Type};
use super::super::scene::Target;
use super::super::text::Face;
use super::Sizes;
use super::panel::Place;
use super::runs::{self, Align, Laid, Set};
use crate::language::Said;
use crate::model::chat::cards::{Button, Here, banner as banner_of, cards as model_cards};
use crate::model::chat::words::{self, Mark};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;

/// A card in the list: its words laid out, its buttons, and what was
/// said of the last thing asked.
pub(super) struct Card {
    words: Laid,
    buttons: Vec<Button>,
    said: Option<Laid>,
}

/// The cards `at`'s chat shows at the end of its list (`model::chat::cards`),
/// laid out `width` wide; the first says why the last thing asked wasn't done.
pub(super) fn cards(c: &mut Canvas, at: &Place, width: f32) -> Vec<Card> {
    let z = Sizes::of(c.look);
    let room = width - z.px(28.0);
    let set = card_set(c, z);
    let (session, machine) = (at.session(), at.machine());
    let here = Here { session: &session, machine: &machine, owner: at.w.chat_owner(at.key) };
    let mut out: Vec<Card> = model_cards(at.chat, &here)
        .into_iter()
        .map(|card| Card {
            words: runs::lay(c, &runs::runs(c.look, &card.words), &set, room),
            buttons: card.buttons,
            said: None,
        })
        .collect();
    if let (Some(said), Some(first)) = (&at.chat.card_said, out.first_mut()) {
        let set = Set { plain: Type { colour: c.ui().needs_you_text, ..set.plain }, ..set };
        first.said = Some(runs::lay(c, &runs::runs(c.look, &words::plain(said.clone())), &set, room));
    }
    out
}

fn card_set(c: &Canvas, z: Sizes) -> Set {
    let ui = c.ui();
    Set {
        plain: Type { face: Face::Ui, size: z.px(13.0), colour: ui.text },
        strong: Type { face: Face::UiSemibold, size: z.px(13.0), colour: ui.text },
        mono: Type { face: Face::Mono, size: z.px(11.5), colour: ui.label },
        link: Type { face: Face::Ui, size: z.px(13.0), colour: ui.text },
    }
}

impl Card {
    /// How tall it is.
    pub fn height(&self, z: Sizes) -> f32 {
        let said = self.said.as_ref().map_or(0.0, |s| z.px(8.0) + s.count() as f32 * z.px(19.0));
        z.px(24.0) + self.words.count() as f32 * z.px(19.0) + z.px(10.0) + z.px(28.0) + said
    }

    /// Draw it in `r`.
    pub fn draw(&self, c: &mut Canvas, r: Rect, z: Sizes) {
        let ui = c.ui();
        c.s.boxed(r, ui.accent.with_alpha(0.07), ui.accent.with_alpha(0.25), 1.0, z.px(14.0));
        let (x, mut y) = (r.x + z.px(14.0), r.y + z.px(12.0));
        runs::draw(c, &self.words, (x, y), z.px(19.0), Align::Left);
        y += self.words.count() as f32 * z.px(19.0) + z.px(10.0);
        let mut bx = x;
        for b in &self.buttons {
            bx = pill(c, Rect::new(bx, y, 0.0, z.px(28.0)), b, z) + z.px(8.0);
        }
        if let Some(said) = &self.said {
            runs::draw(c, said, (x, y + z.px(28.0) + z.px(8.0)), z.px(19.0), Align::Left);
        }
    }
}

/// A pill button from `at`'s left, `at.h` tall: where it ends.
pub(super) fn pill(c: &mut Canvas, at: Rect, button: &Button, z: Sizes) -> f32 {
    let (label, hit, primary) = (c.look.show(button.label.clone()), button.hit, button.primary);
    let ui = c.ui();
    let set = Type {
        face: Face::UiSemibold,
        size: z.px(if at.h < z.px(26.0) { 12.0 } else { 12.5 }),
        colour: if primary { ui.text_on_accent } else { ui.secondary },
    };
    let w = c.measure(set, label.text()) + 2.0 * z.px(if at.h < z.px(26.0) { 12.0 } else { 14.0 });
    let rect = Rect::new(at.x, at.y, w, at.h);
    let hovered = c.look.hover.as_ref() == Some(&Target::Chat(hit));
    let fill = match (primary, hovered) {
        (true, false) => ui.accent,
        (true, true) => ui.accent.with_alpha(0.85),
        (false, false) => ui.selected,
        (false, true) => ui.button_border,
    };
    c.s.rect(rect, fill, at.h / 2.0);
    let tw = c.measure(set, label.text());
    c.text(Rect::new(rect.x + (w - tw) / 2.0, rect.y, tw, rect.h), set, label.clone());
    c.s.hit_area(rect, Target::Chat(hit), label);
    rect.right()
}

/// What the amber banner says now, if anything (`model::chat::cards`).
fn banner_words(at: &Place) -> Option<Said> {
    let (session, machine) = (at.session(), at.machine());
    banner_of(at.chat, &Here { session: &session, machine: &machine, owner: at.w.chat_owner(at.key) })
}

fn banner_set(c: &Canvas, z: Sizes) -> Set {
    let plain = Type { face: Face::Ui, size: z.px(12.5), colour: c.ui().warning };
    Set::one(plain)
}

/// How tall the banner is with its margin (0 for none).
pub(super) fn banner_height(c: &mut Canvas, at: &Place, width: f32) -> f32 {
    let z = Sizes::of(c.look);
    let Some(text) = banner_words(at) else { return 0.0 };
    let laid = runs::lay(c, &runs::runs(c.look, &words::plain(text)), &banner_set(c, z), width - z.px(48.0));
    laid.count() as f32 * z.px(18.0) + z.px(18.0) + z.px(8.0)
}

/// Draw the banner in `area` (its margin included).
pub(super) fn banner(c: &mut Canvas, at: &Place, area: Rect) {
    let z = Sizes::of(c.look);
    let Some(text) = banner_words(at) else { return };
    let laid = runs::lay(c, &runs::runs(c.look, &words::plain(text)), &banner_set(c, z), area.w - z.px(48.0));
    let card = Rect::new(area.x + z.px(12.0), area.y, area.w - z.px(24.0), area.h - z.px(8.0));
    c.s.rect(card, c.ui().warning.with_alpha(0.10), z.px(12.0));
    runs::draw(c, &laid, (card.x + z.px(12.0), card.y + z.px(9.0)), z.px(18.0), Align::Left);
}

/// The mark before a line between messages, in `rect` (a square).
pub(super) fn mark(c: &mut Canvas, mark: Mark, rect: Rect, colour: Rgba) {
    match mark {
        Mark::None => {}
        Mark::Lock => {
            let body = Rect::new(rect.x, rect.y + rect.h * 0.45, rect.w, rect.h * 0.55);
            c.s.rect(body, colour, rect.w * 0.15);
            let shackle = Rect::new(rect.x + rect.w * 0.2, rect.y, rect.w * 0.6, rect.h * 0.7);
            c.s.boxed(shackle, Rgba::default(), colour, rect.w * 0.14, rect.w * 0.3);
        }
        Mark::Dots => {
            for i in 0..3 {
                c.s.dot(rect.x + rect.w * (0.17 + 0.33 * i as f32), rect.y + rect.h / 2.0, rect.w * 0.22, colour);
            }
        }
    }
}
