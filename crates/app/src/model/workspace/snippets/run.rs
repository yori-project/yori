//! Running a snippet as [`Workspace::snippet_plan`] says: its whole command
//! and Enter as one input to the focused terminal, or a new tab started on it
//! ([`super::start`]), or nothing and why. One way for a pick in Jump
//! anywhere and for `snippet.run`. The daemon still decides who may type; what
//! is checked here only says at once what it would refuse, or what would run
//! in parts or later.

use super::super::super::pane::{Pane, SeenPane};
use super::super::super::predict::Key;
use super::super::Workspace;
use super::super::paste::PASTE_START;
use super::plan::Plan;
use crate::language::messages::{refusals, snippets as says};
use crate::language::{Message, Said, Theirs};
use crate::model::layout::PaneId;

/// Enter, as a key sends it.
const ENTER: u8 = b'\r';

impl Workspace {
    /// `snippet.run <id>`: run the snippet where it says.
    pub(in super::super) fn run_snippet(&mut self, args: &[String]) -> Result<(), Said> {
        let [id] = args else { return Err(says::which().into()) };
        if self.is_pasting() {
            return Err(refusals::still_pasting().into());
        }
        let snippet = self.snippets.find(id).ok_or_else(|| says::no_such(Theirs::id(id)))?.clone();
        let plan = self.snippet_plan(&snippet);
        self.look_for_snippet(&snippet);
        match plan? {
            Plan::Here { pane, .. } => self.send_command(pane, &snippet.command)?,
            Plan::NewShell { machine, place } => self.start_shell_on(machine, place, &snippet.command)?,
            Plan::NewAgent { machine, agent_id, place, .. } => {
                self.start_agent_on(machine, &agent_id, place, &snippet.command)?;
            }
        }
        Ok(())
    }

    /// Hand `command` and Enter to `pane`'s program, while the pane has the
    /// keyboard.
    pub(in super::super) fn send_command(&mut self, pane: PaneId, command: &str) -> Result<(), Said> {
        let to = self.keyboard_pane().filter(|has| *has == pane).and_then(|pane| self.shown_pane(pane));
        let (Some(to), Some(p)) = (to, self.panes.get_mut(&pane)) else { return Err(refusals::not_on_screen().into()) };
        let mut bytes = p.screen.encode_paste(command);
        bytes.push(ENTER);
        // As a paste, it guesses nothing: the guesses before it close.
        p.predict.typed(Key::Other, &p.frame, true, std::time::Instant::now());
        p.scroll_to_bottom();
        if std::mem::take(&mut p.error_passes) {
            p.error = None;
        }
        self.type_into(&to, bytes);
        Ok(())
    }

    /// Why nothing can be run in `pane` now, whatever it is.
    pub(super) fn takes_no_snippet(&self, pane: &SeenPane) -> Option<Said> {
        if !pane.status.takes_keys() {
            return Some(pane.status.note().unwrap_or_else(|| refusals::still_starting().into()));
        }
        // It would be held, and run whenever the machine came back.
        if let Some(note) = &pane.machine_note {
            return Some(note.clone());
        }
        if self.takes_typing(pane.id) {
            return None;
        }
        if pane.presence.driver.is_none() {
            return Some(refusals::cant_drive().into());
        }
        Some(self.keys_go_nowhere(pane).words)
    }

    /// Why `command` wouldn't run as one in `pane`: its lines each run as
    /// they come, or a shell completes at its tab, unless the program there
    /// takes a paste as one.
    pub(in super::super) fn would_run_in_parts(&self, pane: &Pane, command: &str) -> Option<Said> {
        let would_run_in_parts: fn(Said) -> Message = match (command.contains('\n'), command.contains('\t')) {
            (true, _) => says::has_lines,
            (false, true) => says::has_tab,
            (false, false) => return None,
        };
        if pane.screen.encode_paste("x").starts_with(PASTE_START) {
            return None;
        }
        let program =
            pane.program.as_ref().map_or_else(|| says::the_program().into(), |p| Theirs::name(&p.name).into());
        Some(would_run_in_parts(program).into())
    }
}
