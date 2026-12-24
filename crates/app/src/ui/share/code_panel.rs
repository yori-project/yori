//! The key code panel's insides while a code is shown: KEY CODE, with the "anywhere" pill for a code for
//! anywhere; the code's parts; "They run:" and the whole line with Copy; for
//! anywhere, the line saying the `y1:` address is in it, with "Copy address";
//! and how long it works.

use super::hit::Hit;
use super::{BUTTON, pieces, text, wrap_shown};
use crate::language::messages::{commands, sharing};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::share::Copied;
use crate::model::share::join_from::Y1;
use crate::ui::menu_look;
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};

/// The "anywhere" pill's height and its padding at each side (the board's).
const PILL: f32 = 20.0;
const PILL_PAD: f32 = 8.0;
/// "Copy address": its height, and its padding at each side.
const SMALL_BUTTON: f32 = 28.0;
const SMALL_BUTTON_PAD: f32 = 12.0;
/// What the panel shows of the code.
pub(super) struct CodePanel<'a> {
    /// Its key code.
    pub code: &'a str,
    /// The line the joiner runs.
    pub line: &'a str,
    /// What was copied, if anything.
    pub copied: Option<Copied>,
    /// A code for anywhere: the line under the joiner's, by "Copy address".
    pub address_line: Option<Shown>,
    /// How long it works, and from where.
    pub works_line: Shown,
}

/// Draw `panel` from `at`'s top left, within its width: its height.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, panel: &CodePanel) -> f32 {
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    let small_h = (small * 1.5).round();
    let mut y = at.y;
    let label_w = menu_look::label(s, look, fonts, Rect::new(at.x, y, 0.0, small_h), look.show(sharing::key_code()));
    if panel.address_line.is_some() {
        pill(s, look, fonts, Rect::new(at.x + label_w + 8.0, y, 0.0, small_h), look.show(sharing::anywhere()));
    }
    y += small_h + 8.0;
    y += pieces::code(s, fonts, look, Rect::new(at.x, y, at.w, 0.0), panel.code) + 12.0;
    text(s, fonts, Face::Ui, small, at.x, y, small_h, ui.muted, look.show(sharing::they_run()));
    y += small_h + 6.0;
    y += copy_line(s, look, fonts, Rect::new(at.x, y, at.w, 0.0), panel) + 8.0;
    y += address_row(s, look, fonts, Rect::new(at.x, y, at.w, 0.0), panel);
    for l in wrap_shown(fonts, Face::Ui, small, &panel.works_line, at.w) {
        text(s, fonts, Face::Ui, small, at.x, y, small_h, ui.muted, l);
        y += small_h;
    }
    y - at.y
}

/// `words` on a quiet pill from `at`'s left, centred in its height.
fn pill(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, words: Shown) {
    let ui = &look.theme.ui;
    let size = look.ui_size * 11.5 / 13.0;
    let w = fonts.measure(Face::UiSemibold, size, words.text()) + 2.0 * PILL_PAD;
    let r = Rect::new(at.x, at.y + (at.h - PILL) / 2.0, w, PILL);
    s.rect(r, ui.dialog_border, PILL / 2.0);
    text(s, fonts, Face::UiSemibold, size, r.x + PILL_PAD, r.y, r.h, ui.text, words);
}

/// The whole line the joiner runs, in mono, and Copy beside it:
/// the height they take.
fn copy_line(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, panel: &CodePanel) -> f32 {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small_h = (base * 12.0 / 13.0 * 1.5).round();
    let copied = panel.copied == Some(Copied::Line);
    let done = look.show(sharing::copied());
    let copy = look.show(commands::copy());
    let widest = [&done, &copy].map(|label| fonts.measure(Face::UiSemibold, base, label.text()));
    let bw = widest[0].max(widest[1]) + 32.0;
    let room = (at.w - bw - 12.0).max(80.0);
    let mono = base * 12.5 / 13.0;
    let lines = wrap_shown(fonts, Face::Mono, mono, &look.show(Theirs::code(panel.line)), room);
    let lines_h = (lines.len() as f32 * small_h).max(BUTTON);
    let mut ly = at.y + (lines_h - lines.len() as f32 * small_h) / 2.0;
    for l in lines {
        text(s, fonts, Face::Mono, mono, at.x, ly, small_h, ui.secondary, l);
        ly += small_h;
    }
    // Its own width whichever word it says, so it never moves.
    let r = Rect::new(at.x + at.w - bw, at.y + (lines_h - BUTTON) / 2.0, bw, BUTTON);
    let target = Target::Share(Hit::Copy(Copied::Line));
    let hovered = look.hover.as_ref() == Some(&target);
    let (fill, colour) = match (copied, hovered) {
        (false, true) => (over(ui.text.with_alpha(0.12), ui.accent), ui.text_on_accent),
        (false, false) => (ui.accent, ui.text_on_accent),
        (true, _) => (over(ui.text.with_alpha(if hovered { 0.14 } else { 0.08 }), ui.dialog), ui.secondary),
    };
    s.rect(r, fill, r.h / 2.0);
    let label = if copied { done } else { copy.clone() };
    let tw = fonts.measure(Face::UiSemibold, base, label.text());
    text(s, fonts, Face::UiSemibold, base, r.x + (r.w - tw) / 2.0, r.y, r.h, colour, label);
    s.hit_area(r, target, copy);
    lines_h
}

/// For a code for anywhere: the line saying the `y1:` address is in the
/// joiner's, its `y1:` in mono, and "Copy address" beside it, ringed. The
/// height they take with the gap under them; none for a code for its
/// networks.
fn address_row(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, panel: &CodePanel) -> f32 {
    let Some(words) = &panel.address_line else { return 0.0 };
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    let small_h = (small * 1.5).round();
    let copy = look.show(sharing::copy_address());
    let label = if panel.copied == Some(Copied::Address) { look.show(sharing::copied()) } else { copy.clone() };
    let widest = [&label, &copy].map(|label| fonts.measure(Face::UiSemibold, small, label.text()));
    let bw = widest[0].max(widest[1]) + 2.0 * SMALL_BUTTON_PAD;
    let lines = wrap_shown(fonts, Face::Ui, small, words, (at.w - bw - 10.0).max(80.0));
    let lines_h = (lines.len() as f32 * small_h).max(SMALL_BUTTON);
    let mut ly = at.y + (lines_h - lines.len() as f32 * small_h) / 2.0;
    for l in lines {
        marked_line(s, look, fonts, Rect::new(at.x, ly, 0.0, small_h), l);
        ly += small_h;
    }
    let r = Rect::new(at.x + at.w - bw, at.y + (lines_h - SMALL_BUTTON) / 2.0, bw, SMALL_BUTTON);
    let target = Target::Share(Hit::Copy(Copied::Address));
    let fill = if look.hover.as_ref() == Some(&target) { ui.text.with_alpha(0.06) } else { Default::default() };
    s.boxed(r, fill, ui.dialog_border, 1.0, r.h / 2.0);
    let tw = fonts.measure(Face::UiSemibold, small, label.text());
    text(s, fonts, Face::UiSemibold, small, r.x + (r.w - tw) / 2.0, r.y, r.h, ui.secondary, label);
    s.hit_area(r, target, copy);
    lines_h + 8.0
}

/// One line of the address row's words at `at`, its `y1:` in mono and
/// brighter, as the board marks it.
fn marked_line(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, line: Shown) {
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let Some((before, after)) = line.text().split_once(Y1) else {
        text(s, fonts, Face::Ui, size, at.x, at.y, at.h, ui.muted, line);
        return;
    };
    let mut x = at.x;
    let looks = [(Face::Ui, ui.muted), (Face::Mono, ui.secondary), (Face::Ui, ui.muted)];
    let parts = line.split([before, Y1, after].map(String::from).to_vec());
    for ((face, colour), words) in looks.into_iter().zip(parts) {
        let width = fonts.measure(face, size, words.text());
        text(s, fonts, face, size, x, at.y, at.h, colour, words);
        x += width;
    }
}
