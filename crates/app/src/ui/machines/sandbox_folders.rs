//! Mount and clone-into-VM project folder controls inside the Settings →
//! Machines sandbox card, backed by the native OS folder picker.

use super::sandbox::CardCtx;
use super::{BUTTON, LINE, ROW, Rect, button, text};
use crate::language::messages::sandbox as msg;
use crate::language::{Shown, Theirs};
use crate::model::sandbox::{NetworkMode, SandboxFeedback, SandboxHit};
use crate::ui::scene::{Look, Target};
use crate::ui::text::Face;

pub(super) fn draw_mounts_section(ctx: &mut CardCtx, mut y: f32) -> f32 {
    let heading = ctx.ink.look.show(msg::mounts());
    let add_label = ctx.ink.look.show(msg::add_folder());
    let target = ctx.ink.w.sandbox_mount_target().map(|t| Target::Sandbox(SandboxHit::PickMount(t)));
    let btn = draw_action_button(ctx, (ctx.right, y), add_label, target, false);
    let label_colour = ctx.ink.look.theme.ui.label;
    let fit = ctx.ink.fonts.fit(Face::UiMedium, ctx.small, heading.text(), (btn.x - ctx.left - 8.0).max(40.0));
    let shown = ctx.ink.look.show(Theirs::typed(fit));
    text(ctx.ink.s, ctx.ink.fonts, Face::UiMedium, ctx.small, ctx.left, y, BUTTON, label_colour, shown);
    y += BUTTON + 4.0;
    y = draw_mount_list(ctx, y);
    y + 8.0
}

pub(super) fn draw_clone_section(ctx: &mut CardCtx, mut y: f32) -> f32 {
    let heading = ctx.ink.look.show(msg::clone_title());
    let clone_label = ctx.ink.look.show(msg::clone_folder());
    let target = ctx.ink.w.sandbox_clone_target().map(|t| Target::Sandbox(SandboxHit::PickClone(t)));
    let btn = draw_action_button(ctx, (ctx.right, y), clone_label, target, false);
    let label_colour = ctx.ink.look.theme.ui.label;
    let fit = ctx.ink.fonts.fit(Face::UiMedium, ctx.small, heading.text(), (btn.x - ctx.left - 8.0).max(40.0));
    let shown = ctx.ink.look.show(Theirs::typed(fit));
    text(ctx.ink.s, ctx.ink.fonts, Face::UiMedium, ctx.small, ctx.left, y, BUTTON, label_colour, shown);
    y += BUTTON + 2.0;
    let muted = ctx.ink.look.theme.ui.muted;
    let hint = ctx.ink.look.show(msg::clone_hint());
    text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, LINE, muted, hint);
    y + LINE + 6.0
}

pub(super) fn draw_action_button(
    ctx: &mut CardCtx,
    (right_x, y): (f32, f32),
    label: Shown,
    target: Option<Target>,
    primary: bool,
) -> crate::model::layout::Rect {
    if let Some(target) = target {
        return button(ctx.ink.s, ctx.ink.look, ctx.ink.fonts, right_x, y, label.clone(), target, label, primary);
    }
    let size = ctx.ink.look.ui_size * 12.0 / 13.0;
    let w = ctx.ink.fonts.measure(Face::UiMedium, size, label.text()) + 20.0;
    let rect = crate::model::layout::Rect::new(right_x - w, y, w, BUTTON);
    let ui = &ctx.ink.look.theme.ui;
    ctx.ink.s.rect(rect, ui.selected.with_alpha(0.5), rect.h / 2.0);
    text(ctx.ink.s, ctx.ink.fonts, Face::UiMedium, size, rect.x + 10.0, rect.y, rect.h, ui.muted, label);
    rect
}

fn draw_mount_list(ctx: &mut CardCtx, mut y: f32) -> f32 {
    let display = ctx.ink.w.sandbox.mount_display();
    if display.configured.is_empty() && display.removed_still_active.is_empty() && !display.unknown_live {
        let muted = ctx.ink.look.theme.ui.muted;
        let none = ctx.ink.look.show(msg::no_mounts());
        text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, ROW, muted, none);
        return y + ROW;
    }
    let editable = ctx.ink.w.sandbox.snapshot_received && !ctx.ink.w.sandbox.busy;
    let text_colour = ctx.ink.look.theme.ui.text;
    let accent = ctx.ink.look.theme.ui.accent;
    let pending_tag = ctx.ink.look.show(msg::mount_pending_restart());
    for (mount, pending) in &display.configured {
        let rm_label = ctx.ink.look.show(msg::remove());
        let rm_target = editable.then_some(Target::Sandbox(SandboxHit::RemoveMount {
            guest_name: mount.guest_name.clone(),
            host_path: mount.host_path.clone(),
        }));
        let rm = draw_action_button(ctx, (ctx.right, y + 1.0), rm_label, rm_target, false);
        let badge = pending.then_some(pending_tag.text());
        let style = MountRowStyle {
            y,
            avail_w: (rm.x - ctx.left - 8.0).max(0.0),
            path_colour: text_colour,
            badge_colour: accent,
        };
        draw_mount_path_row(ctx, mount, badge, style);
        y += ROW;
    }
    let active_tag = ctx.ink.look.show(msg::mount_active_until_restart());
    for mount in &display.removed_still_active {
        let style =
            MountRowStyle { y, avail_w: (ctx.right - ctx.left).max(0.0), path_colour: accent, badge_colour: accent };
        draw_mount_path_row(ctx, mount, Some(active_tag.text()), style);
        y += ROW;
    }
    if display.unknown_live {
        let note = ctx.ink.look.show(msg::mounts_active_unknown());
        let fit = ctx.ink.fonts.fit(Face::Ui, ctx.small, note.text(), (ctx.right - ctx.left).max(40.0));
        let shown = ctx.ink.look.show(Theirs::typed(fit));
        text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, ROW, accent, shown);
        y += ROW;
    }
    y
}

struct MountRowStyle {
    y: f32,
    avail_w: f32,
    path_colour: crate::model::theme::Rgba,
    badge_colour: crate::model::theme::Rgba,
}

fn draw_mount_path_row(
    ctx: &mut CardCtx,
    mount: &crate::model::sandbox::SandboxMount,
    badge: Option<&str>,
    style: MountRowStyle,
) {
    let base = format!("/workspace/{}  ←  {}", mount.guest_name, mount.host_path);
    let Some(tag) = badge else {
        let fit = ctx.ink.fonts.fit(Face::Mono, ctx.small, &base, style.avail_w);
        let shown = ctx.ink.look.show(Theirs::path(fit));
        text(ctx.ink.s, ctx.ink.fonts, Face::Mono, ctx.small, ctx.left, style.y, ROW, style.path_colour, shown);
        return;
    };
    let status = format!("({tag})");
    let status_w = ctx.ink.fonts.measure(Face::Ui, ctx.small, &status);
    let path_budget = (style.avail_w - status_w - 6.0).max(0.0);
    let fit = ctx.ink.fonts.fit(Face::Mono, ctx.small, &base, path_budget);
    let path_w = ctx.ink.fonts.measure(Face::Mono, ctx.small, &fit);
    let shown_path = ctx.ink.look.show(Theirs::path(fit));
    text(ctx.ink.s, ctx.ink.fonts, Face::Mono, ctx.small, ctx.left, style.y, ROW, style.path_colour, shown_path);
    let badge_x = (ctx.left + path_w + 6.0).min((ctx.left + style.avail_w - status_w).max(ctx.left));
    let shown_badge = ctx.ink.look.show(Theirs::typed(status));
    text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, badge_x, style.y, ROW, style.badge_colour, shown_badge);
}

pub(super) fn draw_effective_network_note(ctx: &mut CardCtx, note_y: f32, next_y: f32) -> f32 {
    if !ctx.ink.w.sandbox.has_effective_network_note() {
        return next_y;
    }
    let note = match ctx.ink.w.sandbox.effective_network.and_then(network_mode_label) {
        Some(eff_msg) => {
            let eff_label = ctx.ink.look.show(eff_msg);
            ctx.ink.look.show(msg::network_active_differs(Theirs::typed(eff_label.text())))
        }
        None => ctx.ink.look.show(msg::network_active_unknown()),
    };
    let fit = ctx.ink.fonts.fit(Face::Ui, ctx.small, note.text(), (ctx.right - ctx.value_x).max(40.0));
    let shown = ctx.ink.look.show(Theirs::typed(fit));
    let colour = ctx.ink.look.theme.ui.accent;
    text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.value_x, note_y, LINE, colour, shown);
    next_y + LINE
}

fn network_mode_label(mode: NetworkMode) -> Option<crate::language::Message> {
    Some(match mode {
        NetworkMode::Internet => msg::network_internet(),
        NetworkMode::Offline => msg::network_offline(),
        NetworkMode::Full => msg::network_full(),
        NetworkMode::Unknown => return None,
    })
}

pub(super) fn draw_feedback(ctx: &mut CardCtx, y: f32) -> f32 {
    let ui = &ctx.ink.look.theme.ui;
    let next_y = if let Some(
        fb @ (SandboxFeedback::Error(_)
        | SandboxFeedback::OperationFailed
        | SandboxFeedback::Cloned { .. }
        | SandboxFeedback::CloneTargetChanged
        | SandboxFeedback::CloneOutcomeUnknown
        | SandboxFeedback::MountTargetChanged
        | SandboxFeedback::RequestDiscarded
        | SandboxFeedback::RequestOutcomeUnknown
        | SandboxFeedback::InvalidFolderPath
        | SandboxFeedback::NotConnected
        | SandboxFeedback::WatchStopped),
    ) = &ctx.ink.w.sandbox.feedback
    {
        let (colour, shown) = feedback_shown(fb, ctx.ink.look);
        let rev = ctx.ink.w.sandbox.feedback_rev;
        let hit = ctx.ink.w.sandbox.can_dismiss_feedback().then(|| SandboxHit::DismissFeedback(rev, fb.clone()));
        draw_dismissible_feedback(ctx, y, colour, shown, hit);
        y + LINE + 4.0
    } else if ctx.ink.w.sandbox.snapshot_received && ctx.ink.w.sandbox.restart_needed && ctx.ink.w.sandbox.is_running()
    {
        let shown = ctx.ink.look.show(msg::restart_needed());
        text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, LINE, ui.accent, shown);
        y + LINE + 4.0
    } else if let Some(fb) = &ctx.ink.w.sandbox.feedback {
        let (colour, shown) = feedback_shown(fb, ctx.ink.look);
        let rev = ctx.ink.w.sandbox.feedback_rev;
        let hit = ctx.ink.w.sandbox.can_dismiss_feedback().then(|| SandboxHit::DismissFeedback(rev, fb.clone()));
        draw_dismissible_feedback(ctx, y, colour, shown, hit);
        y + LINE + 4.0
    } else {
        y
    };
    if let Some(secondary) = ctx.ink.w.sandbox.secondary_feedback().cloned() {
        let (colour, shown) = feedback_shown(&secondary, ctx.ink.look);
        let rev = ctx.ink.w.sandbox.secondary_feedback_rev;
        draw_dismissible_feedback(
            ctx,
            next_y,
            colour,
            shown,
            Some(SandboxHit::DismissSecondaryFeedback(rev, secondary)),
        );
        next_y + LINE + 4.0
    } else {
        next_y
    }
}

fn draw_dismissible_feedback(
    ctx: &mut CardCtx,
    y: f32,
    colour: crate::model::theme::Rgba,
    shown: Shown,
    dismiss_hit: Option<SandboxHit>,
) {
    let dismiss_w = if dismiss_hit.is_some() { 20.0 } else { 0.0 };
    let max_w = (ctx.right - ctx.left - dismiss_w).max(40.0);
    let fit = ctx.ink.fonts.fit(Face::Ui, ctx.small, shown.text(), max_w);
    let fitted = ctx.ink.look.show(Theirs::typed(fit));
    text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, LINE, colour, fitted);
    if let Some(hit) = dismiss_hit {
        let btn = Rect::new(ctx.right - 18.0, y, 18.0, LINE);
        text(
            ctx.ink.s,
            ctx.ink.fonts,
            Face::Ui,
            ctx.small,
            btn.x + 5.0,
            y,
            LINE,
            ctx.ink.look.theme.ui.label,
            ctx.ink.look.show(Theirs::typed("×")),
        );
        ctx.ink.s.hit_area(btn, Target::Sandbox(hit), ctx.ink.look.show(msg::dismiss()));
    }
}

fn feedback_shown(fb: &SandboxFeedback, look: &Look) -> (crate::model::theme::Rgba, Shown) {
    let ui = &look.theme.ui;
    if let Some(shown) = lifecycle_feedback_shown(fb, look) {
        return (ui.running, shown);
    }
    match fb {
        SandboxFeedback::RestartToApply => (ui.accent, look.show(msg::feedback_restart())),
        SandboxFeedback::Reconnecting => (ui.accent, look.show(msg::feedback_reconnecting())),
        SandboxFeedback::WatchStopped => (ui.needs_you_text, look.show(msg::feedback_watch_stopped())),
        SandboxFeedback::CloneTargetChanged => (ui.needs_you_text, look.show(msg::clone_target_changed())),
        SandboxFeedback::CloneOutcomeUnknown => (ui.needs_you_text, look.show(msg::clone_outcome_unknown())),
        SandboxFeedback::MountTargetChanged => (ui.needs_you_text, look.show(msg::mount_target_changed())),
        SandboxFeedback::RequestDiscarded => (ui.needs_you_text, look.show(msg::request_discarded())),
        SandboxFeedback::RequestOutcomeUnknown => (ui.needs_you_text, look.show(msg::request_outcome_unknown())),
        SandboxFeedback::InvalidFolderPath => (ui.needs_you_text, look.show(msg::invalid_folder_path())),
        SandboxFeedback::NotConnected => (ui.needs_you_text, look.show(msg::not_connected())),
        SandboxFeedback::OperationFailed => (ui.needs_you_text, look.show(msg::feedback_operation_failed())),
        SandboxFeedback::Error(err) => (ui.needs_you_text, look.show(Theirs::typed(err))),
        _ => (ui.running, look.show(msg::feedback_running())),
    }
}

fn lifecycle_feedback_shown(fb: &SandboxFeedback, look: &Look) -> Option<Shown> {
    Some(match fb {
        SandboxFeedback::Running => look.show(msg::feedback_running()),
        SandboxFeedback::Stopped => look.show(msg::feedback_stopped()),
        SandboxFeedback::DiskReset => look.show(msg::feedback_disk_reset()),
        SandboxFeedback::ImageRepaired => look.show(msg::feedback_image_repaired()),
        SandboxFeedback::Mounted { guest_name } => look.show(msg::feedback_mounted(Theirs::name(guest_name))),
        SandboxFeedback::Cloned { guest_path } => look.show(msg::feedback_cloned(Theirs::path(guest_path))),
        _ => return None,
    })
}

pub(super) fn running_status_label(w: &crate::model::workspace::Workspace, look: &Look) -> Shown {
    let cpus = w.sandbox.effective_cpus;
    let max_mib = w.sandbox.effective_memory_mib;
    if cpus == 0 || max_mib == 0 {
        return look.show(msg::running());
    }
    let cpus_s = cpus.to_string();
    let max_gb = format_gib(max_mib);
    if let Some(target_mib) = w.sandbox.target_memory_mib {
        if target_mib < max_mib {
            let cur_gb = format_gib(target_mib);
            return look.show(msg::running_auto_scaled(
                Theirs::typed(&cpus_s),
                Theirs::typed(&cur_gb),
                Theirs::typed(&max_gb),
            ));
        }
        return look.show(msg::running_auto(Theirs::typed(&cpus_s), Theirs::typed(&max_gb)));
    }
    if !w.sandbox.restart_needed && w.sandbox.config.resource_mode == crate::model::sandbox::ResourceMode::Auto {
        return look.show(msg::running_auto(Theirs::typed(&cpus_s), Theirs::typed(&max_gb)));
    }
    look.show(msg::running_manual(Theirs::typed(&cpus_s), Theirs::typed(&max_gb)))
}

fn format_gib(mib: u64) -> String {
    if mib.is_multiple_of(1024) { format!("{}", mib / 1024) } else { format!("{:.1}", mib as f64 / 1024.0) }
}
