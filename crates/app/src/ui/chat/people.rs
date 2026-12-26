//! People and devices: "PEOPLE AND DEVICES" and
//! "‹ back to the chat", then one card of each person (their avatar, name
//! and role) and their devices (a dot, its name, its fingerprint, and what
//! it is now, or Add), and the note on who can read the chat; the banner
//! and the composer stay at the foot.

use super::super::canvas::{Canvas, Type};
use super::super::scene::Target;
use super::super::text::Face;
use super::panel::{Place, avatar};
use super::runs::{self, Align, Set};
use super::{Sizes, cards, composer};
use crate::language::Theirs;
use crate::language::messages::chat as says;
use crate::model::chat::ChatKey;
use crate::model::chat::cards::Button;
use crate::model::chat::panel::Hit;
use crate::model::chat::people::{Device, Dot, Now, Person};
use crate::model::chat::words;
use crate::model::layout::Rect;
use crate::model::role_words::role_word;

/// Draw people and devices in `area`, the banner and composer at its foot.
pub(super) fn draw(c: &mut Canvas, at: &Place, people: &[Person], area: Rect) {
    let z = Sizes::of(c.look);
    let ui = c.ui();
    let composer_h = composer::height(c, at, area.w);
    let banner_h = cards::banner_height(c, at, area.w);
    let bottom = area.bottom() - composer_h - banner_h;
    let x = area.x + z.px(14.0);
    let w = area.w - z.px(28.0);
    let label = Type { face: Face::UiSemibold, size: z.px(11.0), colour: ui.label };
    let row = Rect::new(x, area.y + z.px(4.0), w, z.px(18.0));
    c.s.items.push(super::super::scene::Item::Text {
        x: row.x,
        baseline: super::super::scene::baseline(c.fonts, label.face, label.size, row.y, row.h),
        face: label.face,
        size: label.size,
        spacing: z.px(0.8),
        colour: label.colour,
        text: c.look.show(says::people_and_devices()).to_uppercase(),
    });
    let back = Type { face: Face::Ui, size: z.px(12.0), colour: ui.label };
    let back_words = c.look.show(says::back());
    let back_w = c.measure(back, back_words.text());
    let back_rect = Rect::new(row.right() - back_w, row.y, back_w, row.h);
    c.text(back_rect, back, back_words);
    c.s.hit_area(back_rect, Target::Chat(Hit::Back), c.look.show(says::back_label()));
    let mut y = row.bottom() + z.px(6.0);
    let card_h: f32 = people.iter().map(|p| person_height(p, z)).sum::<f32>() + z.px(8.0);
    c.s.items.push(super::super::scene::Item::Clip(Some(Rect::new(area.x, y, area.w, (bottom - y).max(0.0)))));
    c.s.rect(Rect::new(x, y, w, card_h), ui.dialog, z.px(14.0));
    y += z.px(4.0);
    for p in people {
        draw_person(c, (at.key, p), Rect::new(x + z.px(12.0), y, w - z.px(24.0), person_height(p, z)), z);
        y += person_height(p, z);
    }
    y += z.px(4.0) + z.px(12.0);
    let set = Type { face: Face::Ui, size: z.px(12.0), colour: ui.label };
    let laid = runs::lay(c, &runs::runs(c.look, &words::plain(says::who_reads())), &Set::one(set), w);
    runs::draw(c, &laid, (x, y), z.px(18.0), Align::Left);
    c.s.items.push(super::super::scene::Item::Clip(None));
    cards::banner(c, at, Rect::new(area.x, bottom, area.w, banner_h));
    composer::draw(c, at, Rect::new(area.x, bottom + banner_h, area.w, composer_h));
}

fn person_height(p: &Person, z: Sizes) -> f32 {
    z.px(12.0) + z.px(34.0) + p.devices.len() as f32 * z.px(30.0)
}

/// One person's card: their avatar (opening their person card), name and
/// role, then their devices.
fn draw_person(c: &mut Canvas, (chat, p): (&ChatKey, &Person), r: Rect, z: Sizes) {
    let ui = c.ui();
    let top = r.y + z.px(6.0);
    let side = z.px(26.0);
    let disc = Rect::new(r.x, top + (z.px(34.0) - side) / 2.0, side, side);
    avatar(c, &p.initials, p.colour, disc, z.px(10.0));
    let of = crate::model::person_card::Place::ChatPerson { chat: chat.clone(), key: p.key };
    c.s.hit_area(disc, Target::Person(of), c.look.show(p.called()));
    let name = Type { face: Face::UiSemibold, size: z.px(13.5), colour: ui.text };
    let nx = r.x + side + z.px(10.0);
    let end = c.fitted_shown(Rect::new(nx, top, r.w * 0.6, z.px(34.0)), name, c.look.show(p.called()));
    let role = Type { face: Face::Ui, size: z.px(12.0), colour: ui.label };
    c.text(
        Rect::new(end + z.px(10.0), top, 0.0, z.px(34.0)),
        role,
        c.look.show(p.role.map_or_else(says::no_role_now, role_word)),
    );
    let mut y = top + z.px(34.0);
    for d in &p.devices {
        draw_device(c, d, Rect::new(r.x + z.px(36.0), y, r.w - z.px(36.0), z.px(30.0)), z);
        y += z.px(30.0);
    }
}

fn draw_device(c: &mut Canvas, d: &Device, r: Rect, z: Sizes) {
    let ui = c.ui();
    let dot = match d.dot {
        Dot::Here => ui.running,
        Dot::Away => ui.label,
        Dot::Waiting => ui.accent,
    };
    c.s.dot(r.x + z.px(3.0), r.y + r.h / 2.0, z.px(6.0), dot);
    let name = Type { face: Face::Ui, size: z.px(12.5), colour: ui.secondary };
    let mono = Type { face: Face::Mono, size: z.px(11.0), colour: ui.label };
    let note = Type { face: Face::Ui, size: z.px(11.5), colour: ui.label };
    let right_w = match &d.now {
        Now::Add { asking } => {
            let label = if *asking { says::adding() } else { says::add() };
            let shown = c.look.show(label.clone());
            let w = c.measure(Type { face: Face::UiSemibold, size: z.px(12.0), ..note }, shown.text()) + z.px(24.0);
            let at_x = r.right() - w;
            let button = Button { label, hit: Hit::Add(d.key), primary: true };
            cards::pill(c, Rect::new(at_x, r.y + (r.h - z.px(24.0)) / 2.0, 0.0, z.px(24.0)), &button, z);
            w
        }
        _ => {
            let right = words::device_now(&d.now, super::panel::now_ms()).map(|now| c.look.show(now));
            right.map_or(0.0, |right| {
                let w = c.measure(note, right.text());
                c.text(Rect::new(r.right() - w, r.y, w, r.h), note, right);
                w
            })
        }
    };
    let x = r.x + z.px(14.0);
    let called = words::name_of(&d.name);
    let room = (r.right() - right_w - z.px(8.0) - x).max(0.0);
    let short = c.look.show(Theirs::id(d.name.fingerprint.short()));
    let short_w = c.measure(mono, short.text());
    let end = match &called {
        Some(n) => {
            c.fitted_shown(
                Rect::new(x, r.y, (room - short_w - z.px(8.0)).max(0.0), r.h),
                name,
                c.look.show(Theirs::name(n)),
            ) + z.px(8.0)
        }
        None => x,
    };
    c.fitted_shown(Rect::new(end, r.y, (r.x + room + z.px(14.0) - end).max(0.0), r.h), mono, short);
}
