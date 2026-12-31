//! Agent presence pill (`● Agent driving` + `Stop`) and inline per-pane
//! consent banner (`Allow` / `Deny`) drawn inside embedded Browser panes.

use super::canvas::Canvas;
use super::scene::{Item, Target, baseline, over};
use super::text::Face;
use crate::language::messages::browser as words;
use crate::language::{Shown, Theirs};
use crate::model::browser::agent::AgentConsent;
use crate::model::browser::manifest::ExpiryState;
use crate::model::browser::{BrowserPane, Hit};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;

const GAP: f32 = 6.0;
const PAD: f32 = 10.0;

/// Draw the compact `● Agent driving` pill + `Stop` button on the right side
/// of the toolbar when an agent holds live consent; returns the new right edge
/// available for the address bar.
pub(super) fn draw_driving_controls(c: &mut Canvas, b: &BrowserPane, right: f32, cy: f32) -> f32 {
    if !b.agent.is_driving() {
        return right;
    }
    let ui = c.ui();
    let sz = c.look.ui_size * 11.5 / 13.0;
    let stop_lbl = c.look.show(words::agent_stop());
    let stop_w = c.fonts.measure(Face::UiSemibold, sz, stop_lbl.text()) + 16.0;
    let stop_at = Rect::new(right - stop_w, cy - 11.0, stop_w, 22.0);
    draw_pill_btn(c, stop_at, stop_lbl, Hit::AgentStop(b.pane), ui.unreachable, ui.text_on_accent);

    let drive_lbl = c.look.show(words::agent_driving());
    let drive_w = c.fonts.measure(Face::UiSemibold, sz, drive_lbl.text()) + 24.0;
    let drive_at = Rect::new(stop_at.x - GAP - drive_w, cy - 11.0, drive_w, 22.0);
    c.s.rect(drive_at, over(ui.accent.with_alpha(0.16), ui.pane), 11.0);
    c.s.rect(Rect::new(drive_at.x + 8.0, cy - 3.0, 6.0, 6.0), ui.accent, 3.0);
    c.s.items.push(Item::Text {
        x: drive_at.x + 18.0,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, drive_at.y, drive_at.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: ui.accent,
        text: drive_lbl,
    });
    drive_at.x - GAP
}

/// Draw the inline per-pane consent strip below the toolbar when `Pending`.
pub(super) fn draw_consent_banner(c: &mut Canvas, b: &BrowserPane, rect: Rect) {
    let AgentConsent::Pending { caller_terminal, .. } = &b.agent else { return };
    let look = c.look.personal_panel(c.s, rect);
    let c = &mut Canvas { s: c.s, look: &look, fonts: c.fonts };
    let ui = c.ui();
    let sz = c.look.ui_size * 12.0 / 13.0;
    c.s.rect(rect, over(ui.accent.with_alpha(0.10), ui.pane), 0.0);
    c.s.rect(Rect::new(rect.x, rect.bottom() - 1.0, rect.w, 1.0), ui.pane_bar_border, 0.0);

    let cy = rect.y + rect.h / 2.0;
    let deny_lbl = c.look.show(words::agent_deny());
    let deny_w = c.fonts.measure(Face::UiSemibold, sz, deny_lbl.text()) + 18.0;
    let deny_at = Rect::new(rect.right() - PAD - deny_w, cy - 11.0, deny_w, 22.0);

    let allow_lbl = c.look.show(words::agent_allow());
    let allow_w = c.fonts.measure(Face::UiSemibold, sz, allow_lbl.text()) + 18.0;
    let allow_at = Rect::new(deny_at.x - GAP - allow_w, cy - 11.0, allow_w, 22.0);
    let max_w = allow_at.x - rect.x - PAD * 2.0;
    if max_w < 40.0 {
        return;
    }
    draw_pill_btn(c, deny_at, deny_lbl, Hit::AgentDeny(b.pane), over(ui.text.with_alpha(0.10), ui.pane), ui.text);
    draw_pill_btn(c, allow_at, allow_lbl, Hit::AgentAllow(b.pane), ui.accent, ui.text_on_accent);

    let prompt = c.look.show(words::agent_wants(Theirs::name(caller_terminal.as_str())));
    let fitted = c.fonts.fit_shown(Face::UiSemibold, sz, prompt, max_w);
    c.s.items.push(Item::Text {
        x: rect.x + PAD,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, rect.y, rect.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: ui.text,
        text: fitted,
    });
}

/// Draw the inline expiry warning strip below the toolbar when the browser
/// runtime is past `expires_at` or past its 14-day grace period (Q5).
pub(super) fn draw_expiry_banner(c: &mut Canvas, expiry: ExpiryState, rect: Rect) {
    let label = match expiry {
        ExpiryState::Fresh => return,
        ExpiryState::ExpiredWarning { days_until_block } => {
            c.look.show(words::expired_warning(Theirs::name(days_until_block.to_string())))
        }
        ExpiryState::PublicBlocked => c.look.show(words::expired_public_blocked()),
    };
    let ui = c.ui();
    let tint = if expiry.blocks_public() { ui.unreachable } else { ui.accent };
    c.s.rect(rect, over(tint.with_alpha(0.14), ui.pane), 0.0);
    c.s.rect(Rect::new(rect.x, rect.bottom() - 1.0, rect.w, 1.0), ui.pane_bar_border, 0.0);
    let sz = c.look.ui_size * 11.5 / 13.0;
    let fitted = c.fonts.fit_shown(Face::UiSemibold, sz, label, (rect.w - PAD * 2.0).max(40.0));
    c.s.items.push(Item::Text {
        x: rect.x + PAD,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, rect.y, rect.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: ui.text,
        text: fitted,
    });
}

fn draw_pill_btn(c: &mut Canvas, at: Rect, label: Shown, hit: Hit, fill: Rgba, text_colour: Rgba) {
    let sz = c.look.ui_size * 11.5 / 13.0;
    let target = Target::Browser(hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let bg = if hovered { fill } else { fill.with_alpha((f32::from(fill.a) / 255.0) * 0.88) };
    c.s.rect(at, bg, 6.0);
    let lw = c.fonts.measure(Face::UiSemibold, sz, label.text());
    c.s.items.push(Item::Text {
        x: at.x + (at.w - lw) / 2.0,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, at.y, at.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: text_colour,
        text: label.clone(),
    });
    c.s.hit_area(at, target, label);
}
