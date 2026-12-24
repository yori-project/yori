//! Running a snippet in the focused terminal: its whole command and Enter as
//! one input, or nothing and why. One way for a pick in Jump anywhere and
//! for `snippet.run`. The daemon still decides who may type; what is checked
//! here only says at once what it would refuse, or what would run in parts
//! or later.

use super::super::super::pane::Pane;
use super::super::super::predict::Key;
use super::super::Workspace;
use super::super::effect::Effect;
use super::super::paste::PASTE_START;

/// Enter, as a key sends it.
const ENTER: u8 = b'\r';

impl Workspace {
    /// `snippet.run <id>`: hand the snippet's command and Enter to the
    /// focused terminal.
    pub(in super::super) fn run_snippet(&mut self, args: &[String]) -> Result<(), String> {
        let [id] = args else { return Err("run which snippet? `snippet.run` needs its id".into()) };
        if self.is_pasting() {
            return Err("a paste is still being sent".into());
        }
        let command = self.snippets.find(id).ok_or_else(|| format!("there's no snippet `{id}`"))?.command.clone();
        let pane = self.layout.focused().ok_or("there's no terminal to run it in")?;
        let p = self.panes.get(&pane).ok_or("there's no terminal to run it in")?;
        if let Some(why) = self.takes_no_snippet(p).or_else(|| self.would_run_in_parts(p, &command)) {
            return Err(why);
        }
        let mut bytes = p.screen.encode_paste(&command);
        bytes.push(ENTER);
        let now = std::time::Instant::now();
        if let Some(p) = self.panes.get_mut(&pane) {
            // As a paste, it guesses nothing: the guesses before it close.
            p.predict.typed(Key::Other, &p.frame, true, now);
            p.scroll_to_bottom();
            if std::mem::take(&mut p.error_passes) {
                p.error = None;
            }
        }
        self.effects.push(Effect::Input { pane, bytes });
        Ok(())
    }

    /// Why nothing can be run in `pane` now, whatever it is.
    pub(in super::super) fn takes_no_snippet(&self, pane: &Pane) -> Option<String> {
        if !pane.status.takes_keys() {
            return Some(pane.status.note().unwrap_or_else(|| "its terminal is still starting".into()));
        }
        // It would be held, and run whenever the machine came back.
        if let Some(note) = &pane.machine_note {
            return Some(note.clone());
        }
        if self.takes_typing(pane.id) {
            return None;
        }
        if pane.presence.driver.is_none() {
            return Some("viewers can't drive".into());
        }
        Some(self.keys_go_nowhere(pane).0)
    }

    /// Why `command` wouldn't run as one in `pane`: its lines each run as
    /// they come, or a shell completes at its tab, unless the program there
    /// takes a paste as one.
    fn would_run_in_parts(&self, pane: &Pane, command: &str) -> Option<String> {
        let what = match (command.contains('\n'), command.contains('\t')) {
            (true, _) => "has several lines",
            (false, true) => "has a tab in it",
            (false, false) => return None,
        };
        if pane.screen.encode_paste("x").starts_with(PASTE_START) {
            return None;
        }
        let program = pane.program.as_ref().map_or("the program here", |p| p.name.as_str());
        Some(format!("this snippet {what}, and {program} doesn't take a paste as one: it would run in parts"))
    }

    /// What a snippet would run in, where the focused terminal's program is
    /// known and isn't a shell: by its name in the catalog, else the one the
    /// daemon gives it.
    pub fn snippet_runs_in(&self) -> Option<String> {
        let program = self.layout.focused().and_then(|p| self.panes.get(&p))?.program.as_ref()?;
        if super::super::super::catalog::is_shell(&program.name) {
            return None;
        }
        Some(self.catalog.find(program).map_or_else(|| program.name.clone(), |e| e.name.clone()))
    }
}
