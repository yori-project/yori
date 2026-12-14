//! Remote-only SSH bootstrap step in Add a machine: shows a copyable and
//! externally-launchable OpenSSH command when this device has no local PTY
//! daemon (Gate M9e).

use super::pieces::{Ink, button, button_w, link, mono_lines, para, text};
use super::{BUTTON, Hit, look};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Scene, over};
use crate::ui::text::{Face, Fonts};

/// A line of the command box.
const LINE: f32 = 17.0;

/// Draw the SSH bootstrap step from `at`'s top across `at.w`; return where it
/// ends.
pub(super) fn bootstrap_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let (x, mut y, inner) = (at.x, at.y, at.w);
    let ui = &ink.look.theme.ui;
    let Some(boot) = &w.connect.bootstrap else { return y };
    let intro = format!(
        "Run this command in PowerShell or Terminal to let this device into {} (if yori isn't installed there yet, \
         install the Linux release package first):",
        boot.dest
    );
    y = para(s, fonts, ink.small, x, y, inner, ui.secondary, &intro) + 12.0;

    // Command box.
    let under = s.items.len();
    let pad = 10.0;
    let lines = mono_lines(fonts, ink.small, &boot.command, (inner - 2.0 * pad).max(40.0));
    let box_h = lines.len().max(1) as f32 * LINE + 2.0 * pad;
    let cmd_box = Rect::new(x, y, inner, box_h);
    s.boxed(cmd_box, over(ui.text.with_alpha(0.04), ui.dialog), ui.divider, 1.0, 10.0);
    for (i, line) in lines.iter().enumerate() {
        text(s, fonts, Face::Mono, ink.small, x + pad, y + pad + i as f32 * LINE, LINE, ui.text, line.clone());
    }
    look::section(s, ui, under, cmd_box);
    y = cmd_box.bottom() + 12.0;

    // Copy + Open in terminal buttons.
    let copied = w.connect.anywhere.copied.as_deref() == Some(boot.command.as_str());
    let copy_label = if copied { "Copied" } else { "Copy command" };
    let cw =
        button(s, ink, fonts, x, y, copy_label, "Copy SSH bootstrap command", Hit::Copy(boot.command.clone()), true);
    let open_label = if cfg!(windows) { "Open in PowerShell" } else { "Run in terminal" };
    button(s, ink, fonts, x + cw + 8.0, y, open_label, "Open SSH bootstrap command", Hit::LaunchBootstrap, false);
    y += BUTTON + 14.0;

    let next = "Then paste the server's key and address in Advanced, or run yori pair --anywhere there and paste its y1: code.";
    y = para(s, fonts, ink.small, x, y, inner, ui.muted, next) + 12.0;
    bootstrap_footer(s, w, ink, fonts, Rect::new(x, y, inner, 0.0))
}

/// Footer actions for the SSH bootstrap card: Back, Pair by y1:, Advanced.
fn bootstrap_footer(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let (x, mut y, inner) = (at.x, at.y, at.w);
    let ui = &ink.look.theme.ui;
    let line_h = ink.line_h();
    s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
    y += 12.0;
    link(s, ink, fonts, x, y + (BUTTON - line_h) / 2.0, line_h, "Back", Hit::Back);
    let adv_w = button_w(fonts, ink, "Advanced");
    button(s, ink, fonts, x + inner - adv_w, y, "Advanced", "Open Advanced key form", Hit::Advanced, false);
    let y1_w = fonts.measure(Face::Ui, ink.small, "Pair by y1:");
    link(
        s,
        ink,
        fonts,
        x + inner - adv_w - 14.0 - y1_w,
        y + (BUTTON - line_h) / 2.0,
        line_h,
        "Pair by y1:",
        Hit::ToPaste,
    );
    y += BUTTON;
    if let Some(why) = &w.connect.refused {
        y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.needs_you_text, why);
    }
    y
}
