//! Who is in a pane: the people here as avatars, who
//! drives on a pill with its action as a button in it, and a
//! shared pane's ring.

use super::{Drawing, GAP, PILL, PILL_PAD, pill_fill, text};
use crate::language::{Languages, Shown, Theirs};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::pane::{DriveAction, Offer, Remark};
use crate::model::panebar::{Bar, Piece, Ring};
use crate::model::person_card::Place;
use crate::model::theme::Rgba;
use crate::ui::keep_end::fit_keeping_end;
use crate::ui::scene::{Look, Scene, Target, baseline, over};
use crate::ui::text::{Face, Fonts};

/// A person's avatar, and how far each overlaps the one before.
const MEMBER: f32 = 22.0;
const OVERLAP: f32 = 6.0;
/// The ring that sets an avatar off from the one it overlaps.
const MEMBER_RING: f32 = 2.0;
/// How strong an avatar is drawn while that person looks elsewhere (the
/// board's 70%).
const AWAY: f32 = 0.7;
/// The dot before who drives, and the gap after it.
const DRIVER_DOT: f32 = 7.0;
const DRIVER_DOT_GAP: f32 = 6.0;
/// The action's button inside the driver's pill: its height, padding
/// either side, the gap before it and its inset from the pill's end.
const ACTION: f32 = 20.0;
const ACTION_PAD: f32 = 9.0;
const ACTION_GAP: f32 = 6.0;
const ACTION_INSET: f32 = 3.0;

/// The avatars' width, their gap included (0 for nobody).
pub(super) fn members_width(measure: &mut impl FnMut(&str) -> f32, bar: &Bar) -> f32 {
    let n = bar.drawn().len();
    if n == 0 {
        return 0.0;
    }
    let more = if bar.more() > 0 { 4.0 + measure(&format!("+{}", bar.more())) } else { 0.0 };
    MEMBER + (MEMBER - OVERLAP) * (n as f32 - 1.0) + more + GAP
}

/// The people here, in their dulled colours, at full strength while they
/// look here and 70% otherwise, you last; past three, "+N". From `right`
/// leftwards: where they end.
pub(super) fn members(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, right: f32) -> f32 {
    let drawn = d.bar.drawn();
    if !d.shows(Piece::Members) || drawn.is_empty() {
        return right;
    }
    let (theme, ui, size, mid) = (d.look.theme, d.ui(), d.size(), d.mid());
    let mut right = right;
    if d.bar.more() > 0 {
        let more = format!("+{}", d.bar.more());
        let mw = fonts.measure(Face::Ui, size, &more);
        let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
        text(s, right - mw, y, Face::Ui, size, ui.pane_bar_text, d.look.show(Theirs::number(more)));
        s.hit_area(
            Rect::new(right - mw - 2.0, d.at.y, mw + 4.0, d.at.h),
            Target::Person(Place::PaneBarMore { pane: d.pane }),
            d.look.show(d.bar.more_tooltip()),
        );
        right -= mw + 4.0;
    }
    let start = right - MEMBER - (MEMBER - OVERLAP) * (drawn.len() as f32 - 1.0);
    let mut x = start;
    for a in drawn {
        let colour = theme.members[a.colour.min(theme.members.len() - 1)];
        let alpha = if a.looking { 1.0 } else { AWAY };
        let c = Rect::new(x, mid - MEMBER / 2.0, MEMBER, MEMBER);
        s.boxed(c, over(colour.dulled.with_alpha(alpha), ui.pane), ui.pane, MEMBER_RING, MEMBER / 2.0);
        let tiny = d.look.ui_size * if a.initials.chars().count() > 1 { 9.0 } else { 10.0 } / 13.0;
        let lw = fonts.measure(Face::UiSemibold, tiny, &a.initials);
        let b = baseline(fonts, Face::UiSemibold, tiny, c.y, c.h);
        let letters = over(theme.initials(a.colour).with_alpha(alpha), ui.pane);
        text(
            s,
            (c.x + (MEMBER - lw) / 2.0).round(),
            b,
            Face::UiSemibold,
            tiny,
            letters,
            d.look.show(Theirs::initials(&a.initials)),
        );
        if let Some(key) = a.key {
            s.hit_area(c, Target::Person(Place::PaneBar { pane: d.pane, key }), d.look.show(a.tooltip()));
        }
        x += MEMBER - OVERLAP;
    }
    start - GAP
}

#[derive(Default)]
pub(super) struct DriverWidths {
    pub full: f32,
    pub minimum: f32,
}

/// Even the shortest pill must fit the dot, an ellipsis and the whole action.
pub(super) fn driver_widths(measure: &mut impl FnMut(&str) -> f32, look: &Look, bar: &Bar) -> DriverWidths {
    let Some(driver) = &bar.driver else { return DriverWidths::default() };
    let words = measure(look.languages.show(&driver.beside_button()).text());
    let action = driver.offer.as_ref().map(|offer| measure(action_label(look, offer).text()));
    DriverWidths { full: pill_width(words, action), minimum: pill_width(words.min(measure("…")), action) }
}

/// Who drives (it never drops; shortened only when nothing else is
/// left, its action never cut), on a pill ending at `right`.
pub(super) fn driver(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, right: f32) {
    let least = d.at.x + super::PAD.0 + super::PROGRAM + GAP + super::DOT + super::DOT_GAP + 11.0 + GAP;
    driver_in(s, fonts, d, right, least);
}

pub(super) fn driver_in(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, right: f32, least: f32) {
    let Some(driver) = &d.bar.driver else { return };
    let (look, size) = (d.look, d.size());
    let button = driver.offer.as_ref().map(|offer| {
        let label = action_label(look, offer);
        let width = fonts.measure(Face::Ui, size, label.text());
        Button { action: offer.action, label, width }
    });
    let action_w = button.as_ref().map(|b| b.width);
    let room = (right - least - pill_width(0.0, action_w)).max(0.0);
    let short = driver.beside_button_short().map(|short| look.languages.show(&short));
    let words = fit_keeping_end(fonts, (Face::Ui, size), look.languages.show(&driver.beside_button()), short, room);
    let pill = d.pill(0.0, pill_width(fonts.measure(Face::Ui, size, words.text()), action_w));
    let pill = Rect::new(right - pill.w, pill.y, pill.w, pill.h);
    if pill.x < d.at.x {
        return;
    }
    s.bar_words.push((d.pane, drawn_words(look.languages, &words, driver)));
    let ui = d.ui();
    s.rect(pill, pill_fill(ui, false), PILL / 2.0);
    // In their dulled colour; the needs-you colour while
    // keys typed go nowhere, the words too.
    let theme = look.theme;
    let dot = d.bar.driver_colour.map(|i| theme.members[i.min(theme.members.len() - 1)].dulled);
    let dot = if d.bar.needs_you { ui.needs_you } else { dot.unwrap_or(ui.bar_driver) };
    s.dot(pill.x + PILL_PAD + DRIVER_DOT / 2.0, d.mid(), DRIVER_DOT, dot);
    let colour = if d.bar.needs_you { ui.needs_you_text } else { ui.secondary };
    let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
    text(s, pill.x + PILL_PAD + DRIVER_DOT + DRIVER_DOT_GAP, y, Face::Ui, size, colour, words);
    if let Some(button) = button {
        action_button(s, fonts, d, pill, button);
    }
}

/// The driver's action as a button.
struct Button {
    action: DriveAction,
    label: Shown,
    width: f32,
}

/// What `offer`'s button says: "Take".
fn action_label(look: &Look, offer: &Offer) -> Shown {
    look.languages.show(&offer.action.word()).capitalised()
}

/// What the pill says, for `state`: `words` as fitted, which end in the
/// action's keys where it says them, then the action.
fn drawn_words(languages: &Languages, words: &Shown, driver: &Remark) -> String {
    let Some(offer) = &driver.offer else { return words.text().to_string() };
    let gap = if offer.keys.is_some() { " " } else { " · " };
    format!("{}{gap}{}", words.text(), languages.show(&offer.action.word()).text())
}

/// The driver's action ("Ask", "Take" and the rest) as a small solid button
/// at the end of `pill`.
fn action_button(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, pill: Rect, button: Button) {
    let ui = d.ui();
    let width = button.width + 2.0 * ACTION_PAD;
    let at = Rect::new(pill.right() - ACTION_INSET - width, d.mid() - ACTION / 2.0, width, ACTION);
    let target = Target::DriveLink(d.pane);
    let fill = if d.hovered(&target) { ui.secondary } else { ui.text };
    s.rect(at, fill, ACTION / 2.0);
    let size = d.size();
    let y = baseline(fonts, Face::UiSemibold, size, at.y, at.h);
    text(s, at.x + ACTION_PAD, y, Face::UiSemibold, size, ui.pane, button.label);
    s.hit_area(at, target, d.named(Command::TakeOrHandBack, button.action.name()));
}

/// The pill's width for words `words` wide and an action `action` wide.
fn pill_width(words: f32, action: Option<f32>) -> f32 {
    let lead = PILL_PAD + DRIVER_DOT + DRIVER_DOT_GAP + words;
    match action {
        Some(aw) => lead + ACTION_GAP + aw + 2.0 * ACTION_PAD + ACTION_INSET,
        None => lead + PILL_PAD,
    }
}

/// A shared pane's ring (the hand-off board's 2 px inset ring): in the
/// colour of whoever else drives it at 33%, the accent at 40% while you
/// drive it; none when only you are here.
pub(super) fn ring(s: &mut Scene, look: &Look, bar: &Bar, rect: Rect) {
    let theme = look.theme;
    let ring: Rgba = match bar.ring {
        Some(Ring::Driver(i)) => theme.members[i.min(theme.members.len() - 1)].colour.with_alpha(0.33),
        Some(Ring::You) => theme.ui.accent.with_alpha(0.4),
        None => return,
    };
    let inside = Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w - 2.0, rect.h - 2.0);
    s.boxed(inside, Rgba::default(), ring, 2.0, (theme.pane.radius - 1.0).max(0.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::messages::panes;

    #[test]
    fn what_the_pill_says_has_the_keys_once_beside_their_action() {
        let languages = Languages::default();
        let drawn = |driver: &Remark| drawn_words(&languages, &languages.show(&driver.beside_button()), driver);
        let mut driver = Remark::offering(panes::drives(Theirs::name("mia")), DriveAction::Take);
        assert_eq!(drawn(&driver), "mia drives · take");
        driver.offer = Some(Offer { action: DriveAction::Take, keys: Some(Theirs::keys("⌘J")) });
        assert_eq!(drawn(&driver), "mia drives · ⌘J take");
    }
}
