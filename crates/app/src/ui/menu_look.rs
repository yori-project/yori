//! The menus' look, shared by the new-tab menu,
//! the pane menu, the drop-down lists, Jump anywhere and the Share dialog: the
//! card, a row lit by the pointer or the keyboard, a key on a keycap, and
//! a label in small spaced capitals.

use super::scene::{self, Item, Look, Scene};
use super::text::{Face, Fonts};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::UiColours;

/// A menu card's corners, and a row's.
const RADIUS: f32 = 14.0;
pub(super) const ROW_RADIUS: f32 = 10.0;
/// A keycap's height.
const KEYCAP: f32 = 20.0;
/// The space after each letter of a label.
pub(super) const LETTER_SPACING: f32 = 0.8;

/// How a row is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lit {
    Plain,
    /// Under the pointer.
    Hovered,
    /// The keyboard's.
    Selected,
}

impl Lit {
    /// The keyboard's choice wins over the pointer's.
    pub(super) fn of(selected: bool, hovered: bool) -> Lit {
        match (selected, hovered) {
            (true, _) => Lit::Selected,
            (false, true) => Lit::Hovered,
            (false, false) => Lit::Plain,
        }
    }
}

/// A menu's card at `rect`: the dialog's colour, a faint edge.
pub(super) fn card(s: &mut Scene, ui: &UiColours, rect: Rect) {
    s.boxed(rect, ui.dialog, scene::over(ui.text.with_alpha(0.08), ui.dialog), 1.0, RADIUS);
}

/// Mark the visible rows along the right edge of the list.
pub(super) fn scroll_mark(s: &mut Scene, ui: &UiColours, list: Rect, visible: std::ops::Range<usize>, total: usize) {
    let shown = visible.len();
    if total <= shown {
        return;
    }
    let thumb = (list.h * shown as f32 / total as f32).max(16.0);
    let y = list.y + (list.h - thumb) * visible.start as f32 / (total - shown) as f32;
    s.rect(Rect::new(list.right() - 3.0, y, 3.0, thumb), ui.dialog_border, 1.5);
}

/// A row's fill at `rect` as it is `lit`.
pub(super) fn row(s: &mut Scene, ui: &UiColours, rect: Rect, lit: Lit) {
    let lift = match lit {
        Lit::Selected => 0.1,
        Lit::Hovered => 0.06,
        Lit::Plain => return,
    };
    s.rect(rect, scene::over(ui.text.with_alpha(lift), ui.dialog), ROW_RADIUS);
}

/// How wide the keycap of `words` is.
pub(super) fn keycap_width(look: &Look, fonts: &mut Fonts, words: &str) -> f32 {
    fonts.measure(Face::Mono, look.ui_size * 11.0 / 13.0, words) + 12.0
}

/// `words` on a quiet keycap whose right edge is at `at.x`, centred on
/// `at.y`: where it starts.
pub(super) fn keycap(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, words: &str) -> f32 {
    let ui = &look.theme.ui;
    let size = look.ui_size * 11.0 / 13.0;
    let w = keycap_width(look, fonts, words);
    let r = Rect::new(at.x - w, at.y - KEYCAP / 2.0, w, KEYCAP);
    s.rect(r, scene::over(ui.text.with_alpha(0.1), ui.dialog), 6.0);
    let b = scene::baseline(fonts, Face::Mono, size, r.y, r.h);
    let (face, colour, text) = (Face::Mono, ui.muted, look.show(Theirs::keys(words)));
    s.items.push(Item::Text { x: r.x + 6.0, baseline: b, face, size, spacing: 0.0, colour, text });
    r.x
}

/// `words` in small spaced capitals from `at`'s left, centred in its
/// height: how wide they are.
pub(super) fn label(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, words: impl Into<Shown>) -> f32 {
    let size = look.ui_size * 11.0 / 13.0;
    let b = scene::baseline(fonts, Face::UiSemibold, size, at.y, at.h);
    let (face, colour, text) = (Face::UiSemibold, look.theme.ui.label, words.into().to_uppercase());
    let width = fonts.measure_spaced(face, size, LETTER_SPACING, text.text());
    s.items.push(Item::Text { x: at.x, baseline: b, face, size, spacing: LETTER_SPACING, colour, text });
    width
}
