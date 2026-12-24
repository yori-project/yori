//! The cards drawn over a pane's terminal: a note at its bottom, the driver's
//! card when someone asks to drive and a prompt to confirm. Its own module as
//! what is drawn over a terminal, not in it.

use super::item::Item;
use super::target::Target;
use super::{Look, Scene, baseline, over};
use crate::language::messages::{panes, words};
use crate::language::{Languages, Said, Shown, Theirs};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
use crate::model::pane::called;
use crate::model::pane::{Announced, Pane, Remark};
use crate::model::person_card::Place;
use crate::model::presence::Avatar;
use crate::model::theme::Rgba;
use crate::model::workspace::{Prompt, Workspace};
use crate::ui::machines::wrap_shown;
use crate::ui::text::{Face, Fonts};

/// `note` at the bottom of a pane's terminal: the card's
/// style, no buttons, centred, at most the pane's width less 16 px. The lines
/// drawn.
pub(super) fn note_card(s: &mut Scene, look: &Look, fonts: &mut Fonts, inner: Rect, note: &Announced) -> Vec<String> {
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let room = (inner.w - 16.0 - 24.0).max(0.0);
    let lines = note_lines(fonts, look.languages, &note.says, size, room);
    let tw = lines.iter().map(|l| fonts.measure(Face::Ui, size, l.text())).fold(0.0, f32::max);
    let line_h = 18.0;
    let h = 12.0 + line_h * lines.len() as f32;
    let card = Rect::new((inner.x + (inner.w - tw - 24.0) / 2.0).round(), inner.bottom() - 8.0 - h, tw + 24.0, h);
    let (border, colour) =
        if note.needs_you { (ui.needs_you.with_alpha(0.45), ui.needs_you_text) } else { (ui.dialog_border, ui.text) };
    s.boxed(card, ui.dialog, border, 1.0, 8.0);
    for (i, line) in lines.iter().enumerate() {
        s.items.push(Item::Text {
            x: card.x + 12.0,
            baseline: baseline(fonts, Face::Ui, size, card.y + 6.0 + line_h * i as f32, line_h),
            face: Face::Ui,
            size,
            spacing: 0.0,
            colour,
            text: line.clone(),
        });
    }
    lines.iter().map(|line| line.text().to_string()).collect()
}

/// What a note saying `says` has on its lines, `room` wide: all of it on one,
/// else said shorter, else its words on one line and its action whole on the
/// next, or, with no action, at most two lines of the words.
fn note_lines(fonts: &mut Fonts, languages: &Languages, says: &Remark, size: f32, room: f32) -> Vec<Shown> {
    let whole = languages.show(&says.whole());
    let short = says.whole_short().map(|short| languages.show(&short));
    for line in std::iter::once(&whole).chain(&short) {
        if fonts.measure(Face::Ui, size, line.text()) <= room {
            return vec![line.clone()];
        }
    }
    if let Some(offer) = &says.offer {
        let words = languages.show(says.short.as_ref().unwrap_or(&says.words));
        let action = languages.show(&offer.words());
        return vec![fonts.fit_shown(Face::Ui, size, words, room), fonts.fit_shown(Face::Ui, size, action, room)];
    }
    let wrapped = wrap_shown(fonts, Face::Ui, size, &whole, room);
    let rest = wrapped.iter().skip(1).map(Shown::text).collect::<Vec<_>>().join(" ");
    let first = wrapped.first().map(|line| line.text().to_string());
    let lines = whole.split(first.into_iter().chain((!rest.is_empty()).then_some(rest)).collect());
    lines.into_iter().map(|line| fonts.fit_shown(Face::Ui, size, line, room)).collect()
}

/// The driver's card (the hand-off board's): at the bottom
/// right of the driver's pane, over its terminal, 280 px wide or the
/// pane's width less 16 px: the first asker's avatar, "kai asks to drive"
/// with their fingerprint's ends, "and 2 others" when more ask, "Hand
/// over" and "Not now", and "⌘Y hands over from the keyboard". It takes no
/// key from the program: the buttons are clicked.
pub(super) fn ask_card(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, pane: &Pane, inner: Rect) {
    let theme = look.theme;
    let ui = &theme.ui;
    let askers = pane.askers();
    let Some(first) = askers.first() else { return };
    let base = look.ui_size;
    let small = base * 12.0 / 13.0;
    let width = (inner.w - 16.0).clamp(0.0, 280.0);
    let others = askers.len() - 1;
    let height = if others > 0 { 154.0 } else { 136.0 };
    let card = Rect::new(inner.right() - 8.0 - width, inner.bottom() - 8.0 - height, width, height);
    s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 12.0);
    let pad = 16.0;
    // The asker's avatar, 28 px, in their colour.
    let mut y = card.y + pad;
    let asker = crate::model::panebar::asker(w, pane);
    let avatar = asker.as_ref().map(|a| ask_avatar(s, look, fonts, a, (card.x + pad, y)));
    // "kai asks to drive", the name told apart by its fingerprint's ends.
    let x = card.x + pad + 28.0 + 10.0;
    let room = (card.right() - pad - x).max(0.0);
    let line = baseline(fonts, Face::Ui, base, y, 28.0);
    let asks = look.show(panes::asks_line(called(Some(&first.name))));
    draw_with_name(s, fonts, asks, (x, line, room), (base, ui.text));
    if let Some(f) = first.fingerprint {
        let ends = f.short();
        let ew = fonts.measure(Face::Ui, small, &ends);
        s.items.push(Item::Text {
            x: card.right() - pad - ew,
            baseline: line - base - 1.0,
            face: Face::Ui,
            size: small,
            spacing: 0.0,
            colour: ui.label,
            text: if ew <= room { look.show(Theirs::id(ends)) } else { Shown::from("") },
        });
    }
    y += 28.0 + 12.0;
    if others > 0 {
        let names = askers[1..].iter().map(|m| called(Some(&m.name)));
        let names = Said::list(names);
        let more = look.show(panes::others(others as u64));
        s.items.push(Item::Text {
            x: card.x + pad,
            baseline: baseline(fonts, Face::Ui, small, y - 6.0, 18.0),
            face: Face::Ui,
            size: small,
            spacing: 0.0,
            colour: ui.muted,
            text: fonts.fit_shown(Face::Ui, small, more, card.w - 2.0 * pad),
        });
        s.hit_area(
            Rect::new(card.x + pad, y - 6.0, card.w - 2.0 * pad, 18.0),
            Target::Pane(pane.id),
            names.map_or_else(|| Shown::from(""), |names| look.show(names)),
        );
        y += 18.0;
    }
    // "Hand over" (the accent) and "Not now", side by side.
    let bw = ((card.w - 2.0 * pad - 8.0) / 2.0).max(0.0);
    let over = Rect::new(card.x + pad, y, bw, 36.0);
    let not_now = Rect::new(over.right() + 8.0, y, bw, 36.0);
    let hover = |t: &Target| look.hover.as_ref() == Some(t);
    let fill = if hover(&Target::HandOver(pane.id)) {
        over_colour(ui.text_on_accent.with_alpha(0.12), ui.accent)
    } else {
        ui.accent
    };
    s.rect(over, fill, 8.0);
    let nfill = if hover(&Target::NotNow(pane.id)) { ui.selected } else { Rgba::default() };
    s.boxed(not_now, nfill, ui.dialog_border, 1.0, 8.0);
    let hand_over = Command::HandOver.title();
    for (r, label, colour, face) in [
        (over, look.languages.show(&hand_over), ui.text_on_accent, Face::UiSemibold),
        (not_now, look.show(panes::not_now()), ui.text, Face::Ui),
    ] {
        let lw = fonts.measure(face, base, label.text()).min(r.w);
        s.items.push(Item::Text {
            x: (r.x + (r.w - lw) / 2.0).round(),
            baseline: baseline(fonts, face, base, r.y, r.h),
            face,
            size: base,
            spacing: 0.0,
            colour,
            text: fonts.fit_shown(face, base, label, r.w),
        });
    }
    let keys = w.keymap.label(Command::HandOver);
    s.hit_area(over, Target::HandOver(pane.id), look.show(with_keys(hand_over, keys.clone())));
    s.hit_area(not_now, Target::NotNow(pane.id), look.show(panes::not_now()));
    // The asker's card, over the card's own.
    if let (Some(a), Some(c)) = (&asker, avatar)
        && let Some(key) = a.key
    {
        s.hit_area(c, Target::Person(Place::Asker { pane: pane.id, key }), look.show(a.tooltip()));
    }
    y += 36.0 + 12.0;
    let Some(keys) = keys else { return };
    let hint = look.show(panes::hands_over(Theirs::keys(keys)));
    s.items.push(Item::Text {
        x: card.x + pad,
        baseline: baseline(fonts, Face::Ui, small, y - 4.0, 16.0),
        face: Face::Ui,
        size: small,
        spacing: 0.0,
        colour: ui.muted,
        text: fonts.fit_shown(Face::Ui, small, hint, card.w - 2.0 * pad),
    });
}

/// `words`, which name someone, in one line from `x` on `baseline`, cut to
/// `room`: the name heavier than the rest, wherever the language puts it.
fn draw_with_name(
    s: &mut Scene,
    fonts: &mut Fonts,
    words: Shown,
    (x, baseline, room): (f32, f32, f32),
    (size, colour): (f32, Rgba),
) {
    let whole = words.text();
    let name = words.first_value().unwrap_or(0..0);
    let parts = [0..name.start, name.clone(), name.end..whole.len()].map(|part| whole[part].to_string());
    let (mut x, end) = (x, x + room);
    for (part, face) in words.split(parts.into()).into_iter().zip([Face::Ui, Face::UiSemibold, Face::Ui]) {
        let text = fonts.fit_shown(face, size, part, (end - x).max(0.0));
        let width = fonts.measure(face, size, text.text());
        s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text });
        x += width;
    }
}

/// The asker's avatar on the driver's card, 28 px, in their colour, with
/// its top left at `at`: where it is.
fn ask_avatar(s: &mut Scene, look: &Look, fonts: &mut Fonts, a: &Avatar, at: (f32, f32)) -> Rect {
    let theme = look.theme;
    let m = theme.members[a.colour.min(theme.members.len() - 1)];
    let c = Rect::new(at.0, at.1, 28.0, 28.0);
    s.rect(c, m.colour, 14.0);
    let size = look.ui_size * 12.0 / 13.0;
    let lw = fonts.measure(Face::UiSemibold, size, &a.initials);
    s.items.push(Item::Text {
        x: (c.x + (28.0 - lw) / 2.0).round(),
        baseline: baseline(fonts, Face::UiSemibold, size, c.y, c.h),
        face: Face::UiSemibold,
        size,
        spacing: 0.0,
        colour: theme.initials(a.colour),
        text: look.show(Theirs::initials(&a.initials)),
    });
    c
}

/// `top` over `below`, for a hovered fill.
fn over_colour(top: Rgba, below: Rgba) -> Rgba {
    over(top, below)
}

/// A line of a question.
const QUESTION_LINE: f32 = 20.0;

/// The open question over `inner`: all of it, in as many lines as it takes
/// (it is read before it is confirmed), then its confirm and Cancel;
/// a dimmed confirm is drawn muted, why beside it.
pub(super) fn prompt_card(s: &mut Scene, look: &Look, fonts: &mut Fonts, inner: Rect, prompt: &Prompt) {
    let show = |said: &Said| look.languages.show(said);
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let width = (inner.w - 16.0).clamp(0.0, 460.0);
    let lines = wrap_shown(fonts, Face::Ui, base, &show(&prompt.text), width - 24.0);
    let height = 56.0 + lines.len() as f32 * QUESTION_LINE;
    let card = Rect::new(inner.x + (inner.w - width) / 2.0, inner.bottom() - 8.0 - height, width, height);
    s.boxed(card, ui.selected, ui.button_border, 1.0, 7.0);
    for (n, line) in lines.into_iter().enumerate() {
        s.items.push(Item::Text {
            x: card.x + 12.0,
            baseline: baseline(fonts, Face::Ui, base, card.y + 9.0 + n as f32 * QUESTION_LINE, QUESTION_LINE),
            face: Face::Ui,
            size: base,
            spacing: 0.0,
            colour: ui.text,
            text: line,
        });
    }
    let small = base * 12.0 / 13.0;
    let mut x = card.right() - 12.0;
    let yes = if prompt.dimmed.is_some() { ui.muted } else { ui.needs_you_text };
    for (label, target, colour) in
        [(show(&prompt.confirm), Target::PromptYes, yes), (look.show(words::cancel()), Target::PromptNo, ui.muted)]
    {
        let tw = fonts.measure(Face::UiMedium, small, label.text());
        let b = Rect::new(x - tw - 20.0, card.bottom() - 10.0 - 26.0, tw + 20.0, 26.0);
        let hovered = look.hover.as_ref() == Some(&target);
        s.boxed(b, if hovered { ui.button_border } else { Rgba::default() }, ui.button_border, 1.0, 7.0);
        s.items.push(Item::Text {
            x: b.x + 10.0,
            baseline: baseline(fonts, Face::UiMedium, small, b.y, 26.0),
            face: Face::UiMedium,
            size: small,
            spacing: 0.0,
            colour,
            text: label.clone(),
        });
        s.hit_area(b, target, label);
        x = b.x - 8.0;
    }
    if let Some(why) = &prompt.dimmed {
        let fitted = fonts.fit_shown(Face::Ui, small, show(why), (x - card.x - 12.0).max(0.0));
        s.items.push(Item::Text {
            x: card.x + 12.0,
            baseline: baseline(fonts, Face::Ui, small, card.bottom() - 10.0 - 26.0, 26.0),
            face: Face::Ui,
            size: small,
            spacing: 0.0,
            colour: ui.muted,
            text: fitted,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_on_two_lines_is_cut_only_where_words_are_missing() {
        let (languages, mut fonts) = (Languages::default(), Fonts::bundled());
        let says = Remark::plain(panes::detached());
        let mut lines = |room| note_lines(&mut fonts, &languages, &says, 13.0, room);
        let whole = lines(150.0);
        assert_eq!(whole.iter().map(Shown::text).collect::<Vec<_>>().join(" "), "detached: its terminal keeps running");
        assert_eq!(whole.iter().map(Shown::is_cut).collect::<Vec<_>>(), [false, false]);
        assert!(lines(60.0)[1].is_cut());
    }
}
