//! "Let another device add this one" for anywhere (the
//! board `AddMachineAnywhere`): this machine's
//! window waiting at its relay, `yori pair <its y1: address>` to run on
//! the other machine, and the time it has left, counted down a second at
//! a time from the daemon's own.

use super::pieces::{Ink, button, button_w, para, text};
use super::run_there::{RunThere, run_there};
use super::{BUTTON, Hit, look};
use crate::language::messages::connect;
use crate::model::connect::anywhere::waiting_line;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::App;
use crate::ui::scene::Scene;
use crate::ui::text::{Face, Fonts};
use std::time::Instant;

/// The step from `at`'s top: the command on a soft card, who is let in,
/// and Stop waiting. Where it ends.
pub(super) fn show_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let c = &w.connect;
    let Some((address, ends)) = c.window_anywhere() else { return at.y };
    let command = format!("yori pair {}", address.text);
    let left = ends.map(|ends| ends.saturating_duration_since(Instant::now()));
    let after = ink.show(waiting_line(&w.machines.local().name, left));
    let said = RunThere { command: &command, after, copied: c.anywhere.copied.as_deref() == Some(&command) };
    let under = s.items.len();
    let bottom = run_there(s, ink, fonts, Rect::new(at.x, at.y + 8.0, at.w, 0.0), &said) + 8.0;
    look::section(s, ui, under, Rect::new(at.x, at.y, at.w, bottom - at.y));
    let y = bottom + 18.0;
    let stop = ink.show(connect::stop_waiting());
    let bw = button_w(fonts, ink, &stop);
    button(s, ink, fonts, at.x + at.w - bw, y, &stop, &stop, Hit::Answer(false), false);
    let who = fonts.fit_shown(Face::Ui, ink.small, ink.show(connect::will_own()), at.w - bw - 12.0);
    text(s, fonts, Face::Ui, ink.small, at.x, y, BUTTON, ui.label, who);
    let note = c.pairing.as_ref().and_then(|p| p.note.clone());
    match note {
        Some(note) => para(s, fonts, ink.small, at.x, y + BUTTON + 8.0, at.w, ui.label, &ink.show(note)),
        None => y + BUTTON,
    }
}

impl App {
    /// The show step's time left moves on: a frame each time it says
    /// something new, and none while it isn't shown. When it next does.
    pub(in crate::ui) fn window_turn(&mut self, now: Instant) -> Option<Instant> {
        if self.window_due.is_some_and(|t| t <= now) {
            self.window_due = None;
            self.timer_frame("a pairing window's time left");
        }
        self.window_due = self.workspace.connect.next_tick(now);
        self.window_due
    }
}
