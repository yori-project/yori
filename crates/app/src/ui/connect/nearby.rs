//! The list's "Waiting nearby" section: the machines
//! announcing themselves on this network as this machine's daemon tells
//! them, each with Add (one this home has paired, after them, with a quiet
//! "paired" instead), or what to do when there are
//! none. Its own module as the first of the list's sections.

use super::pieces::{Ink, button, button_w, copyable, heading, link, para, text};
use super::{BUTTON, Hit, ROW, look};
use crate::model::connect::nearby_row::NearbyRow;
use crate::model::connect::{LAN_LINE, PAIR_COMMAND};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::Scene;
use crate::ui::text::{Face, Fonts};

/// What a row says of a machine this home has paired, in place of Add.
const PAIRED: &str = "paired";

/// The section from `at`'s top, `at` reaching as far down as it may: as
/// many machines as fit, the rest counted. Where it ends.
pub(super) fn waiting_nearby(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let n = &w.connect.nearby;
    let (x, inner) = (at.x, at.w);
    let line_h = ink.line_h();
    let mut y = heading(s, ink, fonts, x, at.y, "Waiting nearby", n.looking.then_some("looking…")) + 6.0;
    let (under, top) = (s.items.len(), y);
    let found = w.waiting_nearby();
    if !found.is_empty() {
        y = rows(s, &found, ink, fonts, Rect::new(x, y, inner, at.bottom() - y));
    } else if n.lan_off() {
        // Said plainly, the line to add copyable; no switch.
        let said = "This machine doesn't look on the network (lan is off in its settings). To look, add this to \
                    the [network] part of its config.toml and restart its daemon:";
        y = para(s, fonts, ink.small, x, y, inner, ui.muted, said) + 6.0;
        y = copyable(s, ink, fonts, x, y, LAN_LINE);
    } else if let Some(why) = n.why() {
        y = para(s, fonts, ink.small, x, y, inner, ui.needs_you_text, &format!("Couldn't look nearby: {why}."));
        y += 2.0;
        link(s, ink, fonts, x, y, line_h, "Look again", Hit::LookAgain);
        y += line_h;
    } else if n.found.is_none() {
        text(s, fonts, Face::Ui, ink.small, x, y, line_h, ui.label, "Looking for machines nearby…".into());
        y += line_h;
    } else {
        let said = "Nothing waiting nearby. On the other machine, open Yori and choose Let another device add this \
                    one, or run this there:";
        y = para(s, fonts, ink.small, x, y, inner, ui.muted, said) + 6.0;
        y = copyable(s, ink, fonts, x, y, PAIR_COMMAND);
    }
    look::section(s, ui, under, Rect::new(x, top, inner, y - top));
    y
}

/// The machines found, a row each, as many as fit `at`'s height
/// ([`rows_shown`]), and how many more. Where they end.
fn rows(s: &mut Scene, found: &[NearbyRow], ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let (x, inner, mut y) = (at.x, at.w, at.y);
    let shown = rows_shown(found.len(), at.h, ink.line_h());
    for (i, row) in found.iter().take(shown).enumerate() {
        if i > 0 {
            s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
        }
        let m = row.machine;
        let end = row_end(s, row, ink, fonts, Rect::new(x, y, inner, ROW));
        let room = inner - end - 12.0 - 18.0;
        s.dot(x + 4.0, y + ROW / 2.0, 7.0, ui.running);
        let tx = x + 18.0;
        let name = fonts.fit(Face::Ui, ink.base, &m.name, room);
        text(s, fonts, Face::Ui, ink.base, tx, y + 4.0, 20.0, ui.text, name);
        let at = format!("{} · {}", yori_client::peer_text(&m.addresses.join(", ")), m.fingerprint.short());
        let at = fonts.fit(Face::Ui, ink.small, &at, room);
        text(s, fonts, Face::Ui, ink.small, tx, y + 4.0 + 19.0, 16.0, ui.label, at);
        y += ROW;
    }
    if found.len() > shown {
        let more = format!("and {} more nearby", found.len() - shown);
        let line_h = ink.line_h();
        text(s, fonts, Face::Ui, ink.small, x + 18.0, y, line_h, ui.label, more);
        y += line_h;
    }
    y
}

/// A row's right end, in `at`: Add, or for a machine this home has paired
/// the quiet note "paired" in the board's muted text, with nothing to
/// click. Its width.
fn row_end(s: &mut Scene, row: &NearbyRow, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    if row.paired {
        let w = fonts.measure(Face::Ui, ink.small, PAIRED);
        let line_h = ink.line_h();
        let y = at.y + (at.h - line_h) / 2.0;
        text(s, fonts, Face::Ui, ink.small, at.right() - w, y, line_h, ink.look.theme.ui.label, PAIRED.into());
        return w;
    }
    let bw = button_w(fonts, ink, "Add");
    let name = format!("Add {}", row.machine.name);
    let hit = Hit::Pair(row.machine.name.clone());
    button(s, ink, fonts, at.right() - bw, at.y + (at.h - BUTTON) / 2.0, "Add", &name, hit, false);
    bw
}

/// How many of `count` machines' rows are shown in `room` px: all that
/// fit, or, when some don't, as many as leave a line of `line_h` to count
/// the rest. One at least.
fn rows_shown(count: usize, room: f32, line_h: f32) -> usize {
    let fit = |h: f32| (h / ROW).floor().max(0.0) as usize;
    if count <= fit(room) { count } else { fit(room - line_h).max(1) }
}
