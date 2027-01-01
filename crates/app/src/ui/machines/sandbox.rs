//! Inline Trust protection (Mac Sandbox) section inside `This machine`'s card
//! in Settings → Machines (M10j).
//!
//! When disabled, renders as a single compact toggle row matching `Reach from
//! anywhere`. Once enabled (or while starting/running/showing an error), expands
//! inline inside the same `This machine` card to reveal sidebar visibility,
//! network policy, Rosetta 2, project folder mounts, clone-into-VM, and reset
//! controls.

use super::relay::draw_switch;
use super::sandbox_folders::{draw_action_button, draw_clone_section, draw_feedback, draw_mounts_section};
use super::{BUTTON, Ink, LABEL, LINE, ROW, WIDE, text};
use crate::language::messages::sandbox as msg;
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::sandbox::{HostVisibility, NetworkMode, SandboxHit, SandboxPhase, progress_fraction};
use crate::model::workspace::Workspace;
use crate::ui::progress::draw_progress_bar;
use crate::ui::scene::{Look, Target, over};
use crate::ui::sidebar::icons::{secure_computer_icon, spinner};
use crate::ui::text::{Face, Fonts};
use std::time::Instant;

const PILL_GAP: f32 = 6.0;
const SWITCH: (f32, f32) = (42.0, 24.0);
const TITLE_H: f32 = 20.0;
const WORDS_H: f32 = 17.0;
const ABOVE: f32 = 10.0;

/// Layout and drawing context shared by all rows inside the Trust protection section.
pub(super) struct CardCtx<'a, 'b> {
    pub(super) ink: &'b mut Ink<'a>,
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) value_x: f32,
    pub(super) narrow: bool,
    pub(super) small: f32,
}

/// Whether Trust protection is supported on this host.
pub(super) fn visible(w: &Workspace) -> bool {
    w.sandbox.supported
}

/// Height of the inline Trust protection section at inner card width `inner`.
pub(super) fn sandbox_section_height(w: &Workspace, look: &Look, fonts: &mut Fonts, inner: f32) -> f32 {
    if !visible(w) {
        return 0.0;
    }
    let words_size = look.ui_size * 12.5 / 13.0;
    let words_w = (inner - SWITCH.0 - 16.0).max(0.0);
    let help_lines = fonts.wrap(Face::Ui, words_size, &look.show(msg::subtitle()), words_w).len();
    let header_h = ABOVE + 1.0 + ABOVE + (TITLE_H + 3.0 + help_lines as f32 * WORDS_H).max(SWITCH.1 + 2.0);
    if !w.sandbox.is_expanded() {
        return header_h + 8.0;
    }
    expanded_section_height(w, header_h, inner)
}

fn expanded_section_height(w: &Workspace, header_h: f32, inner: f32) -> f32 {
    let extra_label = if inner < WIDE { LINE } else { 0.0 };
    let primary_fb = if w.sandbox.feedback.is_some() || w.sandbox.restart_needed { LINE + 4.0 } else { 0.0 };
    let secondary_fb = if w.sandbox.secondary_feedback().is_some() { LINE + 4.0 } else { 0.0 };
    let feedback_h = primary_fb + secondary_fb;
    if !w.sandbox.snapshot_received {
        return header_h + 44.0 + (ROW + extra_label + 6.0) + feedback_h + 8.0;
    }
    let mounts_rows = w.sandbox.mount_list_row_count() as f32 * ROW;
    let footer_h = if w.sandbox.confirm_reset { 2.0 * LINE + ROW + 12.0 } else { BUTTON + 10.0 };
    let progress_h = if w.sandbox.is_working() { 14.0 } else { 0.0 };
    let net_note_h = if w.sandbox.has_effective_network_note() { LINE } else { 0.0 };
    header_h
        + 44.0
        + progress_h
        + (ROW + extra_label + 6.0) * 3.0
        + net_note_h
        + (BUTTON + 10.0 + mounts_rows + 8.0)
        + (BUTTON + 2.0 + LINE + 6.0)
        + feedback_h
        + footer_h
        + 4.0
}

/// Draw the inline Trust protection section inside `This machine`'s card.
pub(super) fn draw_sandbox_section(mut ink: Ink, (left, right): (f32, f32), y: f32) {
    if !visible(ink.w) {
        return;
    }
    let inner = right - left;
    let narrow = inner < WIDE;
    let small = ink.look.ui_size * 12.0 / 13.0;
    let value_x = if narrow { left } else { left + LABEL };

    let mut ctx = CardCtx { ink: &mut ink, left, right, value_x, narrow, small };
    let mut cy = draw_toggle_header(&mut ctx, y, inner);
    if !ctx.ink.w.sandbox.is_expanded() {
        return;
    }
    cy = draw_status_and_actions(&mut ctx, cy + 10.0) + 8.0;
    cy = draw_visibility_row(&mut ctx, cy);
    if !ctx.ink.w.sandbox.snapshot_received {
        let _ = super::sandbox_folders::draw_feedback(&mut ctx, cy);
        return;
    }
    cy = draw_network_row(&mut ctx, cy);
    cy = draw_rosetta_row(&mut ctx, cy);
    cy += 6.0;
    cy = draw_mounts_section(&mut ctx, cy);
    cy = draw_clone_section(&mut ctx, cy);
    cy = draw_feedback(&mut ctx, cy);
    draw_reset_footer(&mut ctx, cy);
}

fn draw_toggle_header(ctx: &mut CardCtx, mut y: f32, inner: f32) -> f32 {
    let divider = ctx.ink.look.theme.ui.divider;
    y += ABOVE;
    ctx.ink.s.rect(Rect::new(ctx.left, y, inner, 1.0), divider, 0.0);
    y += 1.0 + ABOVE;

    let switch_on = ctx.ink.w.sandbox.is_stoppable();
    let icon_colour = if !ctx.ink.w.sandbox.snapshot_received {
        ctx.ink.look.theme.ui.label
    } else if ctx.ink.w.sandbox.is_running() {
        ctx.ink.look.theme.ui.running
    } else if switch_on {
        ctx.ink.look.theme.ui.accent
    } else {
        ctx.ink.look.theme.ui.label
    };
    secure_computer_icon(ctx.ink.s, ctx.left, y + 2.0, 16.0, icon_colour);

    let title_size = ctx.ink.look.ui_size * 14.0 / 13.0;
    let title = ctx.ink.look.show(msg::heading());
    let text_colour = ctx.ink.look.theme.ui.text;
    text(ctx.ink.s, ctx.ink.fonts, Face::UiSemibold, title_size, ctx.left + 22.0, y, TITLE_H, text_colour, title);

    let sw_rect = Rect::new(ctx.right - SWITCH.0, y + 2.0, SWITCH.0, SWITCH.1);
    let indeterminate = !ctx.ink.w.sandbox.snapshot_received
        || matches!(ctx.ink.w.sandbox.phase, SandboxPhase::SupervisorUnreachable | SandboxPhase::Unknown);
    let enabled = !indeterminate && !ctx.ink.w.sandbox.busy;
    if indeterminate {
        draw_indeterminate_switch(ctx.ink.s, ctx.ink.look, sw_rect);
    } else {
        draw_switch(ctx.ink.s, ctx.ink.look, sw_rect, switch_on, enabled);
    }
    if enabled {
        let hit_label = ctx.ink.look.show(msg::enabled());
        let hit = if switch_on { SandboxHit::Stop } else { SandboxHit::Start };
        ctx.ink.s.hit_area(sw_rect, Target::Sandbox(hit), hit_label);
    }

    let words_size = ctx.ink.look.ui_size * 12.5 / 13.0;
    let words_w = (inner - SWITCH.0 - 16.0).max(0.0);
    let subtitle = ctx.ink.look.show(msg::subtitle());
    let lines = ctx.ink.fonts.wrap(Face::Ui, words_size, &subtitle, words_w);
    let label_colour = ctx.ink.look.theme.ui.label;
    let mut ly = y + TITLE_H + 3.0;
    for line in &lines {
        text(ctx.ink.s, ctx.ink.fonts, Face::Ui, words_size, ctx.left, ly, WORDS_H, label_colour, line.clone());
        ly += WORDS_H;
    }
    (y + (TITLE_H + 3.0 + lines.len() as f32 * WORDS_H).max(SWITCH.1 + 2.0)).max(ly)
}

fn draw_status_and_actions(ctx: &mut CardCtx, y: f32) -> f32 {
    let working = ctx.ink.w.sandbox.snapshot_received && ctx.ink.w.sandbox.is_working();
    let now = Instant::now();
    if working {
        spinner(ctx.ink.s, ctx.left + 6.0, y + 13.0, 12.0, ctx.ink.look.theme.ui.accent, now);
    } else {
        let dot_colour = status_dot_colour(ctx.ink.w, ctx.ink.look);
        ctx.ink.s.rect(Rect::new(ctx.left, y + 9.0, 8.0, 8.0), dot_colour, 4.0);
    }
    let status = status_label(ctx.ink.w, ctx.ink.look);
    let actions_x = draw_action_buttons(ctx, y);
    let text_x = ctx.left + if working { 20.0 } else { 16.0 };
    let max_w = (actions_x - text_x - 8.0).max(40.0);
    let fit = ctx.ink.fonts.fit(Face::Ui, ctx.small, status.text(), max_w);
    let shown = ctx.ink.look.show(Theirs::typed(fit));
    let label_colour = if working { ctx.ink.look.theme.ui.text } else { ctx.ink.look.theme.ui.secondary };
    text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, text_x, y, 26.0, label_colour, shown);
    if working {
        let bar = Rect::new(ctx.left, y + 26.0, (ctx.right - ctx.left).max(40.0), 6.0);
        let frac = ctx.ink.w.sandbox.progress.as_ref().and_then(progress_fraction);
        draw_progress_bar(ctx.ink.s, bar, &ctx.ink.look.theme.ui, frac, now);
        return y + 26.0 + 14.0;
    }
    y + 26.0
}

fn is_editable(w: &Workspace) -> bool {
    w.sandbox.snapshot_received && !w.sandbox.busy
}

fn draw_action_buttons(ctx: &mut CardCtx, y: f32) -> f32 {
    if !ctx.ink.w.sandbox.snapshot_received {
        return ctx.right;
    }
    let editable = is_editable(ctx.ink.w);
    let mut bx = ctx.right;
    if matches!(
        ctx.ink.w.sandbox.phase,
        SandboxPhase::Error | SandboxPhase::IdentityMismatch | SandboxPhase::RecoveryRequired
    ) {
        let repair = ctx.ink.look.show(msg::repair_image());
        let rb = draw_action_button(
            ctx,
            (bx, y),
            repair,
            editable.then_some(Target::Sandbox(SandboxHit::RepairImage)),
            false,
        );
        bx = rb.x - PILL_GAP;
    }
    if ctx.ink.w.sandbox.phase == SandboxPhase::SupervisorUnreachable {
        let stop = ctx.ink.look.show(msg::stop());
        let sb = draw_action_button(ctx, (bx, y), stop, editable.then_some(Target::Sandbox(SandboxHit::Stop)), false);
        bx = sb.x - PILL_GAP;
    }
    if ctx.ink.w.sandbox.restart_needed && ctx.ink.w.sandbox.is_running() {
        let restart = ctx.ink.look.show(msg::restart());
        let rb =
            draw_action_button(ctx, (bx, y), restart, editable.then_some(Target::Sandbox(SandboxHit::Restart)), false);
        bx = rb.x - PILL_GAP;
    }
    bx
}

fn draw_reset_footer(ctx: &mut CardCtx, y: f32) {
    if ctx.ink.w.sandbox.confirm_reset {
        let _ = draw_reset_confirm(ctx, y + 6.0);
        return;
    }
    let reset = ctx.ink.look.show(msg::reset());
    let target = is_editable(ctx.ink.w).then_some(Target::Sandbox(SandboxHit::AskReset));
    let _ = draw_action_button(ctx, (ctx.right, y + 8.0), reset, target, false);
}

fn draw_reset_confirm(ctx: &mut CardCtx, y: f32) -> f32 {
    let warn_colour = ctx.ink.look.theme.ui.needs_you_text;
    let warning = ctx.ink.look.show(msg::reset_warning());
    let lines = ctx.ink.fonts.wrap(Face::Ui, ctx.small, &warning, (ctx.right - ctx.left).max(80.0));
    let mut ly = y;
    for line in lines.iter().take(2) {
        text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, ly, LINE, warn_colour, line.clone());
        ly += LINE;
    }
    let row_y = y + 2.0 * LINE;
    let cancel = ctx.ink.look.show(msg::cancel());
    let cancel_btn = draw_action_button(
        ctx,
        (ctx.right, row_y + 1.0),
        cancel,
        Some(Target::Sandbox(SandboxHit::CancelReset)),
        false,
    );
    let confirm = ctx.ink.look.show(msg::confirm_reset());
    let confirm_target = is_editable(ctx.ink.w).then_some(Target::Sandbox(SandboxHit::ConfirmReset));
    let _ = draw_action_button(ctx, (cancel_btn.x - PILL_GAP, row_y + 1.0), confirm, confirm_target, true);
    row_y + ROW
}

fn draw_indeterminate_switch(s: &mut crate::ui::scene::Scene, look: &Look, at: Rect) {
    let ui = &look.theme.ui;
    let knob = (at.h - 4.0).max(8.0);
    s.rect(at, ui.selected.with_alpha(0.6), at.h / 2.0);
    s.rect(
        Rect::new(at.x + (at.w - knob) / 2.0, at.y + (at.h - knob) / 2.0, knob, knob),
        ui.label.with_alpha(0.5),
        knob / 2.0,
    );
}

fn is_awaiting_snapshot(w: &Workspace) -> bool {
    !w.sandbox.snapshot_received && !w.sandbox.watch_stopped && w.sandbox.supported
}

fn status_dot_colour(w: &Workspace, look: &Look) -> crate::model::theme::Rgba {
    let ui = &look.theme.ui;
    if is_awaiting_snapshot(w) {
        return ui.muted;
    }
    match w.sandbox.phase {
        SandboxPhase::Running => ui.running,
        SandboxPhase::Starting | SandboxPhase::Authenticating | SandboxPhase::Stopping | SandboxPhase::ImageMissing => {
            ui.accent
        }
        SandboxPhase::Error
        | SandboxPhase::IdentityMismatch
        | SandboxPhase::SupervisorUnreachable
        | SandboxPhase::RecoveryRequired => ui.needs_you,
        SandboxPhase::Off | SandboxPhase::Unsupported | SandboxPhase::Unknown => ui.muted,
    }
}

fn status_label(w: &Workspace, look: &Look) -> Shown {
    if is_awaiting_snapshot(w) {
        return look.show(msg::feedback_reconnecting());
    }
    if let Some(prog) = &w.sandbox.progress {
        return look.show(Theirs::typed(prog.label.as_str()));
    }
    match w.sandbox.phase {
        SandboxPhase::Running => super::sandbox_folders::running_status_label(w, look),
        SandboxPhase::Starting | SandboxPhase::Authenticating => look.show(msg::starting()),
        SandboxPhase::Stopping => look.show(msg::stopping()),
        SandboxPhase::ImageMissing => look.show(msg::image_missing()),
        SandboxPhase::Error
        | SandboxPhase::IdentityMismatch
        | SandboxPhase::SupervisorUnreachable
        | SandboxPhase::RecoveryRequired => {
            let text = if w.sandbox.detail.is_empty() { "error" } else { w.sandbox.detail.as_str() };
            look.show(Theirs::typed(text))
        }
        SandboxPhase::Off | SandboxPhase::Unsupported => look.show(msg::off()),
        SandboxPhase::Unknown => look.show(msg::phase_unknown()),
    }
}

fn draw_row_label(ctx: &mut CardCtx, y: f32, label: Shown) -> f32 {
    let h = if ctx.narrow { LINE } else { ROW };
    let colour = ctx.ink.look.theme.ui.label;
    text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, h, colour, label);
    if ctx.narrow { y + LINE } else { y }
}

fn draw_visibility_row(ctx: &mut CardCtx, y: f32) -> f32 {
    let row_y = draw_row_label(ctx, y, ctx.ink.look.show(msg::visibility()));
    let mut cx = ctx.value_x;
    for (vis, label) in
        [(HostVisibility::Both, msg::visibility_both()), (HostVisibility::SandboxOnly, msg::visibility_sandbox_only())]
    {
        let active = ctx.ink.w.sandbox.visibility == vis;
        let shown = ctx.ink.look.show(label);
        cx = draw_pill(ctx, (cx, row_y + 1.0), shown, active, Some(Target::Sandbox(SandboxHit::Visibility(vis))));
    }
    row_y + ROW + 6.0
}

fn draw_network_row(ctx: &mut CardCtx, y: f32) -> f32 {
    let row_y = draw_row_label(ctx, y, ctx.ink.look.show(msg::network()));
    let editable = is_editable(ctx.ink.w);
    let mut cx = ctx.value_x;
    for (mode, label) in [
        (NetworkMode::Internet, msg::network_internet()),
        (NetworkMode::Offline, msg::network_offline()),
        (NetworkMode::Full, msg::network_full()),
    ] {
        let active = ctx.ink.w.sandbox.config.network == mode;
        let shown = ctx.ink.look.show(label);
        let target = editable.then_some(Target::Sandbox(SandboxHit::Network(mode)));
        cx = draw_pill(ctx, (cx, row_y + 1.0), shown, active, target);
    }
    let next_y = row_y + ROW + 6.0;
    super::sandbox_folders::draw_effective_network_note(ctx, row_y + ROW + 2.0, next_y)
}

fn draw_rosetta_row(ctx: &mut CardCtx, y: f32) -> f32 {
    let row_y = draw_row_label(ctx, y, ctx.ink.look.show(msg::rosetta()));
    let on = ctx.ink.w.sandbox.config.rosetta;
    let shown = ctx.ink.look.show(if on { msg::on() } else { msg::off() });
    let target = is_editable(ctx.ink.w).then_some(Target::Sandbox(SandboxHit::SetRosetta(!on)));
    let _ = draw_pill(ctx, (ctx.value_x, row_y + 1.0), shown, on, target);
    row_y + ROW + 6.0
}

fn draw_pill(ctx: &mut CardCtx, (x, y): (f32, f32), label: Shown, active: bool, target: Option<Target>) -> f32 {
    let ui = &ctx.ink.look.theme.ui;
    let w = ctx.ink.fonts.measure(Face::UiMedium, ctx.small, label.text()) + 18.0;
    let r = Rect::new(x, y, w, BUTTON);
    let hovered = target.is_some() && ctx.ink.look.hover.as_ref() == target.as_ref();
    let (fill, colour) = if target.is_none() {
        (if active { ui.accent.with_alpha(0.12) } else { ui.selected.with_alpha(0.45) }, ui.muted)
    } else if active {
        (ui.accent.with_alpha(0.22), ui.text)
    } else if hovered {
        (ui.selected, ui.text)
    } else {
        (over(ui.text.with_alpha(0.08), ui.pane), ui.secondary)
    };
    ctx.ink.s.rect(r, fill, r.h / 2.0);
    text(ctx.ink.s, ctx.ink.fonts, Face::UiMedium, ctx.small, r.x + 9.0, r.y, r.h, colour, label.clone());
    if let Some(target) = target {
        ctx.ink.s.hit_area(r, target, label);
    }
    r.right() + PILL_GAP
}
