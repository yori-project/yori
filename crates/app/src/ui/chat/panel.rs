//! An open or expanded chat panel, or its people: its header ("Chat · api", who and how many, the
//! expand and collapse buttons), then the chat (the people strip, the list
//! and its cards, the banner, the composer) or people and devices. An
//! expanded panel's column is at most [`super::COLUMN`] wide, centred.

use super::super::canvas::{Canvas, Type};
use super::super::scene::Target;
use super::super::text::Face;
use super::icons::{self, Icon};
use super::{COLUMN, Sizes, cards, composer, list, people};
use crate::language::messages::{chat as says, words};
use crate::language::{Said, Theirs};
use crate::model::chat::panel::{Hit, Panel, View};
use crate::model::chat::people::Person;
use crate::model::chat::{Chat, ChatKey};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;

/// What a panel draws, and where.
pub(super) struct Place<'a> {
    pub w: &'a Workspace,
    pub key: &'a ChatKey,
    pub chat: &'a Chat,
    pub panel: Panel,
    pub rect: Rect,
}

impl Place<'_> {
    /// The session's name, as listed.
    pub fn session(&self) -> String {
        self.w.chat_session_name(self.key)
    }

    /// The session's machine's name.
    pub fn machine(&self) -> String {
        self.w.chat_machine_name(self.key)
    }

    /// The chat's people, as the model groups them.
    pub fn people(&self) -> Vec<Person> {
        self.w.chat_people(self.key, now_ms())
    }
}

/// Now, by this machine's clock, in ms since 1970: which day is today.
pub(super) fn now_ms() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// Draw an open (or `expanded`) panel.
pub(super) fn draw(c: &mut Canvas, at: &Place, expanded: bool) {
    let z = Sizes::of(c.look);
    let people = at.people();
    let header_h = header(c, at, &people, expanded, z);
    let below = Rect::new(at.rect.x, at.rect.y + header_h, at.rect.w, (at.rect.h - header_h).max(0.0));
    let column = if expanded { centred(below, z.px(COLUMN)) } else { below };
    match at.panel.view {
        View::Chat => chat_view(c, at, &people, column, expanded),
        View::People => people::draw(c, at, &people, column),
    }
}

/// `rect` narrowed to at most `most` wide, centred.
fn centred(rect: Rect, most: f32) -> Rect {
    let w = rect.w.min(most);
    Rect::new(rect.x + (rect.w - w) / 2.0, rect.y, w, rect.h)
}

/// The header: its title and subtitle, and the expand and collapse
/// buttons. How tall it is.
fn header(c: &mut Canvas, at: &Place, people: &[Person], expanded: bool, z: Sizes) -> f32 {
    let ui = c.ui();
    let r = at.rect;
    let (top, left, right) = (z.px(14.0), z.px(16.0), z.px(12.0));
    let button = z.px(30.0);
    let buttons_w = 2.0 * button + z.px(6.0);
    let text_w = (r.w - left - right - buttons_w - z.px(10.0)).max(0.0);
    let title = Type { face: Face::UiSemibold, size: z.px(15.0), colour: ui.text };
    let (title_h, sub_h) = (z.px(20.0), z.px(16.0));
    let title_words = c.look.show(words::joined(Command::Chat.title(), Theirs::name(at.session())));
    c.fitted_shown(Rect::new(r.x + left, r.y + top, text_w, title_h), title, title_words);
    let devices: usize = people.iter().map(|p| p.devices.len()).sum();
    let beside = match at.panel.view {
        View::Chat => says::encrypted(),
        View::People => says::devices(devices as u64),
    };
    let sub = c.look.show(words::joined(says::people(people.len() as u64), beside));
    let sub_set = Type { face: Face::Ui, size: z.px(12.0), colour: ui.label };
    c.fitted_shown(Rect::new(r.x + left, r.y + top + title_h + z.px(2.0), text_w, sub_h), sub_set, sub);
    let y = r.y + top + (title_h + sub_h + z.px(2.0) - button) / 2.0;
    let x = r.right() - right - buttons_w;
    let (expand_icon, expand_label) = if expanded {
        (Icon::Shrink, says::beside_panes().into())
    } else {
        (Icon::Expand, Command::ExpandChat.title())
    };
    round_button(c, Rect::new(x, y, button, button), expand_icon, Hit::Expand, expand_label);
    round_button(
        c,
        Rect::new(x + button + z.px(6.0), y, button, button),
        Icon::Collapse,
        Hit::Collapse,
        Command::CollapseChat.title(),
    );
    top + title_h + z.px(2.0) + sub_h + z.px(10.0)
}

/// A 30 px round button with an icon, its hit and its label.
pub(super) fn round_button(c: &mut Canvas, rect: Rect, icon: Icon, hit: Hit, label: impl Into<Said>) {
    let ui = c.ui();
    let hovered = c.look.hover.as_ref() == Some(&Target::Chat(hit));
    let fill = if hovered { ui.button_border } else { ui.selected };
    c.s.rect(rect, fill, rect.w / 2.0);
    let side = rect.w / 2.0;
    icons::draw(
        c.s,
        icon,
        Rect::new(rect.x + (rect.w - side) / 2.0, rect.y + (rect.h - side) / 2.0, side, side),
        ui.muted,
    );
    c.s.hit_area(rect, Target::Chat(hit), c.look.show(label));
}

/// The chat view: the people strip, the list with its cards, the banner,
/// the composer.
fn chat_view(c: &mut Canvas, at: &Place, people: &[Person], area: Rect, expanded: bool) {
    let z = Sizes::of(c.look);
    let strip_h = people_strip(c, people, area, z);
    let composer_h = composer::height(c, at, area.w);
    let banner_h = cards::banner_height(c, at, area.w);
    let list_top = area.y + strip_h;
    let list_bottom = area.bottom() - composer_h - banner_h;
    let list_rect = Rect::new(area.x, list_top, area.w, (list_bottom - list_top).max(0.0));
    list::draw(c, at, people, list_rect, expanded);
    cards::banner(c, at, Rect::new(area.x, list_bottom, area.w, banner_h));
    composer::draw(c, at, Rect::new(area.x, list_bottom + banner_h, area.w, composer_h));
}

/// The people strip: their avatars, "you, kai, sam", "5 devices ›". How
/// tall it is with its margin.
fn people_strip(c: &mut Canvas, people: &[Person], area: Rect, z: Sizes) -> f32 {
    if people.is_empty() {
        return z.px(4.0);
    }
    let ui = c.ui();
    let card = Rect::new(area.x + z.px(12.0), area.y, area.w - z.px(24.0), z.px(44.0));
    let hit = Target::Chat(Hit::People);
    let fill = if c.look.hover.as_ref() == Some(&hit) { ui.selected } else { ui.dialog };
    c.s.rect(card, fill, z.px(12.0));
    let avatar = z.px(24.0);
    let mut x = card.x + z.px(12.0);
    for (i, p) in people.iter().take(3).enumerate() {
        if i > 0 {
            x -= z.px(6.0);
        }
        let ring = Rect::new(
            x - z.px(2.0),
            card.y + (card.h - avatar) / 2.0 - z.px(2.0),
            avatar + z.px(4.0),
            avatar + z.px(4.0),
        );
        c.s.rect(ring, ui.window, ring.w / 2.0);
        self::avatar(
            c,
            &p.initials,
            p.colour,
            Rect::new(x, card.y + (card.h - avatar) / 2.0, avatar, avatar),
            z.px(9.0),
        );
        x += avatar;
    }
    let devices: usize = people.iter().map(|p| p.devices.len()).sum();
    let right = c.look.show(says::see_devices(says::devices(devices as u64)));
    let right_set = Type { face: Face::Ui, size: z.px(12.0), colour: ui.label };
    let right_w = c.measure(right_set, right.text());
    c.text(Rect::new(card.right() - z.px(12.0) - right_w, card.y, right_w, card.h), right_set, right);
    let names = Said::list(people.iter().map(Person::called)).map(|names| c.look.show(names));
    let names_set = Type { face: Face::Ui, size: z.px(12.5), colour: ui.secondary };
    let names_x = x + z.px(10.0);
    let room = (card.right() - z.px(24.0) - right_w - names_x).max(0.0);
    if let Some(names) = names {
        c.fitted_shown(Rect::new(names_x, card.y, room, card.h), names_set, names);
    }
    c.s.hit_area(card, hit, c.look.show(says::people_and_devices()));
    card.h + z.px(6.0)
}

/// An avatar: a disc in member colour `colour` with `initials`.
pub(super) fn avatar(c: &mut Canvas, initials: &str, colour: usize, rect: Rect, size: f32) {
    let colour = c.look.theme.members[colour.min(crate::model::presence::COLOURS - 1)];
    c.s.rect(rect, colour.colour, rect.w / 2.0);
    let set = Type { face: Face::UiSemibold, size, colour: colour.text };
    let w = c.measure(set, initials);
    c.text(
        Rect::new((rect.x + (rect.w - w) / 2.0).round(), rect.y, w, rect.h),
        set,
        c.look.show(Theirs::initials(initials)),
    );
}
