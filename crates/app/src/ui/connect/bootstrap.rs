//! Remote-only SSH bootstrap step in Add a machine: shows a copyable and
//! externally-launchable OpenSSH command when this device has no local PTY
//! daemon (Gate M9e).

use super::pieces::{Ink, button, button_w, link, para, text};
use super::{BUTTON, Hit, look};
use crate::language::Theirs;
use crate::language::messages::words;
use crate::language::messages::{connect, sharing};
use crate::model::connect::anywhere::{ADDRESS_START, PAIR_ANYWHERE_COMMAND};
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
    let intro = ink.show(connect::bootstrap(Theirs::address(&boot.dest)));
    y = para(s, fonts, ink.small, x, y, inner, ui.secondary, &intro) + 12.0;

    // Command box.
    let under = s.items.len();
    let pad = 10.0;
    let lines =
        fonts.wrap(Face::Mono, ink.small, &ink.show(Theirs::code(&boot.command)), (inner - 2.0 * pad).max(40.0));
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
    let copy = ink.show(if copied { sharing::copied() } else { connect::copy_command() });
    let cw = button(s, ink, fonts, x, y, &copy, &copy, Hit::Copy(boot.command.clone()), true);
    let open = ink.show(connect::open_in_terminal());
    button(s, ink, fonts, x + cw + 8.0, y, &open, &open, Hit::LaunchBootstrap, false);
    y += BUTTON + 14.0;

    let next = ink.show(connect::bootstrap_next(
        connect::advanced(),
        Theirs::code(PAIR_ANYWHERE_COMMAND),
        Theirs::code(ADDRESS_START),
    ));
    y = para(s, fonts, ink.small, x, y, inner, ui.muted, &next) + 12.0;
    bootstrap_footer(s, w, ink, fonts, Rect::new(x, y, inner, 0.0))
}

/// Footer actions for the SSH bootstrap card: Back, Pair by y1:, Advanced.
fn bootstrap_footer(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let (x, mut y, inner) = (at.x, at.y, at.w);
    let ui = &ink.look.theme.ui;
    let line_h = ink.line_h();
    s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
    y += 12.0;
    link(s, ink, fonts, x, y + (BUTTON - line_h) / 2.0, line_h, &ink.show(words::back()), Hit::Back);
    let advanced = ink.show(connect::advanced());
    let adv_w = button_w(fonts, ink, &advanced);
    button(s, ink, fonts, x + inner - adv_w, y, &advanced, &advanced, Hit::Advanced, false);
    let by_address = ink.show(connect::pair_by_address(Theirs::code(ADDRESS_START)));
    let y1_w = fonts.measure(Face::Ui, ink.small, by_address.text());
    link(
        s,
        ink,
        fonts,
        x + inner - adv_w - 14.0 - y1_w,
        y + (BUTTON - line_h) / 2.0,
        line_h,
        &by_address,
        Hit::ToPaste,
    );
    y += BUTTON;
    if let Some(why) = &w.connect.refused {
        y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.needs_you_text, &ink.show(why.clone()));
    }
    y
}
