//! Mount and clone-into-VM project folder controls inside the Settings →
//! Machines sandbox card.

use super::sandbox::CardCtx;
use super::{FIELD, LINE, ROW, button, field, text};
use crate::language::messages::sandbox as msg;
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::sandbox::SandboxHit;
use crate::model::workspace::CardField;
use crate::ui::scene::Target;
use crate::ui::text::Face;

struct FolderInput {
    field: CardField,
    placeholder: Shown,
    action_label: Shown,
    hit: SandboxHit,
    field_name: Shown,
}

pub(super) fn draw_mounts_section(ctx: &mut CardCtx, mut y: f32) -> f32 {
    let heading = ctx.ink.look.show(msg::mounts());
    let label_colour = ctx.ink.look.theme.ui.label;
    text(ctx.ink.s, ctx.ink.fonts, Face::UiMedium, ctx.small, ctx.left, y, LINE, label_colour, heading.clone());
    y += LINE;
    y = draw_mount_list(ctx, y);
    let input = FolderInput {
        field: CardField::SandboxMount,
        placeholder: ctx.ink.look.show(msg::mount_placeholder()),
        action_label: ctx.ink.look.show(msg::mount()),
        hit: SandboxHit::SubmitMount,
        field_name: heading,
    };
    draw_folder_input(ctx, y, input) + 8.0
}

pub(super) fn draw_clone_section(ctx: &mut CardCtx, mut y: f32) -> f32 {
    let heading = ctx.ink.look.show(msg::clone_title());
    let label_colour = ctx.ink.look.theme.ui.label;
    text(ctx.ink.s, ctx.ink.fonts, Face::UiMedium, ctx.small, ctx.left, y, LINE, label_colour, heading.clone());
    y += LINE;
    let input = FolderInput {
        field: CardField::SandboxClone,
        placeholder: ctx.ink.look.show(msg::clone_placeholder()),
        action_label: ctx.ink.look.show(msg::clone()),
        hit: SandboxHit::SubmitClone,
        field_name: heading,
    };
    draw_folder_input(ctx, y, input) + 6.0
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

fn draw_folder_input(ctx: &mut CardCtx, y: f32, input: FolderInput) -> f32 {
    let local_id = ctx.ink.w.machines.local_id().clone();
    let typing = ctx.ink.w.machine_settings.typing.as_ref().filter(|t| t.machine == local_id && t.field == input.field);
    let shown = typing.map(|t| t.text.clone()).unwrap_or_default();
    let is_typing = typing.is_some();
    let btn = button(
        ctx.ink.s,
        ctx.ink.look,
        ctx.ink.fonts,
        ctx.right,
        y + 2.0,
        input.action_label.clone(),
        Target::Sandbox(input.hit),
        input.action_label,
        false,
    );
    let box_rect = Rect::new(ctx.left, y, (btn.x - ctx.left - 8.0).max(80.0), FIELD);
    field(
        ctx.ink.s,
        ctx.ink.look,
        ctx.ink.fonts,
        box_rect,
        Face::Mono,
        &shown,
        input.placeholder,
        is_typing,
        Target::CardField(local_id, input.field),
        input.field_name,
    );
    y + FIELD
}
