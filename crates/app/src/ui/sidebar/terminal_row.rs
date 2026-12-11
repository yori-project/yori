//! A terminal's row and an agent's row in the sidebar, in their group's
//! colour. Its own module as the rows inside a session.

use super::icons::{avatar, row_icon, spinner};
use super::{text, text_size};
use crate::model::agent_list::Listed;
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::presence::{self, Avatar};
use crate::model::sidebar::{self as rows};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::row_look;
use crate::ui::scene::{Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};

/// One terminal's flat row: its agent's mark or `>_`, what
/// it's doing ([`rows::terminal_line`]) on one line, then the others in
/// its session as dimmed initials, or its state in words when it isn't
/// running; selected while its pane has the focus.
#[allow(clippy::too_many_arguments)]
pub(super) fn terminal_row(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    m: &MachineView,
    session: &crate::model::machines::SessionView,
    t: &yori_client::Terminal,
    row: Rect,
    under_pin: bool,
) {
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    let selected = w
        .layout
        .focused()
        .and_then(|p| w.panes.get(&p))
        .is_some_and(|p| p.machine == m.id && p.terminal.as_ref() == Some(&t.id));
    let target = Target::SessionTerminal { machine: m.id.clone(), session: session.id.clone(), terminal: t.id.clone() };
    let hovered = look.hover.as_ref() == Some(&target);
    let ui = &row_look::colours(&look.theme.ui, selected);
    if selected || hovered {
        s.rect(row, if selected { ui.selected } else { ui.selected.with_alpha(0.6) }, row_look::RADIUS);
    }
    // The session's chat count, on its first terminal's row.
    let row = match session.terminals.first() {
        Some(first) if first.id == t.id => {
            super::chat_count::draw(s, (w, look, fonts), (&m.id, &session.id), (row, ui, selected))
        }
        _ => row,
    };
    let alpha = if m.reach.dimmed() { 0.5 } else { 1.0 };
    let running = t.state == yori_client::TerminalState::Running && alpha == 1.0;
    let b = baseline(fonts, Face::Ui, base, row.y, rows::ROW);
    let colour = if running { ui.label } else { ui.label.with_alpha(alpha * 0.7) };
    let program = w.program_of(&m.id, t).map(|e| &e.mark);
    row_icon(s, fonts, look, program, running, row.x + 6.0, b, base, colour);
    let meta = rows::terminal_meta(m, t);
    let two_lines = meta.starts_with("lost (kept)");
    let (meta, more) = match meta.split_once(": ") {
        Some((first, rest)) if two_lines => (first.to_string(), Some(rest.to_string())),
        _ => (meta, None),
    };
    // The others in its session as avatars in their colours, three then
    // "+N".
    let members: Vec<Avatar> =
        if meta.is_empty() { presence::others_in(session, &m.id, w.machines.local_id()) } else { Vec::new() };
    let shown = members.len().min(presence::DRAWN);
    let plus = (members.len() > shown).then(|| format!("+{}", members.len() - shown));
    let plus_w = plus.as_ref().map(|t| fonts.measure(Face::Ui, small, t) + 4.0).unwrap_or(0.0);
    let right_w = if !meta.is_empty() {
        fonts.measure(Face::Ui, small, &meta).min(row.w * 0.6) + 8.0
    } else if shown > 0 {
        16.0 + 11.0 * (shown as f32 - 1.0) + plus_w + 8.0
    } else {
        0.0
    };
    let name_x = row.x + 26.0;
    let line = rows::terminal_line(w, m, session, t, under_pin);
    let name = fonts.fit(Face::Ui, base, &line, (row.right() - 6.0 - name_x - right_w).max(0.0));
    let text_colour = if selected { ui.text } else { ui.secondary };
    text(s, name_x, b, Face::Ui, base, text_colour.with_alpha(alpha), name);
    if let Some(more) = &more {
        let more = fonts.fit(Face::Ui, small, more, (row.right() - 6.0 - name_x).max(0.0));
        let b = baseline(fonts, Face::Ui, small, row.y + rows::ROW - 4.0, 16.0);
        text(s, name_x, b, Face::Ui, small, ui.label.with_alpha(alpha), more);
    }
    if !meta.is_empty() {
        let meta = fonts.fit(Face::Ui, small, &meta, right_w - 8.0);
        let mw = fonts.measure(Face::Ui, small, &meta);
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, row.right() - 6.0 - mw, b, Face::Ui, small, ui.label.with_alpha(alpha), meta);
    } else if shown > 0 {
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
    let label =
        if &m.id == w.machines.local_id() { format!("Go to {line}") } else { format!("Go to {line} on {}", m.name) };
    s.hit_area(row, target, label);
}

/// A state's colour in the agents section and the Agents view: the needs-you
/// red, the finished green, the accent, and grey.
pub(crate) fn group_colour(look: &Look, state: yori_client::agents::State) -> Rgba {
    use yori_client::agents::State;
    let ui = &look.theme.ui;
    match state {
        State::NeedsYou => ui.needs_you_text,
        State::Finished => ui.running,
        State::Working => ui.accent,
        State::Idle | State::Exited => ui.label,
    }
}

/// One agent's row: its mark (16 px, the catalog's own; our
/// generic one for a program outside the catalog), its line,
/// where it runs, and its state when it isn't running.
pub(super) fn agent_row(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, a: &Listed, row: Rect) {
    use yori_client::agents::State;
    let ui = &look.theme.ui;
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    let target = Target::Agent { machine: a.machine.clone(), session: a.session.clone(), terminal: a.terminal.clone() };
    // Its session selected (its pane focused): highlighted here too.
    let selected = w
        .layout
        .focused()
        .and_then(|p| w.panes.get(&p))
        .is_some_and(|p| p.machine == a.machine && p.session.as_ref() == Some(&a.session));
    if selected || look.hover.as_ref() == Some(&target) {
        s.rect(row, if selected { ui.selected } else { ui.selected.with_alpha(0.6) }, row_look::RADIUS);
    }
    let icon = Rect::new(row.x + 6.0, row.y + (rows::ROW - 16.0) / 2.0, 16.0, 16.0);
    let exited = a.state == State::Exited;
    crate::ui::scene::mark(s, fonts, look, &if exited { a.mark.dulled() } else { a.mark.clone() }, icon);
    let mut end = row.right() - 6.0;
    // Working: our spinner and how long (from
    // its machine while it reports); unreachable says so.
    let unreachable = a.terminal_state == yori_client::TerminalState::Unreachable;
    if a.state == State::Working {
        let now = std::time::Instant::now();
        let took = a.held.map(rows::working_for).unwrap_or_default();
        let tw = fonts.measure(Face::Ui, small, &took);
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, end - tw, b, Face::Ui, small, ui.label, took);
        end -= tw + 6.0;
        spinner(s, end - 6.0, row.y + rows::ROW / 2.0, 12.0, ui.accent, now);
        end -= 12.0 + 8.0;
    } else if unreachable {
        let word = "unreachable";
        let sw = fonts.measure(Face::Ui, small, word);
        text(s, end - sw, baseline(fonts, Face::Ui, small, row.y, rows::ROW), Face::Ui, small, ui.label, word.into());
        end -= sw + 8.0;
    }
    let x = icon.right() + 8.0;
    let line = fonts.fit(Face::Ui, base, &format!("{} · {}", a.line, a.place()), (end - x).max(0.0));
    let colour = if exited { ui.label } else { ui.secondary };
    text(s, x, baseline(fonts, Face::Ui, base, row.y, rows::ROW), Face::Ui, base, colour, line);
    let on = w.machines.get(&a.machine).map(|m| m.name.clone()).unwrap_or_default();
    s.hit_area(row, target, format!("Agent {} on {on}", a.name));
}
