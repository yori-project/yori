//! The branch switcher's card, which has no board: as the
//! owner answered. Its own module as a card over
//! everything, apart from the changes view's two cards.

use super::sizes::Sizes;
use super::{branch_icon, text};
use crate::language::Theirs;
use crate::language::messages::changes;
use crate::model::layout::Rect;
use crate::model::switcher::{Kind, ROWS, Switcher};
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// The branch switcher's card, under `anchor` (the branch it was opened
/// from), over everything.
pub fn switcher(s: &mut Scene, sw: &Switcher, look: &Look, fonts: &mut Fonts, anchor: Rect) {
    let ui = &look.theme.ui;
    let z = Sizes::of(look);
    let (ww, wh) = s.size;
    s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::SwitcherOutside);
    let items = sw.items();
    let width = 320.0f32.min(ww - 16.0);
    let shown = items.len().clamp(1, ROWS);
    let row_h = 28.0;
    let height = 8.0 + 34.0 + 6.0 + shown as f32 * row_h + 8.0 + if sw.problem.is_some() { 24.0 } else { 0.0 };
    let x = anchor.x.min(ww - width - 8.0).max(8.0);
    let y =
        if anchor.bottom() + 4.0 + height < wh { anchor.bottom() + 4.0 } else { (anchor.y - 4.0 - height).max(8.0) };
    let card = Rect::new(x, y, width, height);
    s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 10.0);
    s.unnamed_area(card, Target::SwitcherCard);
    // The filter.
    let field = Rect::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, 34.0);
    s.boxed(field, ui.field, ui.accent, 1.0, 8.0);
    let (shown_text, colour) = if sw.filter.is_empty() {
        (look.show(changes::switch_hint()), ui.label)
    } else {
        (look.show(Theirs::typed(&sw.filter)), ui.text)
    };
    let shown_text = fonts.fit_shown(Face::Ui, z.base, shown_text, field.w - 34.0);
    let tw = if sw.filter.is_empty() { 0.0 } else { fonts.measure(Face::Ui, z.base, shown_text.text()) };
    branch_icon(s, field.x + 10.0 + 6.5, field.y + field.h / 2.0, 13.0, ui.label);
    text(s, fonts, Face::Ui, z.base, field.x + 30.0, field.y, field.h, colour, shown_text);
    if look.focused {
        s.rect(Rect::new((field.x + 31.0 + tw).round(), field.y + 8.0, 1.5, field.h - 16.0), ui.accent, 0.0);
    }
    let mut ry = field.bottom() + 6.0;
    if sw.branches.is_none() && sw.problem.is_none() {
        text(s, fonts, Face::Ui, z.small, card.x + 14.0, ry, row_h, ui.label, look.show(changes::listing()));
    }
    let first = sw.selected.saturating_sub(ROWS - 1);
    for (i, item) in items.iter().enumerate().skip(first).take(ROWS) {
        let r = Rect::new(card.x + 6.0, ry, card.w - 12.0, row_h);
        let target = Target::SwitcherItem(i);
        if i == sw.selected {
            s.rect(r, ui.selected, 7.0);
        } else if look.hover.as_ref() == Some(&target) {
            s.rect(r, ui.selected.with_alpha(0.5), 7.0);
        }
        let mid = r.y + r.h / 2.0;
        match item.kind {
            Kind::Current => s.dot(r.x + 12.0, mid, 6.0, ui.running),
            Kind::Create => {
                s.line((r.x + 8.0, mid), (r.x + 16.0, mid), 1.4, ui.accent);
                s.line((r.x + 12.0, mid - 4.0), (r.x + 12.0, mid + 4.0), 1.4, ui.accent);
            }
            _ => {}
        }
        let (face, colour) = match item.kind {
            Kind::Current => (Face::UiMedium, ui.text),
            Kind::Local => (Face::Mono, ui.secondary),
            Kind::Remote => (Face::Mono, ui.muted),
            Kind::Create => (Face::Ui, ui.accent),
        };
        let size = if face == Face::Mono { z.small } else { z.base };
        let meta = match item.kind {
            Kind::Current => Some(look.show(changes::checked_out())),
            Kind::Remote => Some(look.show(changes::remote())),
            _ => None,
        };
        let meta_w = meta.as_ref().map(|m| fonts.measure(Face::Ui, z.label, m.text()) + 8.0).unwrap_or(0.0);
        let label = fonts.fit_shown(face, size, look.languages.show(&item.label), (r.w - 28.0 - meta_w).max(0.0));
        text(s, fonts, face, size, r.x + 24.0, r.y, r.h, colour, label);
        if let Some(m) = meta {
            let mw = fonts.measure(Face::Ui, z.label, m.text());
            text(s, fonts, Face::Ui, z.label, r.right() - 8.0 - mw, r.y, r.h, ui.label, m);
        }
        s.hit_area(r, target, look.languages.show(&item.label));
        ry += row_h;
    }
    if let Some(p) = &sw.problem {
        let t = fonts.fit_shown(Face::Ui, z.small, look.languages.show(p), card.w - 28.0);
        text(s, fonts, Face::Ui, z.small, card.x + 14.0, card.bottom() - 30.0, 24.0, ui.needs_you_text, t);
    }
}
