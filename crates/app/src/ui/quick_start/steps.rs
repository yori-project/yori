//! Content layout for each step of the floating quick start card: progress
//! header, body copy, live status badge, step-specific controls (including
//! the inline group mini-diagram and installed-agent picker), and footer nav.

use super::PAD;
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
    c.fitted(Rect::new(x, y, inner, 22.0), title_set, guide.step.title());
    y += 26.0;

    let body_set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().muted };
    y = draw_para(c, Rect::new(x, y, inner, 0.0), body_set, guide.step.body());
    y = draw_live_status(c, w, guide.step, x, y);
    y = draw_step_body(c, w, guide, Rect::new(x, y + 10.0, inner, 0.0));
    y = draw_footer(c, guide.step, Rect::new(x, y + 14.0, inner, BUTTON_H));
    y + PAD
}

/// Top progress bar: five dots, "N of 5", and close `✕`.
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
    let label = format!("{} of {}", step.index() + 1, Step::ALL.len());
    c.text(Rect::new(row.x + 62.0, row.y, 60.0, row.h), small, label);

    let close = Rect::new(row.right() - 22.0, row.y, 22.0, 22.0);
    let hovered = matches!(c.look.hover, Some(Target::QuickStart(Hit::Close)));
    c.s.rect(close, if hovered { ui.selected } else { over(ui.text.with_alpha(0.06), ui.dialog) }, 11.0);
    let (cx, cy, r) = (close.x + 11.0, close.y + 11.0, 3.8);
    let colour = if hovered { ui.text } else { ui.label };
    c.s.line((cx - r, cy - r), (cx + r, cy + r), 1.4, colour);
    c.s.line((cx - r, cy + r), (cx + r, cy - r), 1.4, colour);
    c.s.hit_area(close, Target::QuickStart(Hit::Close), "Close quick start");
    row.bottom()
}

/// Live green status badge once the user tries the current step.
fn draw_live_status(c: &mut Canvas, w: &Workspace, step: Step, x: f32, y: f32) -> f32 {
    let note = match step {
        Step::Connect if w.quick_start_step_done(step) => Some("Machine connected"),
        Step::Folders if w.quick_start_step_done(step) => Some("Folders open — click any file to view it"),
        Step::Pins if w.quick_start_step_done(step) => Some("Folder pinned — hover it for quick actions"),
        Step::Groups if w.quick_start_step_done(step) => Some("Group created"),
        _ => None,
    };
    let Some(note) = note else { return y };
    let ui = c.ui();
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.0 / 13.0, colour: ui.running };
    let tw = c.measure(set, note);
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
        Step::Connect => action_button(c, at, Btn { label: "Add a machine", hit: Hit::OpenConnect, primary: false }),
        Step::Folders if !w.quick_start_step_done(Step::Folders) => {
            action_button(c, at, Btn { label: "Show folders", hit: Hit::ShowFolders, primary: false })
        }
        Step::Pins if !w.quick_start_step_done(Step::Pins) && !w.quick_start_step_done(Step::Folders) => {
            action_button(c, at, Btn { label: "Show folders to pin one", hit: Hit::ShowFolders, primary: false })
        }
        Step::Groups => draw_group_diagram(c, at),
        Step::QuickAgent => draw_agent_picker_step(c, w, at),
        _ => at.y - 6.0,
    }
}

/// Crisp inline diagram showing dragging one pin onto another to form a group.
fn draw_group_diagram(c: &mut Canvas, at: Rect) -> f32 {
    let ui = c.ui();
    let small = c.look.ui_size * 11.0 / 13.0;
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
        "api",
    );
    c.text(
        Rect::new(p2.x + 18.0, p2.y, half - 20.0, p2.h),
        Type { face: Face::Ui, size: small, colour: ui.secondary },
        "web",
    );
    let (ax, ay) = (lx + half + 10.0, box_r.y + box_r.h / 2.0);
    c.s.line((ax - 4.0, ay), (ax + 5.0, ay), 1.4, ui.label);
    c.s.line((ax + 2.0, ay - 3.0), (ax + 5.0, ay), 1.4, ui.label);
    c.s.line((ax + 2.0, ay + 3.0), (ax + 5.0, ay), 1.4, ui.label);
    let rx = ax + 12.0;
    c.text(
        Rect::new(rx, box_r.y + 8.0, half, 16.0),
        Type { face: Face::UiMedium, size: small, colour: ui.text },
        "product",
    );
    let sub = Type { face: Face::Ui, size: small, colour: ui.secondary };
    c.text(Rect::new(rx + 10.0, box_r.y + 26.0, half - 10.0, 15.0), sub, "api");
    c.text(Rect::new(rx + 10.0, box_r.y + 43.0, half - 10.0, 15.0), sub, "web");
    box_r.bottom()
}

/// Interactive agent list and Start CTA on Step 5.
fn draw_agent_picker_step(c: &mut Canvas, w: &Workspace, at: Rect) -> f32 {
    let local = w.machines.local_id();
    let note_set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().label };
    if w.installs.looking(local) {
        return draw_para(c, at, note_set, "Looking for installed agents on this machine…");
    }
    let agents = w.installed_agents_on(local);
    if agents.is_empty() {
        return draw_para(
            c,
            at,
            note_set,
            "No catalog agents were found on this machine yet. Install one and Yori will detect it automatically.",
        );
    }
    let chosen = w.quick_start_selected_agent().map(|e| e.id.as_str());
    let mut y = at.y;
    for entry in agents.iter().take(MAX_AGENTS) {
        let selected = chosen == Some(entry.id.as_str());
        y = draw_agent_row(c, Rect::new(at.x, y, at.w, AGENT_ROW_H), entry, selected) + 3.0;
    }
    let label =
        w.quick_start_selected_agent().map_or_else(|| "Start agent".to_string(), |e| format!("Start {}", e.name));
    action_button(c, Rect::new(at.x, y + 6.0, at.w, 0.0), Btn { label: &label, hit: Hit::StartAgent, primary: true })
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
    c.fitted(Rect::new(icon.right() + 8.0, row.y, (row.w - 54.0).max(0.0), row.h), set, &entry.name);
    if selected {
        let (cx, cy) = (row.right() - 16.0, row.y + row.h / 2.0);
        c.s.line((cx - 3.5, cy), (cx - 0.5, cy + 3.0), 1.6, ui.accent);
        c.s.line((cx - 0.5, cy + 3.0), (cx + 4.5, cy - 3.0), 1.6, ui.accent);
    }
    c.s.hit_area(row, target, format!("Choose {} as preferred agent", entry.name));
    row.bottom()
}

/// Bottom navigation bar: Back, Skip / Done, and Next.
fn draw_footer(c: &mut Canvas, step: Step, row: Rect) -> f32 {
    let mut lx = row.x;
    if step.prev().is_some() {
        let w = button_width(c, "Back");
        draw_button(c, Rect::new(lx, row.y, w, row.h), Btn { label: "Back", hit: Hit::Back, primary: false });
        lx += w + 8.0;
    }
    if step.next().is_some() {
        let sw = button_width(c, "Skip");
        draw_button(c, Rect::new(lx, row.y, sw, row.h), Btn { label: "Skip", hit: Hit::Skip, primary: false });
        let nw = button_width(c, "Next");
        draw_button(
            c,
            Rect::new(row.right() - nw, row.y, nw, row.h),
            Btn { label: "Next", hit: Hit::Next, primary: true },
        );
    } else {
        let dw = button_width(c, "Done");
        draw_button(
            c,
            Rect::new(row.right() - dw, row.y, dw, row.h),
            Btn { label: "Done", hit: Hit::Done, primary: false },
        );
    }
    row.bottom()
}

struct Btn<'a> {
    label: &'a str,
    hit: Hit,
    primary: bool,
}

fn action_button(c: &mut Canvas, at: Rect, btn: Btn<'_>) -> f32 {
    let rect = Rect::new(at.x, at.y, button_width(c, btn.label), BUTTON_H);
    draw_button(c, rect, btn);
    rect.bottom()
}

fn button_width(c: &mut Canvas, label: &str) -> f32 {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    (c.measure(set, label) + 22.0).ceil()
}

fn draw_button(c: &mut Canvas, rect: Rect, btn: Btn<'_>) {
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
    let tw = c.measure(set, btn.label);
    c.text(Rect::new(rect.x + ((rect.w - tw) / 2.0).round(), rect.y, tw, rect.h), set, btn.label);
    c.s.hit_area(rect, target, btn.label);
}

fn draw_para(c: &mut Canvas, at: Rect, set: Type, text: &str) -> f32 {
    let line_h = (set.size * 1.48).round();
    let mut y = at.y;
    for line in c.wrap(set, text, at.w) {
        c.text(Rect::new(at.x, y, at.w, line_h), set, line);
        y += line_h;
    }
    y
}
