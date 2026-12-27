//! Content layout for each step of the floating quick start card: progress
//! header, body copy, live status badge, step-specific controls (including
//! the inline group mini-diagram and installed-agent picker), and footer nav.

use super::PAD;
use super::language_line;
use crate::language::messages::{commands, quick_start, words};
use crate::language::{Message, Theirs};
use crate::model::catalog::Entry;
use crate::model::layout::Rect;
use crate::model::quick_start::{Hit, QuickStart, Step};
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Target, mark, over};
use crate::ui::text::Face;

/// Maximum agent rows listed in Step 5 so the card stays compact.
const MAX_AGENTS: usize = 6;
/// Height of an action or navigation button.
const BUTTON_H: f32 = 28.0;
/// Height of an agent selector row on Step 5.
const AGENT_ROW_H: f32 = 30.0;

/// Draw the body of `guide` starting at `at.y` (top = 0), returning its height.
pub(super) fn draw_body(c: &mut Canvas, w: &Workspace, guide: &QuickStart, at: Rect) -> f32 {
    let x = at.x + PAD;
    let inner = at.w - 2.0 * PAD;
    let mut y = draw_header(c, guide.step, Rect::new(x, PAD, inner, 22.0)) + 10.0;

    let title_set = Type { face: Face::UiSemibold, size: c.look.ui_size * 15.0 / 13.0, colour: c.ui().text };
    let title = c.look.show(guide.step.title());
    c.fitted_shown(Rect::new(x, y, inner, 22.0), title_set, title);
    y += 26.0;

    let body_set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().muted };
    y = draw_para(c, Rect::new(x, y, inner, 0.0), body_set, guide.step.body());
    y = draw_live_status(c, w, guide.step, x, y);
    y = draw_step_body(c, w, guide, Rect::new(x, y + 10.0, inner, 0.0));
    y = draw_footer(c, guide.step, Rect::new(x, y + 14.0, inner, BUTTON_H));
    y + PAD
}

/// Top progress bar: step dots, "N of M", and close `✕`.
fn draw_header(c: &mut Canvas, step: Step, row: Rect) -> f32 {
    let ui = c.ui();
    let cy = row.y + row.h / 2.0;
    for (i, _) in Step::ALL.iter().enumerate() {
        let active = i == step.index();
        let colour = if active {
            ui.accent
        } else if i < step.index() {
            ui.secondary
        } else {
            ui.border
        };
        c.s.dot(row.x + 4.0 + i as f32 * 11.0, cy, if active { 7.0 } else { 5.0 }, colour);
    }
    let small = Type { face: Face::UiMedium, size: c.look.ui_size * 11.0 / 13.0, colour: ui.label };
    let label = quick_start::progress(Theirs::number(step.index() + 1), Theirs::number(Step::ALL.len()));
    let label = c.look.show(label);
    let label_x = row.x + 4.0 + Step::ALL.len() as f32 * 11.0 + 6.0;
    c.text(Rect::new(label_x, row.y, 60.0, row.h), small, label);

    let close = Rect::new(row.right() - 22.0, row.y, 22.0, 22.0);
    let hovered = matches!(c.look.hover, Some(Target::QuickStart(Hit::Close)));
    c.s.rect(close, if hovered { ui.selected } else { over(ui.text.with_alpha(0.06), ui.dialog) }, 11.0);
    let (cx, cy, r) = (close.x + 11.0, close.y + 11.0, 3.8);
    let colour = if hovered { ui.text } else { ui.label };
    c.s.line((cx - r, cy - r), (cx + r, cy + r), 1.4, colour);
    c.s.line((cx - r, cy + r), (cx + r, cy - r), 1.4, colour);
    c.s.hit_area(close, Target::QuickStart(Hit::Close), c.look.show(quick_start::close()));
    row.bottom()
}

/// Live green status badge once the user tries the current step.
fn draw_live_status(c: &mut Canvas, w: &Workspace, step: Step, x: f32, y: f32) -> f32 {
    let note = match step {
        Step::Connect => quick_start::connected(),
        Step::Folders => quick_start::folders_open(),
        Step::Pins => quick_start::pinned(),
        Step::Groups => quick_start::grouped(),
        Step::QuickActions => quick_start::quick_actions_open(),
        Step::QuickAgent => return y,
    };
    if !w.quick_start_step_done(step) {
        return y;
    }
    let note = c.look.show(note);
    let ui = c.ui();
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.0 / 13.0, colour: ui.running };
    let tw = c.measure(set, note.text());
    let pill = Rect::new(x, y + 8.0, tw + 24.0, 22.0);
    c.s.rect(pill, ui.running.with_alpha(0.14), 6.0);
    let cy = pill.y + pill.h / 2.0;
    c.s.line((pill.x + 7.0, cy), (pill.x + 10.0, cy + 3.0), 1.5, ui.running);
    c.s.line((pill.x + 10.0, cy + 3.0), (pill.x + 15.0, cy - 3.0), 1.5, ui.running);
    c.text(Rect::new(pill.x + 19.0, pill.y, tw + 4.0, pill.h), set, note);
    pill.bottom()
}

/// Step-specific interactive content.
fn draw_step_body(c: &mut Canvas, w: &Workspace, guide: &QuickStart, at: Rect) -> f32 {
    match guide.step {
        Step::Connect => draw_connect_step(c, w, at),
        Step::Groups => draw_group_diagram(c, at),
        Step::QuickAgent => draw_agent_picker_step(c, w, at),
        step => step_action_button(w, step).map_or(at.y - 6.0, |btn| action_button(c, at, btn)),
    }
}

fn draw_connect_step(c: &mut Canvas, w: &Workspace, at: Rect) -> f32 {
    let add = Btn { label: commands::connect_machine(), hit: Hit::OpenConnect, primary: false };
    let below = action_button(c, at, add) + 12.0;
    language_line::draw(c, w, Rect::new(at.x, below, at.w, 0.0))
}

fn step_action_button(w: &Workspace, step: Step) -> Option<Btn> {
    let folders_needed = match step {
        Step::Folders => !w.quick_start_step_done(Step::Folders),
        Step::Pins => !w.quick_start_step_done(Step::Pins) && !w.quick_start_step_done(Step::Folders),
        _ => false,
    };
    if folders_needed {
        return Some(Btn { label: quick_start::show_folders(), hit: Hit::ShowFolders, primary: false });
    }
    if step == Step::QuickActions && !w.quick_start_step_done(Step::QuickActions) {
        return Some(Btn { label: quick_start::open_quick_actions(), hit: Hit::OpenQuickActions, primary: false });
    }
    None
}

/// Crisp inline diagram showing dragging one pin onto another to form a group.
fn draw_group_diagram(c: &mut Canvas, at: Rect) -> f32 {
    let ui = c.ui();
    let look = c.look;
    // Names a person might give their folders and group.
    let sample = |name: &str| look.show(Theirs::name(name));
    let small = look.ui_size * 11.0 / 13.0;
    let box_r = Rect::new(at.x, at.y, at.w, 64.0);
    c.s.boxed(box_r, over(ui.selected.with_alpha(0.35), ui.dialog), ui.border, 1.0, 8.0);
    let half = ((box_r.w - 40.0) / 2.0).max(80.0);
    let lx = box_r.x + 10.0;
    let p1 = Rect::new(lx, box_r.y + 10.0, half, 19.0);
    let p2 = Rect::new(lx, box_r.y + 34.0, half, 19.0);
    c.s.boxed(p1, ui.selected.with_alpha(0.7), ui.accent, 1.0, 4.0);
    c.s.rect(p2, ui.selected.with_alpha(0.45), 4.0);
    crate::ui::files::pin_icon(c.s, p1.x + 5.0, p1.y + 5.0, 9.0, true, ui.accent);
    crate::ui::files::pin_icon(c.s, p2.x + 5.0, p2.y + 5.0, 9.0, true, ui.label);
    c.text(
        Rect::new(p1.x + 18.0, p1.y, half - 20.0, p1.h),
        Type { face: Face::Ui, size: small, colour: ui.text },
        sample("api"),
    );
    c.text(
        Rect::new(p2.x + 18.0, p2.y, half - 20.0, p2.h),
        Type { face: Face::Ui, size: small, colour: ui.secondary },
        sample("web"),
    );
    let (ax, ay) = (lx + half + 10.0, box_r.y + box_r.h / 2.0);
    c.s.line((ax - 4.0, ay), (ax + 5.0, ay), 1.4, ui.label);
    c.s.line((ax + 2.0, ay - 3.0), (ax + 5.0, ay), 1.4, ui.label);
    c.s.line((ax + 2.0, ay + 3.0), (ax + 5.0, ay), 1.4, ui.label);
    let rx = ax + 12.0;
    c.text(
        Rect::new(rx, box_r.y + 8.0, half, 16.0),
        Type { face: Face::UiMedium, size: small, colour: ui.text },
        sample("product"),
    );
    let sub = Type { face: Face::Ui, size: small, colour: ui.secondary };
    c.text(Rect::new(rx + 10.0, box_r.y + 26.0, half - 10.0, 15.0), sub, sample("api"));
    c.text(Rect::new(rx + 10.0, box_r.y + 43.0, half - 10.0, 15.0), sub, sample("web"));
    box_r.bottom()
}

/// Interactive agent list and Start CTA on Step 5.
fn draw_agent_picker_step(c: &mut Canvas, w: &Workspace, at: Rect) -> f32 {
    let local = w.machines.local_id();
    let note_set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().label };
    if w.installs.looking(local) {
        return draw_para(c, at, note_set, quick_start::looking());
    }
    let agents = w.installed_agents_on(local);
    let Some(chosen) = w.quick_start_selected_agent() else {
        return draw_para(c, at, note_set, quick_start::no_agents());
    };
    let mut y = at.y;
    for entry in agents.iter().take(MAX_AGENTS) {
        let selected = chosen.id == entry.id;
        y = draw_agent_row(c, Rect::new(at.x, y, at.w, AGENT_ROW_H), entry, selected) + 3.0;
    }
    let label = quick_start::start(Theirs::name(&chosen.name));
    action_button(c, Rect::new(at.x, y + 6.0, at.w, 0.0), Btn { label, hit: Hit::StartAgent, primary: true })
}

/// One selectable agent row inside Step 5.
fn draw_agent_row(c: &mut Canvas, row: Rect, entry: &Entry, selected: bool) -> f32 {
    let ui = c.ui();
    let target = Target::QuickStart(Hit::SelectAgent(entry.id.clone()));
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = if selected {
        ui.selected
    } else if hovered {
        ui.selected.with_alpha(0.6)
    } else {
        over(ui.selected.with_alpha(0.25), ui.dialog)
    };
    c.s.boxed(row, fill, if selected { ui.accent } else { ui.border }, 1.0, 7.0);
    let icon = Rect::new(row.x + 8.0, row.y + (row.h - 15.0) / 2.0, 15.0, 15.0);
    mark(c.s, c.fonts, c.look, &entry.mark, icon);
    let set = Type {
        face: Face::UiMedium,
        size: c.look.ui_size * 12.0 / 13.0,
        colour: if selected || hovered { ui.text } else { ui.secondary },
    };
    let name = c.look.show(Theirs::name(&entry.name));
    c.fitted_shown(Rect::new(icon.right() + 8.0, row.y, (row.w - 54.0).max(0.0), row.h), set, name);
    if selected {
        let (cx, cy) = (row.right() - 16.0, row.y + row.h / 2.0);
        c.s.line((cx - 3.5, cy), (cx - 0.5, cy + 3.0), 1.6, ui.accent);
        c.s.line((cx - 0.5, cy + 3.0), (cx + 4.5, cy - 3.0), 1.6, ui.accent);
    }
    c.s.hit_area(row, target, c.look.show(quick_start::choose(Theirs::name(&entry.name))));
    row.bottom()
}

/// Bottom navigation bar: Back, Skip / Done, and Next.
fn draw_footer(c: &mut Canvas, step: Step, row: Rect) -> f32 {
    let mut lx = row.x;
    if step.prev().is_some() {
        let back = words::back();
        let w = button_width(c, &back);
        draw_button(c, Rect::new(lx, row.y, w, row.h), Btn { label: back, hit: Hit::Back, primary: false });
        lx += w + 8.0;
    }
    if step.next().is_some() {
        let (skip, next) = (quick_start::skip(), words::next());
        let sw = button_width(c, &skip);
        draw_button(c, Rect::new(lx, row.y, sw, row.h), Btn { label: skip, hit: Hit::Skip, primary: false });
        let nw = button_width(c, &next);
        draw_button(
            c,
            Rect::new(row.right() - nw, row.y, nw, row.h),
            Btn { label: next, hit: Hit::Next, primary: true },
        );
    } else {
        let done = words::done();
        let dw = button_width(c, &done);
        draw_button(
            c,
            Rect::new(row.right() - dw, row.y, dw, row.h),
            Btn { label: done, hit: Hit::Done, primary: false },
        );
    }
    row.bottom()
}

struct Btn {
    label: Message,
    hit: Hit,
    primary: bool,
}

fn action_button(c: &mut Canvas, at: Rect, btn: Btn) -> f32 {
    let rect = Rect::new(at.x, at.y, button_width(c, &btn.label), BUTTON_H);
    draw_button(c, rect, btn);
    rect.bottom()
}

fn button_width(c: &mut Canvas, label: &Message) -> f32 {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    let label = c.look.show(label.clone());
    (c.measure(set, label.text()) + 22.0).ceil()
}

fn draw_button(c: &mut Canvas, rect: Rect, btn: Btn) {
    let ui = c.ui();
    let target = Target::QuickStart(btn.hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let (fill, border, colour) = if btn.primary {
        let f = if hovered { over(ui.text.with_alpha(0.12), ui.accent) } else { ui.accent };
        (f, ui.accent, ui.text_on_accent)
    } else {
        let f = if hovered { ui.selected } else { ui.field };
        (f, ui.button_border, if hovered { ui.text } else { ui.secondary })
    };
    c.s.boxed(rect, fill, border, 1.0, 7.0);
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour };
    let label = c.look.show(btn.label);
    let tw = c.measure(set, label.text());
    c.text(Rect::new(rect.x + ((rect.w - tw) / 2.0).round(), rect.y, tw, rect.h), set, label.clone());
    c.s.hit_area(rect, target, label);
}

fn draw_para(c: &mut Canvas, at: Rect, set: Type, words: Message) -> f32 {
    let line_h = (set.size * 1.48).round();
    let mut y = at.y;
    let words = c.look.show(words);
    for line in c.wrap(set, &words, at.w) {
        c.text(Rect::new(at.x, y, at.w, line_h), set, line);
        y += line_h;
    }
    y
}
