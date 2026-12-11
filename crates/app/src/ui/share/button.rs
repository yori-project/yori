//! The Share dialog's buttons: bordered, accent, danger and waiting ones,
//! each keeping its word. Its own module as the one look every button of
//! the dialog has, and a person card's, which asks the same things.

use super::{BUTTON, text};
use crate::model::layout::Rect;
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Style {
    Accent,
    Danger,
    Plain,
    /// The accent's, dimmed: it takes no click yet.
    Waiting,
    /// A plain one's, dimmed: it takes no click yet.
    PlainWaiting,
}

/// A bordered button whose right edge is at `right`: its rect. `danger`
/// is Remove's and Revoke's red (the board's), `filled` the accent's.
#[allow(clippy::too_many_arguments)] // a button: where, what it does, and how it looks
pub(in crate::ui) fn button(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    right: f32,
    y: f32,
    label: &str,
    hit: impl Into<Target>,
    name: String,
    style: Style,
) -> Rect {
    let ui = &look.theme.ui;
    let size = look.ui_size;
    let face = if style == Style::Accent { Face::UiSemibold } else { Face::UiMedium };
    let w = fonts.measure(face, size, label) + if style == Style::Accent { 32.0 } else { 20.0 };
    let r = Rect::new(right - w, y, w, BUTTON);
    let target = hit.into();
    let hovered = look.hover.as_ref() == Some(&target);
    let lift = if hovered { 0.06 } else { 0.0 };
    let (fill, colour) = match style {
        Style::Accent if hovered => (over(ui.text.with_alpha(0.12), ui.accent), ui.text_on_accent),
        Style::Accent => (ui.accent, ui.text_on_accent),
        Style::Danger => (over(ui.needs_you.with_alpha(0.12 + lift), ui.dialog), ui.needs_you_text),
        Style::Plain => (over(ui.text.with_alpha(0.08 + lift), ui.dialog), ui.secondary),
        Style::Waiting => (ui.accent.with_alpha(0.5), ui.text_on_accent),
        Style::PlainWaiting => (over(ui.text.with_alpha(0.05), ui.dialog), ui.label),
    };
    s.rect(r, fill, r.h / 2.0);
    let tw = fonts.measure(face, size, label);
    text(s, fonts, face, size, r.x + (r.w - tw) / 2.0, r.y, r.h, colour, label.to_string());
    if !matches!(style, Style::Waiting | Style::PlainWaiting) {
        s.hit_area(r, target, name);
    }
    r
}
