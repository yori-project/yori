//! The Connect card's run step: each step of connecting with its mark,
//! the one running now and the one that failed. Its own module as the
//! step that follows a connection as it happens.

use super::pieces::{Ink, button, field_box, link, para, text, wrap};
use super::{BUTTON, FIELD, Hit, STEP, look};
use crate::model::connect::{Asked, FieldId, Run, RunEnd, RunStep, StepState};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::scene::Scene;
use crate::ui::text::{Face, Fonts};

/// A step's mark at `(cx, cy)`: ticked, our spinner, a ring, or a red ✕.
pub(super) fn step_mark(s: &mut Scene, ink: &Ink, state: StepState, cx: f32, cy: f32) {
    let ui = &ink.look.theme.ui;
    let st = crate::ui::files::STROKE;
    match state {
        StepState::Done => {
            s.line((cx - 4.0, cy), (cx - 1.0, cy + 3.0), st, ui.running);
            s.line((cx - 1.0, cy + 3.0), (cx + 4.5, cy - 3.5), st, ui.running);
        }
        StepState::Current => crate::ui::sidebar::spinner(s, cx, cy, 13.0, ui.accent, std::time::Instant::now()),
        StepState::Pending => s.boxed(Rect::new(cx - 4.0, cy - 4.0, 8.0, 8.0), Rgba::default(), ui.label, st, 4.0),
        StepState::Failed => {
            let r = 3.5;
            s.line((cx - r, cy - r), (cx + r, cy + r), st, ui.needs_you_text);
            s.line((cx - r, cy + r), (cx + r, cy - r), st, ui.needs_you_text);
        }
    }
}

/// An SSH run followed: its steps, and under the one it's at its
/// question, or why it failed. Where it ends.
#[allow(clippy::too_many_arguments)] // a part of the card: where, and what
pub(super) fn run_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, inner: f32) -> f32 {
    let ui = &ink.look.theme.ui;
    let Some(run) = &w.connect.run else { return y };
    let (mut y, under, top) = (y + 6.0, s.items.len(), y + 6.0);
    let tx = x + 26.0;
    let room = inner - 26.0;
    for step in run.steps() {
        step_mark(s, ink, step.state, x + 8.0, y + STEP / 2.0);
        let (face, colour) = match step.state {
            StepState::Current => (Face::UiMedium, ui.text),
            StepState::Done => (Face::Ui, ui.secondary),
            StepState::Pending => (Face::Ui, ui.label),
            StepState::Failed => (Face::UiMedium, ui.needs_you_text),
        };
        let label = fonts.fit(face, ink.base, &step.label, room);
        text(s, fonts, face, ink.base, tx, y, STEP, colour, label);
        y += STEP;
        if let Some(detail) = &step.detail {
            y = para(s, fonts, ink.small, tx, y - 4.0, room, ui.label, detail) + 2.0;
        }
        match step.state {
            StepState::Current => y = run_now(s, w, run, step.step, ink, fonts, tx, y, room),
            StepState::Failed => y = run_failed(s, run, ink, fonts, tx, y, room),
            _ => {}
        }
    }
    // A run that ended without a step to fail (it said nothing): why, under all.
    if matches!(run.end, Some(RunEnd::Failed { .. })) && !run.steps().iter().any(|s| s.state == StepState::Failed) {
        y = run_failed(s, run, ink, fonts, tx, y, room);
    }
    look::section(s, ui, under, Rect::new(x, top, inner, y - top));
    y += 12.0;
    // While it goes on by itself, it can still be stopped.
    if run.end.is_none() {
        let line_h = ink.line_h();
        link(s, ink, fonts, tx, y + 4.0, line_h, "Cancel", Hit::CancelRun);
        y += line_h + 10.0;
    }
    y
}

/// Under the step a run is at: ssh's questions are in its terminal, the
/// plan, and its question as buttons. Where it ends.
#[allow(clippy::too_many_arguments)] // a part of the card: where, and what
fn run_now(
    s: &mut Scene,
    w: &Workspace,
    run: &Run,
    step: RunStep,
    ink: &Ink,
    fonts: &mut Fonts,
    x: f32,
    y: f32,
    room: f32,
) -> f32 {
    let ui = &ink.look.theme.ui;
    let line_h = ink.line_h();
    let mut y = y;
    if let Some(asks) = &run.asks {
        // ssh asks for a password (or a passphrase): asked here, typed into
        // its terminal.
        let said = yori_client::peer_text(asks);
        y = para(s, fonts, ink.small, x, y - 2.0, room, ui.muted, &said) + 2.0;
        let send_w = fonts.measure(Face::UiMedium, ink.base, "Send") + 28.0;
        let rect = Rect::new(x, y, (room - send_w - 8.0).max(60.0), FIELD);
        field_box(s, ink, fonts, w, FieldId::Password, rect, "", false);
        button(s, ink, fonts, rect.right() + 8.0, y + (FIELD - BUTTON) / 2.0, "Send", "Send", Hit::SendPassword, true);
        y = rect.bottom() + 8.0;
    } else if step == RunStep::Reach && run.reaching() {
        let said = "If SSH needs anything else of you:";
        y = para(s, fonts, ink.small, x, y - 2.0, room, ui.muted, said);
        link(s, ink, fonts, x, y, line_h, "Answer in a terminal", Hit::ShowRun(true));
        y += line_h + 6.0;
    }
    if step == RunStep::GoAhead && !run.plan.is_empty() {
        let lines: Vec<Vec<String>> =
            run.plan.iter().map(|l| wrap(fonts, Face::Ui, ink.small, l, room - 20.0)).collect();
        let n: usize = lines.iter().map(Vec::len).sum();
        let rect = Rect::new(x, y, room, 10.0 + n as f32 * line_h + 10.0);
        s.boxed(rect, ui.field, ui.divider, 1.0, 8.0);
        let mut ly = rect.y + 10.0;
        for line in lines.into_iter().flatten() {
            text(s, fonts, Face::Ui, ink.small, rect.x + 10.0, ly, line_h, ui.secondary, line);
            ly += line_h;
        }
        y = rect.bottom() + 6.0;
        if let Some(note) = &run.note {
            y = para(s, fonts, ink.small, x, y, room, ui.label, note) + 4.0;
        }
    }
    if let Some((asked, _)) = &run.question {
        let (question, yes, no) = match asked {
            Asked::GoOn => (None, "Install", "Cancel"),
            Asked::Linger => (Some("Keep its terminals running after you log out?"), "Keep them running", "Not now"),
        };
        if let Some(q) = question {
            y = para(s, fonts, ink.base, x, y, room, ui.text, q) + 4.0;
        }
        if run.answering.is_some() {
            text(s, fonts, Face::Ui, ink.small, x, y, BUTTON, ui.label, "Answered: going on…".into());
        } else {
            let bw = button(s, ink, fonts, x, y, yes, yes, Hit::Run(*asked, true), true);
            button(s, ink, fonts, x + bw + 8.0, y, no, no, Hit::Run(*asked, false), false);
        }
        y += BUTTON + 8.0;
    }
    y
}

/// Why a run failed: one plain line, what it took back, Try again,
/// Show details and Back. Where it ends.
#[allow(clippy::too_many_arguments)] // a part of the card: where, and what
fn run_failed(s: &mut Scene, run: &Run, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, room: f32) -> f32 {
    let ui = &ink.look.theme.ui;
    let Some(RunEnd::Failed { said, undone, .. }) = &run.end else { return y };
    let line_h = ink.line_h();
    let mut y = para(s, fonts, ink.base, x, y - 2.0, room, ui.needs_you_text, said);
    if let Some(undone) = undone {
        y = para(s, fonts, ink.small, x, y, room, ui.label, &yori_client::peer_text(undone));
    }
    y += 8.0;
    let bw = button(s, ink, fonts, x, y, "Try again", "Try again", Hit::TryAgain, true);
    button(s, ink, fonts, x + bw + 8.0, y, "Show details", "Show details", Hit::ShowRun(false), false);
    let back = fonts.measure(Face::Ui, ink.small, "Back");
    link(s, ink, fonts, x + room - back, y + (BUTTON - line_h) / 2.0, line_h, "Back", Hit::Back);
    y + BUTTON + 8.0
}
