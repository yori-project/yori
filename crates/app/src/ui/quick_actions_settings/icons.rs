//! Icon & colour picker (bundled glyph tiles, circular colour swatches,
//! custom SVG/PNG icons, and "+ Add SVG / PNG…") inside Settings → Quick actions.

use super::{Btn, Hit, SMALL_BTN, Tone, button_width, draw_button_with_tip, draw_section_label, shown_text};
use crate::model::layout::Rect;
use crate::model::quick_actions::{ChosenIcon, Glyph, QuickActionDraft, Tint};
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::quick_actions::{draw_glyph, draw_user_icon};
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

/// Draw the Icon & colour section (automatic-icon note for non-snippet/group
/// kinds, or glyph grid + circular colour swatches + custom icons).
pub(super) fn draw_icon_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let (x, width) = (area.x, area.w);
    let y = draw_section_label(c, "Icon & colour", x, area.y, width);
    if !draft.kind.has_icon_picker() {
        let what = if draft.target.is_empty() { draft.kind.label() } else { draft.target.as_str() };
        let note = format!("Automatic icon: uses {what}'s mark");
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().muted };
        c.text(Rect::new(x, y, width, 20.0), set, shown_text(c, note));
        return y + 22.0;
    }
    let y = draw_glyph_grid(c, draft, x, y, width) + 8.0;
    let y = draw_tint_swatches(c, draft, x, y, width) + 8.0;
    draw_custom_icons(c, w, draft, Rect::new(x, y, width, 0.0))
}

fn draw_glyph_grid(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let ui = c.ui();
    let tint_colour = draft.tint.colour(&c.look.theme.ui);
    let cell = 28.0;
    let (mut cx, mut cy) = (x, y);
    for &glyph in Glyph::ALL {
        if cx > x && cx + cell > x + width {
            cx = x;
            cy += cell + 4.0;
        }
        let at = Rect::new(cx, cy, cell, cell);
        let active = draft.icon == ChosenIcon::Glyph(glyph);
        let target = Target::QuickActionsSettings(Hit::Glyph(glyph));
        let hovered = c.look.hover.as_ref() == Some(&target);
        let (fill, border) = if active {
            (over(ui.accent.with_alpha(0.18), ui.pane), ui.accent.with_alpha(0.7))
        } else if hovered {
            (over(ui.text.with_alpha(0.08), ui.pane), ui.border)
        } else {
            (ui.field, ui.border)
        };
        c.s.boxed(at, fill, border, 1.0, 8.0);
        draw_glyph(
            c.s,
            glyph,
            Rect::new(at.x + 7.0, at.y + 7.0, 14.0, 14.0),
            if active { tint_colour } else { ui.secondary },
        );
        c.s.hit_area(at, target, shown_text(c, format!("Icon: {}", glyph.word())));
        cx += cell + 4.0;
    }
    cy + cell
}

fn draw_tint_swatches(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let ui = c.ui();
    let cell = 22.0;
    let (mut cx, mut cy) = (x, y);
    for &tint in Tint::ALL {
        if cx > x && cx + cell > x + width {
            cx = x;
            cy += cell + 6.0;
        }
        let at = Rect::new(cx, cy, cell, cell);
        let active = draft.tint == tint;
        let colour = tint.colour(&c.look.theme.ui);
        if active {
            c.s.boxed(at, colour, ui.text, 2.0, cell / 2.0);
        } else {
            c.s.rect(at.inset(2.0, 2.0, 2.0, 2.0), colour, (cell - 4.0) / 2.0);
        }
        c.s.hit_area(
            at,
            Target::QuickActionsSettings(Hit::Tint(tint)),
            shown_text(c, format!("Tint: {}", tint.word())),
        );
        cx += cell + 6.0;
    }
    cy + cell
}

fn draw_custom_icons(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let (x, width) = (area.x, area.w);
    let (mut cx, mut cy) = (x, area.y);
    let ui = c.ui();
    for icon in &w.quick_actions.icons {
        let cell = 30.0;
        if cx > x && cx + cell > x + width {
            cx = x;
            cy += cell + 5.0;
        }
        let at = Rect::new(cx, cy, cell, cell);
        let active = draft.icon == ChosenIcon::File(icon.file.clone());
        let (fill, border) = if active {
            (over(ui.accent.with_alpha(0.18), ui.pane), ui.accent.with_alpha(0.7))
        } else {
            (ui.field, ui.border)
        };
        c.s.boxed(at, fill, border, 1.0, 8.0);
        draw_user_icon(c, &icon.icon, Rect::new(at.x + 7.0, at.y + 7.0, 16.0, 16.0), false);
        c.s.hit_area(
            at,
            Target::QuickActionsSettings(Hit::CustomIcon(icon.file.clone())),
            shown_text(c, format!("Custom icon: {}", icon.file)),
        );
        cx += cell + 5.0;
    }
    let add_w = button_width(c, "+ Add SVG / PNG…");
    if cx > x && cx + add_w > x + width {
        cx = x;
        cy += 34.0;
    }
    draw_button_with_tip(
        c,
        Rect::new(cx, cy, add_w, SMALL_BTN + 4.0),
        Btn { label: "+ Add SVG / PNG…", tip: "Add SVG or PNG icon", hit: Hit::AddIconFile, tone: Tone::Subtle },
    );
    cy + SMALL_BTN + 4.0
}
