//! The driver's card (the hand-off board's), when someone asks to drive a
//! terminal this person drives. It takes no key from the program: its buttons
//! are clicked.

use super::item::Item;
use super::target::Target;
use super::{Look, Scene, baseline, over};
use crate::language::messages::{panes, words};
use crate::language::{Said, Shown, Theirs};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::{PaneId, Rect};
use crate::model::pane::{self, Pane};
use crate::model::person_card::Place;
use crate::model::presence::Avatar;
use crate::model::sidebar::address;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::text::{Face, Fonts};
use yori_client::Member;

const WIDTH: f32 = 280.0;
/// Its height with neither of the lines it doesn't always have.
const HEIGHT: f32 = 136.0;
const PAD: f32 = 16.0;
const AVATAR: f32 = 28.0;
const BUTTON: f32 = 36.0;
/// A small line's height.
const LINE: f32 = 18.0;
/// Between the card's rows.
const ROW_GAP: f32 = 12.0;

/// Who asks to drive a pane, and where that is said.
pub(super) struct Ask<'a> {
    /// The pane.
    pub(super) pane: &'a Pane,
    /// What the card is over, at its bottom right.
    pub(super) over: Rect,
    /// What its terminal is called, where the card isn't over it.
    pub(super) terminal: Option<Said>,
}

/// The card: the first asker's avatar, "kai asks to drive" with their
/// fingerprint's ends, the terminal where the card isn't over it, "and 2
/// others" when more ask, "Hand over" and "Not now", and "⌘Y hands over from
/// the keyboard". 280 px wide, or what it is over less 16 px.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, ask: &Ask) {
    let askers = ask.pane.askers();
    let Some((first, others)) = askers.split_first() else { return };
    let lines = usize::from(ask.terminal.is_some()) + usize::from(!others.is_empty());
    let (width, height) = ((ask.over.w - 16.0).clamp(0.0, WIDTH), HEIGHT + LINE * lines as f32);
    let card = Rect::new(ask.over.right() - 8.0 - width, ask.over.bottom() - 8.0 - height, width, height);
    let ui = &c.look.theme.ui;
    c.s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 12.0);
    c.s.unnamed_area(card, Target::DriverCard);
    let inside = Rect { x: card.x + PAD, y: card.y + PAD, w: card.w - 2.0 * PAD, h: card.h - 2.0 * PAD };
    let asker = crate::model::panebar::asker(w, ask.pane);
    let avatar = asker.as_ref().map(|a| avatar(c.s, c.look, c.fonts, a, (inside.x, inside.y)));
    who_asks(c, first, inside);
    let mut y = inside.y + AVATAR + ROW_GAP;
    if let Some(terminal) = &ask.terminal {
        small_line(c, c.look.languages.show(terminal), Rect { y: y - 6.0, h: LINE, ..inside });
        y += LINE;
    }
    if !others.is_empty() {
        other_askers(c, others, Rect { y: y - 6.0, h: LINE, ..inside });
        y += LINE;
    }
    let keys = w.keymap.label(Command::HandOver);
    buttons(c, ask.pane.id, keys.clone(), Rect { y, h: BUTTON, ..inside });
    // The asker's card, over the card's own.
    if let (Some(a), Some(at)) = (&asker, avatar)
        && let Some(key) = a.key
    {
        c.s.hit_area(at, Target::Person(Place::Asker { pane: ask.pane.id, key }), c.look.show(a.tooltip()));
    }
    if let Some(keys) = keys {
        let hint = c.look.show(panes::hands_over(Theirs::keys(keys)));
        small_line(c, hint, Rect { y: y + BUTTON + ROW_GAP - 4.0, h: 16.0, ..inside });
    }
}

/// What `pane`'s terminal is called: its address, then what its bar says.
pub(super) fn called(w: &Workspace, pane: &Pane) -> Said {
    let title = pane.shown_title();
    let sessions = w.machines.get(&pane.machine).map(|m| m.sessions.as_slice()).unwrap_or_default();
    let mut terminals = sessions.iter().flat_map(|s| s.terminals.iter().map(move |t| (s, t)));
    match terminals.find(|(_, t)| Some(&t.id) == pane.terminal.as_ref()) {
        Some((session, terminal)) => words::joined(Theirs::address(address(session, terminal)), title).into(),
        None => title,
    }
}

/// "kai asks to drive", the name told apart by its fingerprint's ends.
fn who_asks(c: &mut Canvas, first: &Member, inside: Rect) {
    let (base, small) = (c.look.ui_size, small(c.look));
    let x = inside.x + AVATAR + 10.0;
    let room = (inside.right() - x).max(0.0);
    let line = baseline(c.fonts, Face::Ui, base, inside.y, AVATAR);
    let asks = c.look.show(panes::asks_line(pane::called(Some(&first.name))));
    with_name(c, asks, (x, line, room), Type { face: Face::Ui, size: base, colour: c.look.theme.ui.text });
    if let Some(fingerprint) = first.fingerprint {
        let ends = fingerprint.short();
        let width = c.fonts.measure(Face::Ui, small, &ends);
        c.s.items.push(Item::Text {
            x: inside.right() - width,
            baseline: line - base - 1.0,
            face: Face::Ui,
            size: small,
            spacing: 0.0,
            colour: c.look.theme.ui.label,
            text: if width <= room { c.look.show(Theirs::id(ends)) } else { Shown::default() },
        });
    }
}

/// "and 2 others", its label their names.
fn other_askers(c: &mut Canvas, others: &[&Member], line: Rect) {
    small_line(c, c.look.show(panes::others(others.len() as u64)), line);
    let names = Said::list(others.iter().map(|m| pane::called(Some(&m.name))));
    let names = names.map_or_else(Shown::default, |names| c.look.show(names));
    c.s.hit_area(line, Target::DriverCard, names);
}

/// "Hand over" (the accent) and "Not now", side by side in `row`.
fn buttons(c: &mut Canvas, pane: PaneId, keys: Option<String>, row: Rect) {
    let ui = &c.look.theme.ui;
    let width = ((row.w - 8.0) / 2.0).max(0.0);
    let give = Rect { w: width, ..row };
    let not_now = Rect { x: give.right() + 8.0, w: width, ..row };
    let is_hovered = |target: Target| c.look.hover.as_ref() == Some(&target);
    let fill = match is_hovered(Target::HandOver(pane)) {
        true => over(ui.text_on_accent.with_alpha(0.12), ui.accent),
        false => ui.accent,
    };
    c.s.rect(give, fill, 8.0);
    let fill = if is_hovered(Target::NotNow(pane)) { ui.selected } else { Rgba::default() };
    c.s.boxed(not_now, fill, ui.dialog_border, 1.0, 8.0);
    let title = Command::HandOver.title();
    label(c, c.look.languages.show(&title), give, (Face::UiSemibold, ui.text_on_accent));
    label(c, c.look.show(panes::not_now()), not_now, (Face::Ui, ui.text));
    c.s.hit_area(give, Target::HandOver(pane), c.look.show(with_keys(title, keys)));
    c.s.hit_area(not_now, Target::NotNow(pane), c.look.show(panes::not_now()));
}

/// `words` in the middle of the button `at`.
fn label(c: &mut Canvas, words: Shown, at: Rect, (face, colour): (Face, Rgba)) {
    let size = c.look.ui_size;
    let width = c.fonts.measure(face, size, words.text()).min(at.w);
    c.s.items.push(Item::Text {
        x: (at.x + (at.w - width) / 2.0).round(),
        baseline: baseline(c.fonts, face, size, at.y, at.h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: c.fonts.fit_shown(face, size, words, at.w),
    });
}

/// `words`, small and muted, cut to `line`.
fn small_line(c: &mut Canvas, words: Shown, line: Rect) {
    let size = small(c.look);
    c.s.items.push(Item::Text {
        x: line.x,
        baseline: baseline(c.fonts, Face::Ui, size, line.y, line.h),
        face: Face::Ui,
        size,
        spacing: 0.0,
        colour: c.look.theme.ui.muted,
        text: c.fonts.fit_shown(Face::Ui, size, words, line.w),
    });
}

fn small(look: &Look) -> f32 {
    look.ui_size * 12.0 / 13.0
}

/// `words`, which name someone, in one line from `x` on `baseline`, cut to
/// `room`: the name heavier than the rest, wherever the language puts it.
fn with_name(c: &mut Canvas, words: Shown, (x, baseline, room): (f32, f32, f32), set: Type) {
    let whole = words.text();
    let name = words.first_value().unwrap_or(0..0);
    let parts = [0..name.start, name.clone(), name.end..whole.len()].map(|part| whole[part].to_string());
    let (mut x, end) = (x, x + room);
    let Type { size, colour, .. } = set;
    for (part, face) in words.split(parts.into()).into_iter().zip([set.face, Face::UiSemibold, set.face]) {
        let text = c.fonts.fit_shown(face, size, part, (end - x).max(0.0));
        let width = c.fonts.measure(face, size, text.text());
        c.s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text });
        x += width;
    }
}

/// The asker's avatar, in their colour, with its top left at `at`: where it is.
fn avatar(s: &mut Scene, look: &Look, fonts: &mut Fonts, a: &Avatar, at: (f32, f32)) -> Rect {
    let theme = look.theme;
    let m = theme.members[a.colour.min(theme.members.len() - 1)];
    let c = Rect::new(at.0, at.1, AVATAR, AVATAR);
    s.rect(c, m.colour, AVATAR / 2.0);
    let size = small(look);
    let lw = fonts.measure(Face::UiSemibold, size, &a.initials);
    s.items.push(Item::Text {
        x: (c.x + (AVATAR - lw) / 2.0).round(),
        baseline: baseline(fonts, Face::UiSemibold, size, c.y, c.h),
        face: Face::UiSemibold,
        size,
        spacing: 0.0,
        colour: theme.initials(a.colour),
        text: look.show(Theirs::initials(&a.initials)),
    });
    c
}
