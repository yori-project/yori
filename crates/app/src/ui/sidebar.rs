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
use super::scene::{Hit, Item, Look, Scene, baseline};
use super::section_label::{self, Label};
use super::text::Face;
use crate::language::Shown;
use crate::language::messages::sidebar;
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::sidebar::{self as rows, Row};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
pub(super) use icons::{agents_icon, plus, server_icon, spinner, star, state_dot};
use machine_row::machine_row;
pub(super) use machine_row::{Drawn as MachineRowDrawn, add_drawn as add_machine_rows_drawn};
pub(super) use rail::{RAIL_CHIP, strip};
use session_row::{session_row, shared_row};
use std::time::SystemTime;
pub(super) use terminal_row::group_colour;
use terminal_row::{agent_row, terminal_row};

pub(super) fn text(s: &mut Scene, x: f32, baseline: f32, face: Face, size: f32, colour: Rgba, text: impl Into<Shown>) {
    s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text: text.into() });
}

/// Nothing out of `view` takes a click.
pub(super) fn clip_hits(hits: &mut [Hit], view: Rect) {
    for hit in hits {
        let top = hit.rect.y.max(view.y);
        let bottom = hit.rect.bottom().min(view.bottom());
        hit.rect = Rect::new(hit.rect.x, top, hit.rect.w, (bottom - top).max(0.0));
    }
}

/// Where a list's rows are drawn, and when.
pub(super) struct ListedRows {
    /// What of the card shows them.
    pub view: Rect,
    /// Their left and right edges.
    pub span: (f32, f32),
    pub now: SystemTime,
}

/// Rows, and how high they are together.
type MeasuredRows<'a> = (&'a [rows::Placed], f32);

/// The machines' rows, with how high they are together, scrolled by `scroll`, with the
/// field a new file or folder is named in under the row of its folder.
pub(super) fn draw_machine_rows(
    c: &mut Canvas,
    w: &Workspace,
    rows: MeasuredRows<'_>,
    scroll: f32,
    listed: &ListedRows,
) {
    let (placed, total) = rows;
    let (view, span) = (listed.view, listed.span);
    let files = &c.look.files;
    let fields = inline_field::extra_height(placed, files);
    c.s.sidebar_fields = fields;
    let mut top = view.y - scroll.clamp(0.0, (total + fields - view.h).max(0.0));
    for p in placed {
        draw_row(c, w, p, top + p.y, listed);
        let below = Rect::new(span.0, top + p.y + p.h + rows::TREE_GAP, span.1 - span.0, rows::FOLDER_ROW);
        inline_field::draw_new_entry_under(c, p, below, view);
        top += inline_field::extra_under(&p.row, files);
    }
}

/// One row of a list, its top at `y`, if any of it is in view.
pub(super) fn draw_row(c: &mut Canvas, w: &Workspace, p: &rows::Placed, y: f32, listed: &ListedRows) {
    let ListedRows { view, span: (left, right), now } = *listed;
    let Canvas { s, look, fonts } = c;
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
