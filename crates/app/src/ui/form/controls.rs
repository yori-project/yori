//! The settings tab's controls, each right-aligned in its row, or under
//! its words at the left where the row has no room beside them: a choice
//! of words as pills on a track, an on-off switch, a size with round
//! buttons to make it smaller or larger, a text field, and a drop-down's
//! button; and each one's size, which the row places it by. A click on
//! any is a `Target::Setting` (a drop-down's button, the terminal font's
//! field and the snippets' switch have their own targets).

use super::Choice;
use crate::language::messages::settings;
use crate::language::{Message, Said, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::model::workspace::DropdownRow;
use crate::ui::scene::{Item, Look, Scene, Target, baseline, over};
use crate::ui::text::{Face, Fonts};

/// A control's height.
pub(in crate::ui) const CONTROL: f32 = 34.0;
/// The widest a pill's words are drawn: they fit a card in the smallest
/// window.
const MOST_WORDS: f32 = 270.0;
/// Between a track's edge and the pills in it.
const TRACK_PAD: f32 = 3.0;
/// A pill's padding either side of its word.
const PILL_PAD: f32 = 12.0;
/// The width of a field and of a drop-down's button.
const FIELD: f32 = 220.0;
/// A switch.
const SWITCH: (f32, f32) = (42.0, 24.0);
/// Between a switch and a button beside it.
const BESIDE_SWITCH: f32 = 12.0;
/// Between the lines of a choice that wraps.
const LINE_GAP: f32 = 6.0;

/// A control's place: right-aligned at `right`, `y` its top, what it
/// sets (`key`) and its name, as a hit's label says it; `under` its row's
/// words, where its lines line up at their left.
#[derive(Clone)]
pub(in crate::ui) struct Place {
    pub right: f32,
    pub y: f32,
    pub key: &'static str,
    pub name: Said,
    pub under: bool,
}

/// A control's size.
#[derive(Debug, Clone, Copy)]
pub(in crate::ui) struct Extent {
    pub w: f32,
    pub h: f32,
}

impl Extent {
    /// One control's line high, `w` wide.
    pub fn wide(w: f32) -> Extent {
        Extent { w, h: CONTROL }
    }
}

/// A switch's size.
pub(in crate::ui) fn switch_extent() -> Extent {
    Extent::wide(SWITCH.0)
}

/// A button `button` wide and a switch at its right, on one line.
pub(super) fn button_and_switch_extent(button: f32) -> Extent {
    Extent::wide(button + BESIDE_SWITCH + SWITCH.0)
}

/// Where the button beside the switch at `at` goes.
pub(super) fn beside_switch(at: Place) -> Place {
    Place { right: at.right - SWITCH.0 - BESIDE_SWITCH, ..at }
}

/// A stepper's size.
pub(super) fn stepper_extent() -> Extent {
    Extent::wide(stepper_width())
}

/// A field's or a drop-down's button's size.
pub(in crate::ui) fn field_extent() -> Extent {
    Extent::wide(FIELD)
}

/// A choice's size on one line.
pub(super) fn segments_extent(look: &Look, fonts: &mut Fonts, options: &[(Said, Choice)]) -> Extent {
    let widths = pill_widths(look, fonts, options);
    Extent::wide(widths.iter().sum::<f32>() + 2.0 * TRACK_PAD)
}

/// A choice's size over as many lines as it needs, each at most `room`
/// wide: its widest line, and its lines' height.
pub(super) fn wrapped_extent(look: &Look, fonts: &mut Fonts, options: &[(Said, Choice)], room: f32) -> Extent {
    let widths = pill_widths(look, fonts, options);
    let lines = line_widths(&widths, room);
    let n = lines.len().max(1) as f32;
    Extent { w: lines.into_iter().fold(0.0, f32::max), h: n * CONTROL + (n - 1.0) * LINE_GAP }
}

/// Each of `options`' pills' widths.
fn pill_widths(look: &Look, fonts: &mut Fonts, options: &[(Said, Choice)]) -> Vec<f32> {
    let width = |(label, _): &(Said, Choice)| {
        let words = pill_words(look, fonts, label);
        pill_width(fonts, word_size(look), &words)
    };
    options.iter().map(width).collect()
}

/// `label` as its pill shows it: a name in it is cut before what is said of
/// the name.
fn pill_words(look: &Look, fonts: &mut Fonts, label: &Said) -> Shown {
    fonts.fit_first_value(Face::UiSemibold, word_size(look), look.languages.show(label), MOST_WORDS)
}

/// Each line's width, its track's padding in, as [`lines`] breaks them.
fn line_widths(widths: &[f32], room: f32) -> Vec<f32> {
    let mut start = 0;
    lines(widths, room)
        .into_iter()
        .map(|n| {
            let w = widths[start..start + n].iter().sum::<f32>() + 2.0 * TRACK_PAD;
            start += n;
            w
        })
        .collect()
}

/// A choice's words, each with what it sets, and the one chosen.
#[derive(Clone, Copy)]
pub(super) struct Choices<'a> {
    pub options: &'a [(Said, Choice)],
    pub chosen: &'a Choice,
}

/// A size and the range it may be in.
#[derive(Clone, Copy)]
pub(super) struct Size {
    pub value: f32,
    pub least: f32,
    pub most: f32,
}

/// What a field or a drop-down's button shows, and whether it is open:
/// typed into, or its list shown.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Shows<'a> {
    pub words: &'a Said,
    pub open: bool,
}

/// How a run of text looks.
#[derive(Clone, Copy)]
pub(super) struct Style {
    pub face: Face,
    pub size: f32,
    pub colour: Rgba,
}

/// Segments that each set a word: its value and its label.
pub(super) fn words<const N: usize>(choices: [(&str, Message); N]) -> Vec<(Said, Choice)> {
    choices.into_iter().map(|(value, label)| (label.into(), Choice::Word(value.to_string()))).collect()
}

/// `t` in `style`, from `at`'s left, centred in its height.
pub(super) fn text(s: &mut Scene, fonts: &Fonts, at: Rect, style: Style, t: impl Into<Shown>) {
    let Style { face, size, colour } = style;
    let baseline = baseline(fonts, face, size, at.y, at.h);
    s.items.push(Item::Text { x: at.x, baseline, face, size, spacing: 0.0, colour, text: t.into() });
}

/// The track under a control's pills and buttons.
fn track(ui: &UiColours) -> Rgba {
    ui.field
}

/// The size a control's words are.
fn word_size(look: &Look) -> f32 {
    look.ui_size * 12.5 / 13.0
}

/// A choice of words, the chosen one lifted, on a rounded track; its
/// left edge.
pub(super) fn segments(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Place, choices: Choices) -> f32 {
    let ui = &look.theme.ui;
    let widths = pill_widths(look, fonts, choices.options);
    let total = widths.iter().sum::<f32>() + 2.0 * TRACK_PAD;
    let group = Rect::new(at.right - total, at.y, total, CONTROL);
    s.rect(group, track(ui), CONTROL / 2.0);
    let mut x = group.x + TRACK_PAD;
    for ((label, choice), w) in choices.options.iter().zip(widths) {
        let b = Rect::new(x, at.y + TRACK_PAD, w, CONTROL - 2.0 * TRACK_PAD);
        let target = Target::Setting(at.key, choice.clone());
        let hovered = look.hover.as_ref() == Some(&target);
        let words = pill_words(look, fonts, label);
        pill(s, look, fonts, b, Pill { label: words, on: choice == choices.chosen, hovered });
        s.hit_area(b, target, look.show(settings::control(at.name.clone(), label.clone())));
        x += w;
    }
    group.x
}

/// A pill's word, and whether it is chosen and the pointer is over it.
struct Pill {
    label: Shown,
    on: bool,
    hovered: bool,
}

/// One pill at `b`: lifted while chosen, the hover grey while the
/// pointer is over it.
fn pill(s: &mut Scene, look: &Look, fonts: &mut Fonts, b: Rect, p: Pill) {
    let ui = &look.theme.ui;
    if p.on {
        s.rect(b, over(ui.text.with_alpha(0.14), ui.field), b.h / 2.0);
    } else if p.hovered {
        s.rect(b, ui.selected, b.h / 2.0);
    }
    let (face, colour) = if p.on { (Face::UiSemibold, ui.text) } else { (Face::UiMedium, ui.muted) };
    let style = Style { face, size: word_size(look), colour };
    text(s, fonts, Rect::new(b.x + PILL_PAD, b.y, b.w, b.h), style, p.label);
}

/// A pill's width: its word, semibold (as chosen, so choosing one doesn't
/// move the others), and its padding.
fn pill_width(fonts: &mut Fonts, size: f32, label: &Shown) -> f32 {
    fonts.measure(Face::UiSemibold, size, label.text()) + 2.0 * PILL_PAD
}

/// [`segments`] over as many lines as they need, each at most `room`
/// wide, from `at.y` down.
pub(super) fn wrapped_segments(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Place, wrap: Wrap) {
    let widths = pill_widths(look, fonts, wrap.choices.options);
    let line_ws = line_widths(&widths, wrap.room);
    let widest = line_ws.iter().copied().fold(0.0, f32::max);
    let (mut start, mut y) = (0, at.y);
    for (n, line_w) in lines(&widths, wrap.room).into_iter().zip(line_ws) {
        let line = Choices { options: &wrap.choices.options[start..start + n], ..wrap.choices };
        // Under the row's words, the lines start where the widest does.
        let right = if at.under { at.right - widest + line_w } else { at.right };
        segments(s, look, fonts, Place { y, right, ..at.clone() }, line);
        start += n;
        y += CONTROL + LINE_GAP;
    }
}

/// A choice that wraps onto as many lines as it needs, each at most
/// `room` wide.
#[derive(Clone, Copy)]
pub(super) struct Wrap<'a> {
    pub choices: Choices<'a>,
    pub room: f32,
}

/// The lines buttons `widths` wide take, in order, each at most `room`
/// wide (with its track's padding) but for a button wider than that
/// alone: how many buttons each.
pub(super) fn lines(widths: &[f32], room: f32) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut n, mut used) = (0, 2.0 * TRACK_PAD);
    for &w in widths {
        if n > 0 && used + w > room {
            out.push(n);
            (n, used) = (0, 2.0 * TRACK_PAD);
        }
        n += 1;
        used += w;
    }
    if n > 0 {
        out.push(n);
    }
    out
}

/// An on-off switch: the accent's track with its knob at the right while
/// on; a click turns the setting the other way.
pub(super) fn switch(s: &mut Scene, look: &Look, at: Place, on: bool) {
    let target = Target::Setting(at.key, Choice::Switch(!on));
    switch_to(s, look, at, on, target);
}

/// [`switch`], a click on it `target`: for one that is no setting.
pub(in crate::ui) fn switch_to(s: &mut Scene, look: &Look, at: Place, on: bool, target: Target) {
    let ui = &look.theme.ui;
    let (w, h) = SWITCH;
    let r = Rect::new(at.right - w, at.y + (CONTROL - h) / 2.0, w, h);
    let hovered = look.hover.as_ref() == Some(&target);
    let off_track = over(ui.text.with_alpha(if hovered { 0.24 } else { 0.18 }), ui.field);
    s.rect(r, if on { ui.accent } else { off_track }, h / 2.0);
    let knob = h - 6.0;
    let x = if on { r.right() - 3.0 - knob } else { r.x + 3.0 };
    s.rect(Rect::new(x, r.y + 3.0, knob, knob), if on { ui.text_on_accent } else { ui.label }, knob / 2.0);
    let says = if on { settings::on() } else { settings::off() };
    s.hit_area(r, target, look.show(settings::control(at.name, says)));
}

/// A size with round buttons to make it smaller and larger, on a track.
pub(super) fn stepper(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Place, size: Size) {
    let ui = &look.theme.ui;
    let button = CONTROL - 2.0 * TRACK_PAD;
    let width = stepper_width();
    let group = Rect::new(at.right - width, at.y, width, CONTROL);
    s.rect(group, track(ui), CONTROL / 2.0);
    for (x, step, label, room) in [
        (group.x + TRACK_PAD, -1.0, settings::smaller(), size.value > size.least),
        (group.right() - TRACK_PAD - button, 1.0, settings::larger(), size.value < size.most),
    ] {
        let rect = Rect::new(x, at.y + TRACK_PAD, button, button);
        let target = Target::Setting(at.key, Choice::Step(step));
        if look.hover.as_ref() == Some(&target) && room {
            s.rect(rect, ui.selected, button / 2.0);
        }
        let colour = if room { ui.secondary } else { ui.button_border };
        let (cx, cy) = (rect.x + button / 2.0, rect.y + button / 2.0);
        s.line((cx - 4.5, cy), (cx + 4.5, cy), 1.4, colour);
        if step > 0.0 {
            s.line((cx, cy - 4.5), (cx, cy + 4.5), 1.4, colour);
        }
        s.hit_area(rect, target, look.show(settings::control(at.name.clone(), label)));
    }
    let shown = if size.value.fract() == 0.0 { format!("{:.0}", size.value) } else { format!("{:.1}", size.value) };
    let style = Style { face: Face::UiSemibold, size: word_size(look), colour: ui.text };
    let w = fonts.measure(style.face, style.size, &shown);
    let shown = look.show(Theirs::number(shown));
    text(s, fonts, Rect::new(group.x + (group.w - w) / 2.0, at.y, w, CONTROL), style, shown);
}

/// A stepper's width: its two round buttons and the size between them.
fn stepper_width() -> f32 {
    2.0 * (CONTROL - 2.0 * TRACK_PAD) + 40.0 + 2.0 * TRACK_PAD
}

/// A drop-down's button: whose row it is, what it shows, and whether its
/// list is open.
pub(in crate::ui) struct Dropdown<'a> {
    pub row: DropdownRow,
    pub shows: Shows<'a>,
}

/// A drop-down's button: what is chosen, and a chevron. A click opens its
/// row's list (or closes it, while open). Only the button under the
/// pointer lights.
pub(in crate::ui) fn dropdown(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Place, of: Dropdown) {
    let button = Rect::new(at.right - FIELD, at.y, FIELD, CONTROL);
    dropdown_at(&mut crate::ui::canvas::Canvas { s, look, fonts }, button, at.name, of);
}

pub(in crate::ui) fn dropdown_at(c: &mut crate::ui::canvas::Canvas, button: Rect, name: Said, of: Dropdown) {
    let (s, look, fonts) = (&mut *c.s, c.look, &mut *c.fonts);
    let Dropdown { row, shows } = of;
    let ui = &look.theme.ui;
    let target = Target::DropdownButton(row);
    let hovered = look.hover.as_ref() == Some(&target);
    s.rect(button, if shows.open || hovered { ui.selected } else { track(ui) }, 10.0);
    let style = Style { face: Face::UiMedium, size: word_size(look), colour: ui.text };
    let label = fonts.fit_shown(style.face, style.size, look.languages.show(shows.words), (button.w - 40.).max(0.));
    text(s, fonts, Rect::new(button.x + 12.0, button.y, button.w, button.h), style, label);
    let (cx, cy) = (button.right() - 16.0, button.y + CONTROL / 2.0);
    s.line((cx - 4.0, cy - 2.0), (cx, cy + 2.0), crate::ui::files::STROKE, ui.label);
    s.line((cx, cy + 2.0), (cx + 4.0, cy - 2.0), crate::ui::files::STROKE, ui.label);
    s.dropdown_buttons.push((row, button));
    s.hit_area(button, target, look.show(settings::control(name, shows.words.clone())));
}

/// A text field showing `shows.words`, typed into once clicked (open: its
/// border the accent's and, while the window has the keys, a caret).
pub(super) fn field(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Place, shows: Shows) {
    let ui = &look.theme.ui;
    let field = Rect::new(at.right - FIELD, at.y, FIELD, CONTROL);
    s.boxed(field, ui.field, if shows.open { ui.accent } else { ui.dialog_border }, 1.0, 10.0);
    let style = Style { face: Face::Mono, size: word_size(look), colour: ui.text };
    let shown = fonts.fit_shown(style.face, style.size, look.languages.show(shows.words), field.w - 24.0);
    let sw = fonts.measure(style.face, style.size, shown.text());
    text(s, fonts, Rect::new(field.x + 12.0, at.y, sw, CONTROL), style, shown);
    if shows.open && look.focused {
        s.rect(Rect::new((field.x + 13.0 + sw).round(), at.y + 8.0, 1.5, CONTROL - 16.0), ui.accent, 0.0);
    }
    s.hit_area(field, Target::FontField, look.show(at.name));
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn a_choice_of_many_wraps_onto_lines_in_order() {
        assert_eq!(lines(&[], 100.0), Vec::<usize>::new());
        assert_eq!(lines(&[40.0, 40.0, 40.0, 40.0, 40.0], 100.0), [2, 2, 1]);
        // One wider than the room still gets its own line.
        assert_eq!(lines(&[150.0, 40.0], 100.0), [1, 1]);
        assert_eq!(lines(&[30.0, 30.0, 30.0], 100.0), [3]);
    }
}
