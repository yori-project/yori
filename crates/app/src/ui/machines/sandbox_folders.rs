//! Mount and clone-into-VM project folder controls inside the Settings →
//! Machines sandbox card, backed by the native OS folder picker.

use super::sandbox::CardCtx;
use super::{BUTTON, LINE, ROW, button, text};
use crate::language::Theirs;
use crate::language::messages::sandbox as msg;
use crate::model::sandbox::SandboxHit;
use crate::ui::scene::Target;
use crate::ui::text::Face;

pub(super) fn draw_mounts_section(ctx: &mut CardCtx, mut y: f32) -> f32 {
    let heading = ctx.ink.look.show(msg::mounts());
    let add_label = ctx.ink.look.show(msg::add_folder());
    let btn = button(
        ctx.ink.s,
        ctx.ink.look,
        ctx.ink.fonts,
        ctx.right,
        y,
        add_label.clone(),
        Target::Sandbox(SandboxHit::PickMount),
        add_label,
        false,
    );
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
    let btn = button(
        ctx.ink.s,
        ctx.ink.look,
        ctx.ink.fonts,
        ctx.right,
        y,
        clone_label.clone(),
        Target::Sandbox(SandboxHit::PickClone),
        clone_label,
        false,
    );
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

fn draw_mount_list(ctx: &mut CardCtx, mut y: f32) -> f32 {
    if ctx.ink.w.sandbox.config.mounts.is_empty() {
        let muted = ctx.ink.look.theme.ui.muted;
        let none = ctx.ink.look.show(msg::no_mounts());
        text(ctx.ink.s, ctx.ink.fonts, Face::Ui, ctx.small, ctx.left, y, ROW, muted, none);
        return y + ROW;
    }
    let mounts = ctx.ink.w.sandbox.config.mounts.clone();
    let text_colour = ctx.ink.look.theme.ui.text;
    for mount in &mounts {
        let rm_label = ctx.ink.look.show(msg::remove());
        let rm = button(
            ctx.ink.s,
            ctx.ink.look,
            ctx.ink.fonts,
            ctx.right,
            y + 1.0,
            rm_label.clone(),
            Target::Sandbox(SandboxHit::RemoveMount(mount.guest_name.clone())),
            rm_label,
            false,
        );
        let line = format!("/workspace/{}  ←  {}", mount.guest_name, mount.host_path.display());
        let fit = ctx.ink.fonts.fit(Face::Mono, ctx.small, &line, (rm.x - ctx.left - 8.0).max(0.0));
        let shown = ctx.ink.look.show(Theirs::path(fit));
        text(ctx.ink.s, ctx.ink.fonts, Face::Mono, ctx.small, ctx.left, y, ROW, text_colour, shown);
        y += ROW;
    }
    y
}
