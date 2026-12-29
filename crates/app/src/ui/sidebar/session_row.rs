//! A session's row in the sidebar, and a session shared with you: its
//! name, its people and its terminals' state. Its own module as the rows
//! of sessions, apart from the terminals in them.

use super::icons::{avatar, row_icon};
use super::row_people::{RowLook, RowPeople, push_hits};
use super::{text, text_size};
use crate::language::messages::{sidebar, words};
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::person_card::{Place, SidebarRow};
use crate::model::presence;
use crate::model::sidebar::{self as rows};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::row_look;
use crate::ui::scene::{Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};
use std::time::SystemTime;
use yori_client::{PinId, TerminalState};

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
    pin: Option<PinId>,
) {
    let under_pin = pin.is_some();
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    let selected = has_the_keyboard(s, w, m, &session.id);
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
    let running = rows::session_state(&session.terminals) == TerminalState::Running && alpha == 1.0;
    let look_of = rows::session_look(w, m, session);
    let b = baseline(fonts, Face::Ui, base, row.y, rows::ROW);
    // A shell's `>_` dulled, so the name leads.
    let colour = if running { ui.label } else { ui.label.with_alpha(alpha * 0.7) };
    row_icon(s, fonts, look, look_of.agent.as_ref().map(|(_, m)| m), running, row.x + 6.0, b, base, colour);
    let meta = rows::session_meta(m, session);
    let whole = meta.as_ref().map(|meta| meta.whole());
    let copy = SidebarRow { terminal: None, pin };
    let people = if meta.is_none() { RowPeople::of(w, m, session, copy) } else { RowPeople::none(m, session, copy) };
    // Two lines: "lost (kept)" where the words go, and the rest ("comes
    // back when lab next starts") under the name, from under the dot.
    let (meta, more) = meta.map_or((None, None), |meta| (Some(look.show(meta.state)), meta.under));
    let right_w = match &meta {
        Some(meta) => fonts.measure(Face::Ui, small, meta.text()).min(row.w * 0.6) + 8.0,
        None => people.width(fonts, small),
    };
    // More agents than the one whose mark is shown: "+1" after the name.
    let extra = (look_of.more > 0).then(|| look.show(Theirs::number(format!("+{}", look_of.more))));
    let extra_w = extra.as_ref().map_or(0.0, |e| fonts.measure(Face::Ui, small, e.text()) + 6.0);
    let name_x = row.x + 26.0;
    // One line: "yori · its agent's title", cut where it
    // must; under a pin just the title, the pin saying where.
    let of = Theirs::name(&session.name);
    let line: Said = match &look_of.subtitle {
        Some(title) if under_pin => Theirs::name(title).into(),
        Some(title) => words::joined(of.clone(), Theirs::name(title)).into(),
        None => of.clone().into(),
    };
    let name =
        fonts.fit_shown(Face::Ui, base, look.show(line), (row.right() - 6.0 - name_x - right_w - extra_w).max(0.0));
    let colour = if selected { ui.text } else { ui.secondary };
    let name_w = fonts.measure(Face::Ui, base, name.text());
    text(s, name_x, b, Face::Ui, base, colour.with_alpha(alpha), name);
    if let Some(extra) = extra {
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, name_x + name_w + 6.0, b, Face::Ui, small, ui.label.with_alpha(alpha), extra);
    }
    if let Some(more) = more {
        let x = name_x;
        let more = fonts.fit_shown(Face::Ui, small, look.show(more), (row.right() - 6.0 - x).max(0.0));
        let b = baseline(fonts, Face::Ui, small, row.y + rows::ROW - 4.0, 16.0);
        text(s, x, b, Face::Ui, small, ui.label.with_alpha(alpha), more);
    }
    if let Some(meta) = meta {
        let meta = fonts.fit_shown(Face::Ui, small, meta, right_w - 8.0);
        let mw = fonts.measure(Face::Ui, small, meta.text());
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, row.right() - 6.0 - mw, b, Face::Ui, small, ui.label.with_alpha(alpha), meta);
    }
    // In their colours, ringed in the row's (the board's).
    let at = RowLook { row, ring: ui.window, label: ui.label, alpha, small };
    let hits = people.draw(s, look, fonts, &at);
    let mut label = super::go_to(w, m, of);
    if let Some(whole) = whole {
        label = words::joined(label, whole).into();
    }
    s.hit_area(row, target, look.show(label));
    push_hits(s, look, hits);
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
    let selected = has_the_keyboard(s, w, m, session);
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
    let owner = presence::owner_of(&m.name, &m.id, listed);
    match &owner {
        Some(owner) => avatar(s, look, fonts, owner, place, Rgba::default(), alpha),
        None => {
            s.rect(place, ui.tab_divider.with_alpha(alpha), 8.0);
            let tiny = base * 9.0 / 13.0;
            let letter = presence::initial(&m.name);
            let lw = fonts.measure(Face::UiSemibold, tiny, &letter);
            let b = baseline(fonts, Face::UiSemibold, tiny, place.y, 16.0);
            let colour = ui.secondary.with_alpha(alpha);
            text(
                s,
                (place.x + (16.0 - lw) / 2.0).round(),
                b,
                Face::UiSemibold,
                tiny,
                colour,
                look.show(Theirs::initials(letter)),
            );
        }
    }
    let avatar = place;
    let mut end = row.right() - 6.0;
    if hovered {
        let label = look.show(sidebar::leave());
        let tw = fonts.measure(Face::UiMedium, small, label.text());
        let bt = Rect::new(end - tw - 12.0, row.y + (rows::ROW - 22.0) / 2.0, tw + 12.0, 22.0);
        if look.hover.as_ref() == Some(&leave) {
            s.rect(bt, ui.selected, 5.0);
        }
        let by = baseline(fonts, Face::UiMedium, small, bt.y, bt.h);
        text(s, bt.x + 6.0, by, Face::UiMedium, small, ui.muted, label);
        s.hit_area(bt, leave, look.show(sidebar::leave_session(Theirs::name(&r.name), Theirs::name(&m.name))));
        end = bt.x - 6.0;
    } else if let Some(meta) = rows::shared_meta(m, r.role, now) {
        let meta = fonts.fit_shown(Face::Ui, small, look.show(meta), row.w * 0.55);
        let mw = fonts.measure(Face::Ui, small, meta.text());
        let b = baseline(fonts, Face::Ui, small, row.y, rows::ROW);
        text(s, end - mw, b, Face::Ui, small, ui.label.with_alpha(alpha), meta);
        end -= mw + 8.0;
    }
    let x = avatar.right() + 8.0;
    let says = words::joined(Theirs::name(&m.name), Theirs::name(&r.name));
    let name = fonts.fit_shown(Face::Ui, base, look.show(says), (end - x).max(0.0));
    let colour = if selected { ui.text } else { ui.secondary };
    text(s, x, baseline(fonts, Face::Ui, base, row.y, rows::ROW), Face::Ui, base, colour.with_alpha(alpha), name);
    // The row under the button, so the button is on top.
    let label = look.show(sidebar::go_to_on(Theirs::name(&r.name), Theirs::name(&m.name)));
    s.hit_area(row, target, label);
    let under = s.hits.len() - 1 - usize::from(hovered);
    s.hits[under..].rotate_right(1);
    // Its owner's card, over the row.
    if let Some(owner) = owner {
        let of = Place::SharedOwner { machine: m.id.clone(), session: session.clone() };
        s.hit_area(avatar, Target::Person(of), look.show(owner.tooltip()));
    }
}

/// Whether the pane the keyboard types in shows `session` of `m`.
fn has_the_keyboard(s: &Scene, w: &Workspace, m: &MachineView, session: &yori_client::SessionId) -> bool {
    let pane = s.keyboard.and_then(|pane| w.panes.get(&pane));
    pane.is_some_and(|pane| pane.machine == m.id && pane.session.as_ref() == Some(session))
}
