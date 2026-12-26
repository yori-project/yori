//! The SSH hosts of this machine's ssh config, as Add a machine's list
//! offers them: a row each to add, and the ones a typed address might be.

use super::pieces::{Ink, button, button_w, heading, text};
use super::{BUTTON, Hit, look};
use crate::language::Theirs;
use crate::language::messages::{chat, connect, machines};
use crate::model::connect::Connect;
use crate::model::layout::Rect;
use crate::ui::scene::{Scene, Target};
use crate::ui::text::{Face, Fonts};

/// A host's row.
const HOST_ROW: f32 = 48.0;
/// A suggestion's height.
const CHIP: f32 = 24.0;
/// The most SSH hosts listed.
const MAX_HOST_ROWS: usize = 6;

/// "Your SSH hosts" under `at`'s top, those not yet added, each with Add;
/// nothing with none. Where it ends.
pub(super) fn to_add(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect, hosts: &[String]) -> f32 {
    if hosts.is_empty() {
        return at.y;
    }
    let ui = &ink.look.theme.ui;
    let (x, inner) = (at.x, at.w);
    let mut y = heading(s, ink, fonts, x, at.y + 24.0, &ink.show(connect::ssh_hosts()), None) + 6.0;
    let (under, top) = (s.items.len(), y);
    let add = ink.show(chat::add());
    let bw = button_w(fonts, ink, &add);
    for (i, host) in hosts.iter().take(MAX_HOST_ROWS).enumerate() {
        if i > 0 {
            s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
        }
        // A server: an SSH host is one.
        crate::ui::sidebar::server_icon(s, x + 1.0, y + HOST_ROW / 2.0 - 7.0, 14.0, ui.label);
        let shown = fonts.fit_shown(Face::Mono, ink.base, ink.show(Theirs::address(host)), inner - bw - 12.0 - 22.0);
        text(s, fonts, Face::Mono, ink.base, x + 22.0, y, HOST_ROW, ui.text, shown);
        let name = ink.show(connect::add_over_ssh(Theirs::address(host)));
        let hit = Hit::AddHost(host.clone());
        button(s, ink, fonts, x + inner - bw, y + (HOST_ROW - BUTTON) / 2.0, &add, &name, hit, false);
        y += HOST_ROW;
    }
    look::section(s, ui, under, Rect::new(x, top, inner, y - top));
    y
}

/// The SSH hosts a typed address might be, as chips under the field at
/// `at`'s top, as many as fit its width: where they end.
pub(super) fn suggestions(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, c: &Connect, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let (x, inner, y) = (at.x, at.w, at.y);
    let mut cx = x;
    let mut any = false;
    for host in c.suggestions() {
        let hw = fonts.measure(Face::Mono, ink.small, host) + 16.0;
        if cx + hw > x + inner {
            break;
        }
        any = true;
        let chip = Rect::new(cx, y + 8.0, hw, CHIP);
        let hit = Hit::Suggest(host.to_string());
        let fill = if ink.hovered(&hit) { ui.selected } else { ui.field };
        s.boxed(chip, fill, ui.divider, 1.0, CHIP / 2.0);
        text(
            s,
            fonts,
            Face::Mono,
            ink.small,
            chip.x + 8.0,
            chip.y,
            chip.h,
            ui.secondary,
            ink.show(Theirs::address(host)),
        );
        s.hit_area(chip, Target::Connect(hit), ink.show(machines::use_host(Theirs::address(host))));
        cx += hw + 6.0;
    }
    if any { y + 8.0 + CHIP } else { y }
}
