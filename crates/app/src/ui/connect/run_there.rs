//! "On the other machine, wherever it is, run" (the board
//! `AddMachineAnywhere`): a command in a box with Copy ("Copied" once it
//! is on the clipboard), and a line under it. The paste step's first step
//! and the show step both say it.

use super::pieces::{Ink, button, button_w, mono_lines, para, text};
use super::{BUTTON, Hit};
use crate::language::messages::{commands, connect, sharing};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::ui::scene::Scene;
use crate::ui::text::{Face, Fonts};

/// A line of the command's box.
const LINE: f32 = 18.0;
/// The box's padding, across and down.
const PAD: (f32, f32) = (11.0, 7.0);

/// What the block says.
pub(super) struct RunThere<'a> {
    /// The command, as it is copied.
    pub command: &'a str,
    /// The line under it.
    pub after: Shown,
    /// It is on the clipboard: its Copy says "Copied".
    pub copied: bool,
}

/// The block from `at`'s top, as wide as `at`. Where it ends.
pub(super) fn run_there(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect, said: &RunThere) -> f32 {
    let ui = &ink.look.theme.ui;
    let size = (ink.base * 14.0 / 13.0).round();
    let lead = ink.show(connect::run_there());
    text(s, fonts, Face::UiSemibold, size, at.x, at.y, 20.0, ui.text, lead);
    let y = at.y + 20.0 + 10.0;
    // As wide as "Copied", so the box doesn't move when it says so.
    let copied = ink.show(sharing::copied());
    let bw = button_w(fonts, ink, &copied);
    let room = at.w - bw - 10.0;
    let lines = mono_lines(fonts, ink.small, &ink.show(Theirs::code(said.command)), room - 2.0 * PAD.0);
    let height = (lines.len() as f32 * LINE + 2.0 * PAD.1).max(BUTTON);
    s.rect(Rect::new(at.x, y, room, height), ui.field, 9.0);
    let top = y + (height - lines.len() as f32 * LINE) / 2.0;
    for (i, line) in lines.into_iter().enumerate() {
        text(s, fonts, Face::Mono, ink.small, at.x + PAD.0, top + i as f32 * LINE, LINE, ui.text, line);
    }
    let label = if said.copied { copied } else { ink.show(commands::copy()) };
    let name = ink.show(connect::copy_line(Theirs::code(said.command)));
    button(s, ink, fonts, at.x + room + 10.0, y, &label, &name, Hit::Copy(said.command.to_string()), false);
    para(s, fonts, ink.small, at.x, y + height + 10.0, at.w, ui.label, &said.after)
}
