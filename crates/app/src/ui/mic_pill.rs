//! Top-bar global microphone control, embedded inside the right end of the
//! Jump anywhere (`⌘K`) search box. Visible whenever any remote machine
//! supports `"mic"` or the mic is active.

use super::panebar::icons::mic_icon;
use super::scene::{Item, Look, Scene, Target, baseline, over, size};
use super::text::{Face, Fonts};
use crate::language::messages::mic as msg;
use crate::language::{Said, Theirs};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
use crate::model::mic::{MicHit, MicState, UnavailableReason};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;

const PAD_X: f32 = 8.0;
const ICON: f32 = 13.0;
const DOT: f32 = 6.0;
const METER_W: f32 = 14.0;
const MAX_LABEL_W: f32 = 170.0;

/// Planned top-bar global mic segment rendered inside the Jump anywhere search box.
pub(crate) struct MicPillPlan {
    pub visible: bool,
    pub state: MicState,
    pub label: String,
    pub tip: Said,
    pub level: f32,
    pub width: f32,
    /// Extra width added to the search box (1 px divider + mic segment width).
    pub reserved: f32,
}

/// Plan the global top-bar mic segment for `w`.
pub(crate) fn plan(w: &Workspace, look: &Look, fonts: &mut Fonts) -> MicPillPlan {
    if !w.show_mic_pill() {
        return hidden();
    }
    let state = w.mic_global_state();
    let label = pill_label(w, look, &state);
    let tip = with_keys(state_tip(w, &state), w.keymap.label(Command::MicToggle));
    let text_size = look.ui_size * 11.5 / 13.0;
    let label_w =
        if label.is_empty() { 0.0 } else { fonts.measure(Face::UiMedium, text_size, &label).min(MAX_LABEL_W) };
    let meter = if matches!(state, MicState::Live) { 6.0 + METER_W } else { 0.0 };
    let dot = if status_dot_colour(look, &state).is_some() { DOT + 5.0 } else { 0.0 };
    let text_gap = if label_w > 0.0 { 6.0 } else { 0.0 };
    let width = (2.0 * PAD_X + dot + ICON + text_gap + label_w + meter).ceil().max(size::TAB);
    MicPillPlan { visible: true, state, label, tip, level: w.mic.level, width, reserved: 1.0 + width }
}

/// Slot inside the Jump anywhere search box where the mic control is drawn.
pub(crate) struct InlineMicSlot {
    pub rect: Rect,
    pub radius: f32,
}

/// Draw `plan` (with its leading 1 px divider) inside the right end of the
/// Jump anywhere search box at `slot`.
pub(crate) fn draw_inline(s: &mut Scene, look: &Look, fonts: &mut Fonts, plan: &MicPillPlan, slot: InlineMicSlot) {
    let InlineMicSlot { rect, radius } = slot;
    if !plan.visible || plan.width <= 0.0 {
        return;
    }
    let ui = &look.theme.ui;
    s.rect(Rect::new((rect.x - 1.0).round(), rect.y + 5.0, 1.0, (rect.h - 10.0).max(8.0)), ui.border, 0.0);
    draw_control(s, look, fonts, plan, InlineMicSlot { rect, radius });
}

pub(super) fn draw_standalone(s: &mut Scene, look: &Look, fonts: &mut Fonts, plan: &MicPillPlan, rect: Rect) {
    let (fill, border, radius) = super::chrome::jump_style(s, look, rect);
    s.boxed(rect, fill, border, 1., radius);
    draw_control(s, look, fonts, plan, InlineMicSlot { rect, radius });
}

fn draw_control(s: &mut Scene, look: &Look, fonts: &mut Fonts, plan: &MicPillPlan, slot: InlineMicSlot) {
    let InlineMicSlot { rect, radius } = slot;
    let target = Target::Mic(MicHit::TopPill);
    let hovered = look.hover.as_ref() == Some(&target);
    let (fill, fg) = inline_colours(look, &plan.state, hovered);
    if let Some(bg) = fill {
        let inset = Rect::new(rect.x + 2.0, rect.y + 2.0, (rect.w - 4.0).max(0.0), (rect.h - 4.0).max(0.0));
        s.rect(inset, bg, (radius - 2.0).max(2.0));
    }

    let mid = rect.y + rect.h / 2.0;
    let mut x = rect.x + PAD_X;
    if let Some(dot_colour) = status_dot_colour(look, &plan.state) {
        s.dot(x + DOT / 2.0, mid, DOT, dot_colour);
        x += DOT + 5.0;
    }
    mic_icon(s, x + ICON / 2.0, mid, ICON, fg);
    x += ICON;
    if !plan.label.is_empty() {
        x = draw_pill_label(s, look, fonts, &plan.label, (x + 6.0, rect, fg));
    }
    if matches!(plan.state, MicState::Live) {
        draw_mini_meter(s, x + 6.0, mid, plan.level, look.theme.ui.accent);
    }
    s.hit_area(rect, target, look.show(plan.tip.clone()));
}

fn draw_pill_label(s: &mut Scene, look: &Look, fonts: &mut Fonts, label: &str, at: (f32, Rect, Rgba)) -> f32 {
    let (x, rect, fg) = at;
    let text_size = look.ui_size * 11.5 / 13.0;
    let base = baseline(fonts, Face::UiMedium, text_size, rect.y, rect.h);
    let fitted = fonts.fit_shown(Face::UiMedium, text_size, look.show(Said::AsSent(label.to_string())), MAX_LABEL_W);
    let used = fonts.measure(Face::UiMedium, text_size, fitted.text());
    s.items.push(Item::Text {
        x,
        baseline: base,
        face: Face::UiMedium,
        size: text_size,
        spacing: 0.0,
        colour: fg,
        text: fitted,
    });
    x + used
}

fn inline_colours(look: &Look, state: &MicState, hovered: bool) -> (Option<Rgba>, Rgba) {
    let ui = &look.theme.ui;
    match state {
        MicState::Live => (Some(over(ui.accent.with_alpha(if hovered { 0.30 } else { 0.22 }), ui.window)), ui.text),
        MicState::Starting | MicState::Reconnecting => {
            (Some(over(ui.bar_needs_you.with_alpha(0.20), ui.window)), ui.text)
        }
        MicState::Paused(_) | MicState::LiveElsewhere => (hovered.then_some(ui.selected), ui.secondary),
        MicState::PermissionNeeded | MicState::Failed(_) => {
            (Some(over(ui.bar_removed.with_alpha(0.20), ui.window)), ui.text)
        }
        _ => (hovered.then_some(ui.selected), if hovered { ui.text } else { ui.muted }),
    }
}

fn status_dot_colour(look: &Look, state: &MicState) -> Option<Rgba> {
    let ui = &look.theme.ui;
    match state {
        MicState::Live | MicState::ListeningMuted => Some(ui.accent),
        MicState::Reconnecting => Some(ui.bar_needs_you),
        _ => None,
    }
}

/// Three tiny level bars beside the live mic pill (quiet visual cue, zero jitter).
pub(crate) fn draw_mini_meter(s: &mut Scene, x: f32, mid: f32, level: f32, colour: Rgba) {
    let clamped = (level * 2.5).clamp(0.0, 1.0);
    let heights = [4.0 + clamped * 6.0, 5.0 + clamped * 8.0, 4.0 + clamped * 5.0];
    for (i, h) in heights.iter().enumerate() {
        let bx = x + i as f32 * 4.5;
        let alpha = if clamped > 0.05 { 0.9 } else { 0.35 };
        s.rect(Rect::new(bx, mid - h / 2.0, 2.5, *h), colour.with_alpha(alpha), 1.0);
    }
}

pub(super) fn hidden() -> MicPillPlan {
    MicPillPlan {
        visible: false,
        state: MicState::Off,
        label: String::new(),
        tip: Said::AsSent(String::new()),
        level: 0.0,
        width: 0.0,
        reserved: 0.0,
    }
}

fn pill_label(w: &Workspace, look: &Look, state: &MicState) -> String {
    match state {
        MicState::Live => {
            let target = w.mic_target_label().unwrap_or_else(|| "remote".into());
            look.show(msg::live(Theirs::name(target))).text().to_string()
        }
        MicState::Starting => look.show(msg::starting()).text().to_string(),
        MicState::Reconnecting => look.show(msg::reconnecting()).text().to_string(),
        MicState::Paused(reason) => look.show(reason.label()).text().to_string(),
        MicState::PermissionNeeded => look.show(msg::permission_needed()).text().to_string(),
        MicState::OtherLive { name, .. } => look.show(msg::other_live(Theirs::name(name))).text().to_string(),
        _ => String::new(),
    }
}

/// Shared tooltip text for both the top-bar global mic pill and pane-bar mic button.
pub(crate) fn state_tip(w: &Workspace, state: &MicState) -> Said {
    match state {
        MicState::Off => msg::off().into(),
        MicState::Starting => msg::starting().into(),
        MicState::Live => live_tip_with_hints(w),
        MicState::Reconnecting => msg::reconnecting().into(),
        MicState::Paused(r) => r.label(),
        other => inactive_state_tip(other),
    }
}

fn inactive_state_tip(state: &MicState) -> Said {
    match state {
        MicState::LiveElsewhere => msg::live_elsewhere().into(),
        MicState::OtherLive { name, .. } => msg::other_live(Theirs::name(name)).into(),
        MicState::ListeningMuted => msg::listening_muted().into(),
        MicState::PermissionNeeded => msg::permission_needed().into(),
        MicState::Failed(why) => msg::failed(Theirs::error(why)).into(),
        MicState::Unavailable(UnavailableReason::OlderDaemon) => msg::unavailable_daemon().into(),
        MicState::Unavailable(UnavailableReason::OlderTerminal) => msg::unavailable_terminal().into(),
        _ => msg::off().into(),
    }
}

fn live_tip_with_hints(w: &Workspace) -> Said {
    let target = w.mic_target_label().unwrap_or_else(|| "remote".into());
    let mut text = w.languages.show(&msg::live(Theirs::name(target)).into()).text().to_string();
    let (alsa_missing, shared_editors) = w.mic.active_hints();
    if alsa_missing {
        text.push_str(" — ");
        text.push_str(w.languages.show(&msg::alsa_hint().into()).text());
    }
    if shared_editors {
        text.push_str(" — ");
        text.push_str(w.languages.show(&msg::shared_editors_note().into()).text());
    }
    Said::AsSent(text)
}
