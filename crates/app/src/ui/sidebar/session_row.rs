//! A session's row in the sidebar, and a session shared with you: its
//! name, its people and its terminals' state. Its own module as the rows
//! of sessions, apart from the terminals in them.

use super::icons::{avatar, row_icon};
use super::{text, text_size};
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::presence::{self, Avatar};
use crate::model::sidebar::{self as rows};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::row_look;
use crate::ui::scene::{Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};
use std::time::SystemTime;

/// One session's row: dot, name, and the others in it as avatars
/// in their colours, three then "+N", or its state in words
/// when it isn't running.
#[allow(clippy::too_many_arguments)]
pub(super) fn session_row(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    m: &MachineView,
    session: &crate::model::machines::SessionView,
    row: Rect,
    under_pin: bool,
) {
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    let selected = w
        .layout
        .focused()
        .and_then(|p| w.panes.get(&p))
        .is_some_and(|p| p.machine == m.id && p.session.as_ref() == Some(&session.id));
    let target = Target::Session { machine: m.id.clone(), session: session.id.clone() };
    let hovered = look.hover.as_ref() == Some(&target);
    let ui = &row_look::colours(&look.theme.ui, selected);
    if selected || hovered {
        s.rect(row, if selected { ui.selected } else { ui.selected.with_alpha(0.6) }, row_look::RADIUS);
    }
    let row = super::chat_count::draw(s, (w, look, fonts), (&m.id, &session.id), (row, ui, selected));
    let alpha = if m.reach.dimmed() { 0.5 } else { 1.0 };
    // Its agent's mark (none: `>_`) where the dot was, full strength while
    // it runs, dimmed once it doesn't, as tall as its text, 6 px in; its text
    // 26 px in, under its pin's.
    let state = crate::model::state::session_state(&session.terminals);
    let running = state == "running" && alpha == 1.0;
    let look_of = rows::session_look(w, m, session);
    let b = baseline(fonts, Face::Ui, base, row.y, rows::ROW);
    // A shell's `>_` dulled, so the name leads.
    let colour = if running { ui.label } else { ui.label.with_alpha(alpha * 0.7) };
    row_icon(s, fonts, look, look_of.agent.as_ref().map(|(_, m)| m), running, row.x + 6.0, b, base, colour);
    let meta = rows::session_meta(m, session);
    let members: Vec<Avatar> =
        if meta.is_empty() { presence::others_in(session, &m.id, w.machines.local_id()) } else { Vec::new() };
    let shown = members.len().min(presence::DRAWN);
    let plus = (members.len() > shown).then(|| format!("+{}", members.len() - shown));
    let plus_w = plus.as_ref().map(|t| fonts.measure(Face::Ui, small, t) + 4.0).unwrap_or(0.0);
    let two_lines = rows::session_two_lines(w, m, session);
    // Two lines: "lost (kept)" where the words go, and the rest ("comes
    // back when lab next starts") under the name, from under the dot.
    let (meta, more) = match meta.split_once(": ") {
        Some((first, rest)) if two_lines => (first.to_string(), Some(rest.to_string())),
        _ => (meta, None),
    };
    let right_w = if !meta.is_empty() {
        fonts.measure(Face::Ui, small, &meta).min(row.w * 0.6) + 8.0
    } else if shown > 0 {
        16.0 + 11.0 * (shown as f32 - 1.0) + plus_w + 8.0
    } else {
        0.0
    };
    // More agents than the one whose mark is shown: "+1" after the name.
    let extra = (look_of.more > 0).then(|| format!("+{}", look_of.more));
    let extra_w = extra.as_ref().map_or(0.0, |e| fonts.measure(Face::Ui, small, e) + 6.0);
    let name_x = row.x + 26.0;
    // One line: "yori · its agent's title", cut where it
    // must; under a pin just the title, the pin saying where.
    let line = match &look_of.subtitle {
        Some(title) if under_pin => title.clone(),
        Some(title) => format!("{} · {title}", session.name),
        None => session.name.clone(),
    };
    let name = fonts.fit(Face::Ui, base, &line, (row.right() - 6.0 - name_x - right_w - extra_w).max(0.0));
    let colour = if selected { ui.text } else { ui.secondary };
    let name_w = fonts.measure(Face::Ui, base, &name);
    text(s, name_x, b, Face::Ui, base, colour.with_alpha(alpha), name);
    if let Some(extra) = extra {
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, name_x + name_w + 6.0, b, Face::Ui, small, ui.label.with_alpha(alpha), extra);
    }
    if let Some(more) = &more {
        let x = name_x;
        let more = fonts.fit(Face::Ui, small, more, (row.right() - 6.0 - x).max(0.0));
        let b = baseline(fonts, Face::Ui, small, row.y + rows::ROW - 4.0, 16.0);
        text(s, x, b, Face::Ui, small, ui.label.with_alpha(alpha), more);
    }
    if !meta.is_empty() {
        let meta = fonts.fit(Face::Ui, small, &meta, right_w - 8.0);
        let mw = fonts.measure(Face::Ui, small, &meta);
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, row.right() - 6.0 - mw, b, Face::Ui, small, ui.label.with_alpha(alpha), meta);
    } else if shown > 0 {
        // In their colours, ringed in the row's (the board's).
        let bg = ui.window;
        let mut right = row.right() - 6.0;
        if let Some(plus) = plus {
            let mw = fonts.measure(Face::Ui, small, &plus);
            let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
            text(s, right - mw, b, Face::Ui, small, ui.label.with_alpha(alpha), plus);
            right -= mw + 4.0;
        }
        let mut x = right - 16.0 - 11.0 * (shown as f32 - 1.0);
        for a in members.iter().take(shown) {
            avatar(s, look, fonts, a, Rect::new(x, row.y + (rows::ROW - 16.0) / 2.0, 16.0, 16.0), bg, alpha);
            x += 11.0;
        }
    }
    let mut label = if &m.id == w.machines.local_id() {
        format!("Go to {}", session.name)
    } else {
        format!("Go to {} on {}", session.name, m.name)
    };
    // Its words whole in its tooltip too.
    let words = rows::session_meta(m, session);
    if !words.is_empty() {
        label.push_str(&format!(" · {words}"));
    }
    s.hit_area(row, target, label);
}

/// One row under "Shared with you": the machine's initial, "kai-box ·
/// pairing", "watch only" for a Viewer and the machine's state; hovered,
/// "Leave…".
#[allow(clippy::too_many_arguments)]
pub(super) fn shared_row(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    m: &MachineView,
    session: &yori_client::SessionId,
    row: Rect,
    now: SystemTime,
) {
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    let Some(r) = m.shared_sessions().into_iter().find(|r| &r.session == session) else { return };
    let target = Target::Shared { machine: m.id.clone(), session: session.clone() };
    let leave = Target::LeaveShared { machine: m.id.clone(), session: session.clone() };
    let selected = w
        .layout
        .focused()
        .and_then(|p| w.panes.get(&p))
        .is_some_and(|p| p.machine == m.id && p.session.as_ref() == Some(session));
    let hovered = look.hover.as_ref() == Some(&target) || look.hover.as_ref() == Some(&leave);
    let ui = &row_look::colours(&look.theme.ui, selected);
    if selected || hovered {
        s.rect(row, if selected { ui.selected } else { ui.selected.with_alpha(0.6) }, row_look::RADIUS);
    }
    let row = super::chat_count::draw(s, (w, look, fonts), (&m.id, session), (row, ui, selected));
    let alpha = if m.reach.dimmed() { 0.5 } else { 1.0 };
    let place = Rect::new(row.x + 6.0, row.y + (rows::ROW - 16.0) / 2.0, 16.0, 16.0);
    // Its machine's owner, in their colour (the board's "K").
    let listed = m.sessions.iter().find(|s| &s.id == session);
    match presence::owner_of(&m.name, &m.id, listed) {
        Some(owner) => avatar(s, look, fonts, &owner, place, Rgba::default(), alpha),
        None => {
            s.rect(place, ui.tab_divider.with_alpha(alpha), 8.0);
            let tiny = base * 9.0 / 13.0;
            let letter = presence::initial(&m.name);
            let lw = fonts.measure(Face::UiSemibold, tiny, &letter);
            let b = baseline(fonts, Face::UiSemibold, tiny, place.y, 16.0);
            let colour = ui.secondary.with_alpha(alpha);
            text(s, (place.x + (16.0 - lw) / 2.0).round(), b, Face::UiSemibold, tiny, colour, letter);
        }
    }
    let avatar = place;
    let mut end = row.right() - 6.0;
    if hovered {
        let label = "Leave…";
        let tw = fonts.measure(Face::UiMedium, small, label);
        let bt = Rect::new(end - tw - 12.0, row.y + (rows::ROW - 22.0) / 2.0, tw + 12.0, 22.0);
        if look.hover.as_ref() == Some(&leave) {
            s.rect(bt, ui.selected, 5.0);
        }
        let by = baseline(fonts, Face::UiMedium, small, bt.y, bt.h);
        text(s, bt.x + 6.0, by, Face::UiMedium, small, ui.muted, label.into());
        s.hit_area(bt, leave, format!("Leave {} on {}…", r.name, m.name));
        end = bt.x - 6.0;
    } else {
        let meta = rows::shared_meta(m, r.role, now);
        let meta = fonts.fit(Face::Ui, small, &meta, row.w * 0.55);
        let mw = fonts.measure(Face::Ui, small, &meta);
        text(
            s,
            end - mw,
            baseline(fonts, Face::Ui, small, row.y, rows::ROW),
            Face::Ui,
            small,
            ui.label.with_alpha(alpha),
            meta,
        );
        end -= mw + 8.0;
    }
    let x = avatar.right() + 8.0;
    let name = fonts.fit(Face::Ui, base, &format!("{} · {}", m.name, r.name), (end - x).max(0.0));
    let colour = if selected { ui.text } else { ui.secondary };
    text(s, x, baseline(fonts, Face::Ui, base, row.y, rows::ROW), Face::Ui, base, colour.with_alpha(alpha), name);
    // The row under the button, so the button is on top.
    s.hits.insert(
        s.hits.len() - usize::from(hovered),
        crate::ui::scene::Hit { rect: row, target, label: format!("Go to {} on {}", r.name, m.name) },
    );
}
