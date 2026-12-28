//! The sidebar and its rail, drawn from the model's
//! rows (`model::sidebar`): from level with the panes' top (no row above: no logo;
//! Jump anywhere is at the tab strip's right end since the owner asked), every
//! machine with its state and star, under each its pins (with the sessions in
//! their folders), its other sessions and its folders, indented with no guide
//! line, "Shared with you", the agents section, and the footer (settings, "+
//! Add machine"). Only the rows in view are drawn. Collapsed, the sidebar is
//! the rail: 44 px of icons (its look is put to the owner).

mod chat_count;
mod icons;
mod machine_row;
pub(super) mod note;
mod rail;
mod row_people;
mod session_row;
mod terminal_row;

use super::canvas::Canvas;
use super::files::inline_field;
use super::scene::{Hit, Item, Look, Scene, Target, baseline};
use super::section_label::{self, Label};
use super::sidebar_card;
use super::text::{Face, Fonts};
use crate::language::Shown;
use crate::language::messages::sidebar;
use crate::language::{Said, Theirs};
use crate::model::blocks::{self, Places, Spot};
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::sidebar::{self as rows, Row};
use crate::model::sidebar_top;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
pub(super) use icons::{agents_icon, plus, server_icon, spinner, star, state_dot};
use machine_row::machine_row;
pub(super) use machine_row::{Drawn as MachineRowDrawn, add_drawn as add_machine_rows_drawn};
pub(super) use rail::{RAIL_CHIP, rail};
use session_row::{session_row, shared_row};
use std::time::SystemTime;
pub(super) use terminal_row::group_colour;
use terminal_row::{agent_row, terminal_row};

/// Below this, dragging the sidebar's edge snaps it to the rail.
pub const SNAP_TO_RAIL: f32 = 160.0;
pub(super) fn text(s: &mut Scene, x: f32, baseline: f32, face: Face, size: f32, colour: Rgba, text: impl Into<Shown>) {
    s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text: text.into() });
}

/// The full sidebar: the machines' rows and the agents', each scrolled in
/// its own part of the column, and the column's own logo, note and footer.
pub(super) fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(column) = s.places.spot(blocks::SIDEBAR) else { return };
    let span = sidebar_card::rows_span(column.content);
    let views = ListViews::of(&s.places);
    draw_machines(&mut Canvas { s, look, fonts }, w, views.machines, span);
    let (agents, total) = rows::agent_rows(w);
    let label = agents.first();
    let listed = AgentRows { rows: agents.get(1..).unwrap_or_default(), total, view: views.agents, span };
    draw_agents(&mut Canvas { s, look, fonts }, w, listed);
    // What scrolled out of each view is covered: the empty band above
    // (under macOS's window buttons), the agents' label and the footer go
    // over it.
    sidebar_card::cover_scrolled_out(s, look, column, views.between(column.slot));
    if let Some(label) = label {
        let y = views.agents.y - rows::AGENTS_LABEL;
        draw_row(s, w, look, fonts, label, y, column.slot, span, SystemTime::now());
    }
    // Where a pin or group dragged would go between rows.
    if let Some(line) = look.files.line {
        s.rect(line, look.theme.ui.accent, 1.0);
    }
    // The empty band above the rows, level with the tab strip and under
    // macOS's window buttons, moves the window.
    let top = sidebar_top::rows_top(w, &s.places);
    s.unnamed_area(Rect { h: top, ..column.slot }, Target::MoveWindow);
    super::logo::sidebar(s, w, look, fonts, span.0..span.1);
    let foot = sidebar_card::foot(column.content, super::footer::HEIGHT);
    let footer = Rect::new(span.0, foot, span.1 - span.0, super::footer::HEIGHT);
    note::draw(s, w, look, fonts, footer);
    super::footer::draw(s, w, look, fonts, footer);
}

/// Where the sidebar's lists show their rows, as wide as the column.
struct ListViews {
    machines: Rect,
    /// Under its label. Empty at the machines' foot with no agents.
    agents: Rect,
}

impl ListViews {
    fn of(places: &Places) -> ListViews {
        let view = |spot: Spot| Rect { y: spot.content.y, h: spot.content.h, ..spot.slot };
        let machines = places.spot(blocks::MACHINES);
        let foot = machines.map(|m| Rect { y: m.slot.bottom(), h: 0.0, ..m.slot });
        let agents = places.spot(blocks::AGENTS).map(view).or(foot).unwrap_or_default();
        let label = rows::AGENTS_LABEL;
        ListViews {
            machines: machines.map(view).unwrap_or_default(),
            agents: Rect { y: agents.y + label, h: (agents.h - label).max(0.0), ..agents },
        }
    }

    /// The bands of `column` over, between and under them.
    fn between(&self, column: Rect) -> [(f32, f32); 3] {
        let (first, last) = match self.machines.y <= self.agents.y {
            true => (self.machines, self.agents),
            false => (self.agents, self.machines),
        };
        [(column.y, first.y), (first.bottom(), last.y), (last.bottom(), column.bottom())]
    }
}

/// The machines' rows in `view`, `span` their left and right edges.
fn draw_machines(c: &mut Canvas, w: &Workspace, view: Rect, span: (f32, f32)) {
    let first = c.s.hits.len();
    let (placed, total) = rows::rows(w);
    let machines = MachineRows { placed: &placed, total, view, span };
    draw_machine_rows(Canvas { s: c.s, look: c.look, fonts: c.fonts }, w, machines);
    clip_hits(&mut c.s.hits[first..], view);
}

/// The agents' rows and their headings, and where they are drawn.
struct AgentRows<'a> {
    rows: &'a [rows::Placed],
    /// Their height together, their label's included.
    total: f32,
    view: Rect,
    span: (f32, f32),
}

fn draw_agents(c: &mut Canvas, w: &Workspace, agents: AgentRows) {
    let AgentRows { rows: listed, total, view, span } = agents;
    let first = c.s.hits.len();
    let label = rows::AGENTS_LABEL;
    let scroll = w.win().agents_scroll.clamp(0.0, (total - label - view.h).max(0.0));
    let now = SystemTime::now();
    for p in listed {
        draw_row(c.s, w, c.look, c.fonts, p, view.y + p.y - label - scroll, view, span, now);
    }
    clip_hits(&mut c.s.hits[first..], view);
}

/// Nothing out of `view` takes a click.
fn clip_hits(hits: &mut [Hit], view: Rect) {
    for hit in hits {
        let top = hit.rect.y.max(view.y);
        let bottom = hit.rect.bottom().min(view.bottom());
        hit.rect = Rect::new(hit.rect.x, top, hit.rect.w, (bottom - top).max(0.0));
    }
}

/// The machines' rows as laid out, and where they are drawn.
struct MachineRows<'a> {
    placed: &'a [rows::Placed],
    /// Their height together.
    total: f32,
    /// What of the sidebar shows them.
    view: Rect,
    /// Their left and right edges.
    span: (f32, f32),
}

/// The machines' rows, scrolled, with the field a new file or folder is named
/// in under the row of its folder.
fn draw_machine_rows(mut c: Canvas, w: &Workspace, rows: MachineRows) {
    let MachineRows { placed, total, view, span } = rows;
    let files = &c.look.files;
    let fields = inline_field::extra_height(placed, files);
    c.s.sidebar_fields = fields;
    let scroll = w.win().sidebar_scroll.clamp(0.0, (total + fields - view.h).max(0.0));
    let now = SystemTime::now();
    let mut top = view.y - scroll;
    for p in placed {
        draw_row(c.s, w, c.look, c.fonts, p, top + p.y, view, span, now);
        let below = Rect::new(span.0, top + p.y + p.h + rows::TREE_GAP, span.1 - span.0, rows::FOLDER_ROW);
        inline_field::draw_new_entry_under(&mut c, p, below, view);
        top += inline_field::extra_under(&p.row, files);
    }
}

/// One row of the sidebar, its top at `y`, if any of it is in `view`.
#[allow(clippy::too_many_arguments)]
fn draw_row(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    p: &rows::Placed,
    y: f32,
    view: Rect,
    (left, right): (f32, f32),
    now: SystemTime,
) {
    let ui = &look.theme.ui;
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    // Only rows in view: a thousand cost what thirty do. One partly
    // in view is drawn, and covered where it isn't.
    if y + p.h <= view.y || y >= view.bottom() {
        return;
    }
    // Under its machine, not set in (its row is a header),
    // further in only in a group or under a session; no guide line.
    let x = left + p.indent;
    let row = Rect::new(x, y, right - x, p.h);
    {
        match &p.row {
            Row::Section(section) => {
                section_label::draw(s, look, fonts, Label::of(*section), Rect::new(left, y, right - left, p.h))
            }
            Row::Machine(id) => {
                if let Some(m) = w.machines.get(id) {
                    machine_row(s, w, look, fonts, m, row, now);
                }
            }
            Row::SessionsLabel(_) => section_label::draw(s, look, fonts, Label::sessions(), row),
            Row::Session { machine, session, pin } => {
                if let Some(m) = w.machines.get(machine)
                    && let Some(sess) = m.sessions.iter().find(|x| &x.id == session)
                {
                    session_row(s, w, look, fonts, m, sess, row, *pin);
                }
            }
            Row::Terminal { machine, session, terminal, pin } => {
                if let Some(m) = w.machines.get(machine)
                    && let Some(sess) = m.sessions.iter().find(|x| &x.id == session)
                    && let Some(t) = sess.terminals.iter().find(|t| &t.id == terminal)
                {
                    terminal_row(s, w, look, fonts, m, sess, t, row, *pin);
                }
            }
            Row::AgentGroup(group) => {
                // A group under it: small, plain case, in its
                // own colour after its own still icon: Needs
                // you the needs-you red and an exclamation mark, Finished
                // the finished green and a check, Working the accent and a
                // lightning bolt, Idle grey and a pause, Exited the same
                // grey and a square.
                use yori_client::agents::State;
                let tiny = (base * 11.0 / 13.0).round();
                let h = (tiny * 1.3).round();
                let b = baseline(fonts, Face::UiMedium, tiny, y, h);
                let colour = group_colour(look, *group);
                let (cx, cy) = (x + 6.0 + 5.0, b - cap(tiny) / 2.0);
                let st = super::files::STROKE;
                match group {
                    State::NeedsYou => {
                        s.line((cx, cy - 4.5), (cx, cy + 1.5), st, colour);
                        s.dot(cx, cy + 4.0, 2.0, colour);
                    }
                    State::Finished => {
                        s.line((cx - 4.0, cy), (cx - 1.0, cy + 3.0), st, colour);
                        s.line((cx - 1.0, cy + 3.0), (cx + 4.5, cy - 3.5), st, colour);
                    }
                    State::Working => {
                        // A lightning bolt, stroked.
                        let pts =
                            [(cx + 1.5, cy - 5.0), (cx - 2.5, cy + 0.5), (cx + 1.0, cy + 0.5), (cx - 1.5, cy + 5.0)];
                        s.line(pts[0], pts[1], st, colour);
                        s.line(pts[1], pts[2], st, colour);
                        s.line(pts[2], pts[3], st, colour);
                    }
                    State::Idle => {
                        s.line((cx - 2.0, cy - 3.5), (cx - 2.0, cy + 3.5), st, colour);
                        s.line((cx + 2.0, cy - 3.5), (cx + 2.0, cy + 3.5), st, colour);
                    }
                    State::Exited => {
                        s.boxed(Rect::new(cx - 3.5, cy - 3.5, 7.0, 7.0), Rgba::default(), colour, st, 1.5);
                    }
                }
                text(s, x + 6.0 + 16.0, b, Face::UiMedium, tiny, colour, look.show(rows::heading(*group)));
            }
            Row::More { .. } | Row::KeptUnseen { .. } => {
                let b = baseline(fonts, Face::Ui, small, y, p.h);
                if let Some(note) = p.row.note() {
                    text(s, x + 6.0, b, Face::Ui, small, ui.label, look.show(note));
                }
            }
            Row::Shared { machine, session } => {
                if let Some(m) = w.machines.get(machine) {
                    shared_row(s, w, look, fonts, m, session, row, now);
                }
            }
            Row::Agent(a) => agent_row(s, w, look, fonts, a, row),
            files => super::files::row(s, w, look, fonts, files, row, &look.files),
        }
    }
}

/// What pointing at `what`'s row on `m` says a click does.
fn go_to(w: &Workspace, m: &MachineView, what: impl Into<Said>) -> Said {
    if &m.id == w.machines.local_id() {
        return sidebar::go_to(what).into();
    }
    sidebar::go_to_on(what, Theirs::name(&m.name)).into()
}

/// The sidebar's text: the app's own size.
pub(super) fn text_size(look: &Look) -> f32 {
    look.ui_size
}

/// The cap height of UI text of `size`: what an icon beside it is as tall
/// as.
pub(super) fn cap(size: f32) -> f32 {
    (size * 0.7).round()
}

/// How tall a row's `>_` is beside text of `size` (a
/// little under the capitals, so it doesn't outweigh the name).
fn prompt_height(size: f32) -> f32 {
    (size * 0.58).round()
}

#[cfg(test)]
mod tests;
