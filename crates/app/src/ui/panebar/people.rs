//! Who is in a pane: the people here as avatars, who
//! drives on a pill with its action as a button in it, and a
//! shared pane's ring.

use super::{Drawing, GAP, PILL, PILL_PAD, fit_keeping_action, pill_fill, text};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::panebar::{Bar, Piece, Ring};
use crate::model::person_card::Place;
use crate::model::theme::Rgba;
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
        text(s, right - mw, y, Face::Ui, size, ui.pane_bar_text, more);
        s.hit_area(
            Rect::new(right - mw - 2.0, d.at.y, mw + 4.0, d.at.h),
            Target::Person(Place::PaneBarMore { pane: d.pane }),
            d.bar.more_tooltip(),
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
        text(s, (c.x + (MEMBER - lw) / 2.0).round(), b, Face::UiSemibold, tiny, letters, a.initials.clone());
        if let Some(key) = a.key {
            s.hit_area(c, Target::Person(Place::PaneBar { pane: d.pane, key }), a.tooltip());
        }
        x += MEMBER - OVERLAP;
    }
    start - GAP
}

/// Who drives's pill: its width whole, or `None` for nobody.
pub(super) fn driver_width(measure: &mut impl FnMut(&str) -> f32, bar: &Bar) -> Option<f32> {
    let driver = bar.driver.as_ref()?;
    let (words, action) = split_action(driver, bar.link.as_deref());
    Some(pill_width(measure(&words), action.map(|a| measure(&a))))
}

/// Who drives (it never drops; shortened only when nothing else is
/// left, its action or the pane it names never cut), on a pill ending
/// at `right`.
pub(super) fn driver(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, right: f32) {
    let Some(driver) = &d.bar.driver else { return };
    let size = d.size();
    let measure = |fonts: &mut Fonts, t: &str| fonts.measure(Face::Ui, size, t);
    let least = d.at.x + super::PAD.0 + super::PROGRAM + GAP + super::DOT + super::DOT_GAP + 11.0 + GAP;
    let extra = pill_width(0.0, d.bar.link.as_ref().map(|l| measure(fonts, &capitalised(l))));
    let room = (right - least - extra).max(0.0);
    let said = Said { full: driver, short: d.bar.short.as_deref(), link: d.bar.link.as_deref() };
    let shown = fit_driver(fonts, size, said, room);
    s.bar_words.push((d.pane, shown.clone()));
    let link = d.bar.link.as_deref().filter(|l| shown.ends_with(&format!(" {l}")));
    let (words, action) = split_action(&shown, link);
    let ww = measure(fonts, &words);
    let aw = action.as_ref().map(|a| measure(fonts, a));
    let pill = d.pill(0.0, pill_width(ww, aw));
    let pill = Rect::new(right - pill.w, pill.y, pill.w, pill.h);
    let ui = d.ui();
    s.rect(pill, pill_fill(ui, false), PILL / 2.0);
    // In their dulled colour; the needs-you colour while
    // keys typed go nowhere, the words too.
    let theme = d.look.theme;
    let dot = d.bar.driver_colour.map(|i| theme.members[i.min(theme.members.len() - 1)].dulled);
    let dot = if d.bar.needs_you { ui.needs_you } else { dot.unwrap_or(ui.bar_driver) };
    s.dot(pill.x + PILL_PAD + DRIVER_DOT / 2.0, d.mid(), DRIVER_DOT, dot);
    let colour = if d.bar.needs_you { ui.needs_you_text } else { ui.secondary };
    let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
    text(s, pill.x + PILL_PAD + DRIVER_DOT + DRIVER_DOT_GAP, y, Face::Ui, size, colour, words);
    if let (Some(link), Some(aw)) = (link, aw) {
        let button = Rect::new(
            pill.right() - ACTION_INSET - aw - 2.0 * ACTION_PAD,
            d.mid() - ACTION / 2.0,
            aw + 2.0 * ACTION_PAD,
            ACTION,
        );
        action_button(s, fonts, d, button, link);
    }
}

/// Who drives, as the bar has it: the words, said shorter, and the
/// action drawn as a button.
#[derive(Clone, Copy)]
struct Said<'a> {
    full: &'a str,
    short: Option<&'a str>,
    link: Option<&'a str>,
}

/// `said` with its words in `room`, beside its action's button, whose
/// width is not in `room` and which is never cut: the full words if they fit,
/// else the short ones, else those cut. Without an action, as any line keeping
/// what it names.
fn fit_driver(fonts: &mut Fonts, size: f32, said: Said, room: f32) -> String {
    let Some(link) = said.link else { return fit_keeping_action(fonts, Face::Ui, size, said.full, said.short, room) };
    let words_of = |text: &str| split_action(text, Some(link)).0;
    for text in std::iter::once(said.full).chain(said.short) {
        if fonts.measure(Face::Ui, size, &words_of(text)) <= room {
            return text.to_string();
        }
    }
    let text = said.short.unwrap_or(said.full);
    let words = words_of(text);
    format!("{}{}", fonts.fit(Face::Ui, size, &words, room), &text[words.len()..])
}

/// The driver's action ("ask", "take" and the rest) as a small solid button.
fn action_button(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, at: Rect, link: &str) {
    let ui = d.ui();
    let target = Target::DriveLink(d.pane);
    let fill = if d.hovered(&target) { ui.secondary } else { ui.text };
    s.rect(at, fill, ACTION / 2.0);
    let size = d.size();
    let y = baseline(fonts, Face::UiSemibold, size, at.y, at.h);
    text(s, at.x + ACTION_PAD, y, Face::UiSemibold, size, ui.pane, capitalised(link));
    let name = match link {
        "ask" => "Ask to drive",
        "take" => "Take control",
        "cancel" => "Cancel request",
        "hand back" => "Hand back",
        other => other,
    };
    let key = d.w.keymap.label(Command::TakeOrHandBack).unwrap_or_default();
    s.hit_area(at, target, format!("{name} {key}").trim_end().to_string());
}

/// The pill's width for words `words` wide and an action `action` wide.
fn pill_width(words: f32, action: Option<f32>) -> f32 {
    let lead = PILL_PAD + DRIVER_DOT + DRIVER_DOT_GAP + words;
    match action {
        Some(aw) => lead + ACTION_GAP + aw + 2.0 * ACTION_PAD + ACTION_INSET,
        None => lead + PILL_PAD,
    }
}

/// `shown`'s words before its action (" · ask"), and the action as its
/// button says it.
fn split_action(shown: &str, link: Option<&str>) -> (String, Option<String>) {
    let Some(link) = link.filter(|l| shown.ends_with(&format!(" {l}"))) else { return (shown.to_string(), None) };
    let words = shown[..shown.len() - link.len()].trim_end().trim_end_matches('·').trim_end();
    (words.to_string(), Some(capitalised(link)))
}

fn capitalised(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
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

    #[test]
    fn the_drivers_action_stays_whole_however_little_room_its_words_have() {
        let mut fonts = Fonts::bundled();
        let size = 11.5;
        let said = Said { full: "you drive · hand back", short: None, link: Some("hand back") };
        assert_eq!(fit_driver(&mut fonts, size, said, 500.0), "you drive · hand back");
        // The room is for the words alone: the button's width isn't in it.
        let words = fonts.measure(Face::Ui, size, "you drive");
        assert_eq!(fit_driver(&mut fonts, size, said, words), "you drive · hand back");
        for room in [words - 1.0, 10.0, 0.0] {
            let shown = fit_driver(&mut fonts, size, said, room);
            assert!(shown.ends_with(" · hand back"), "{room}: {shown:?}");
            assert_eq!(split_action(&shown, said.link).1.as_deref(), Some("Hand back"), "{room}: {shown:?}");
        }
        // The shorter words before cut ones, the action kept.
        let said = Said {
            full: "mia drives: your keys go nowhere · ⌘J take",
            short: Some("mia drives · ⌘J take"),
            link: Some("take"),
        };
        let short = fonts.measure(Face::Ui, size, "mia drives · ⌘J");
        assert_eq!(fit_driver(&mut fonts, size, said, short), "mia drives · ⌘J take");
        let cut = fit_driver(&mut fonts, size, said, short - 1.0);
        assert!(cut.starts_with("mia") && cut.ends_with("… take"), "{cut:?}");
        assert!(fit_driver(&mut fonts, size, said, 0.0).ends_with(" take"));
    }
}
