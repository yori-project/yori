//! The commands that snippets give a window's side to: one run waits for no
//! paste, and what edits the form edits it wherever it was asked from.

use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::commands::Command;
use crate::model::viewer::Editor;
use crate::ui::App;

impl App {
    /// `command`, which the window has nothing of its own to do for but
    /// where snippets need it, run by the model.
    pub(in crate::ui) fn run_in_model(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::MicToggle => self.run_mic_toggle(),
            // A paste asked before it goes before it.
            Command::RunSnippet if self.paste_reading => Err(refusals::still_pasting().into()),
            Command::SelectAll if self.workspace.snippet_form_shown() => {
                self.edit_field(Editor::select_all);
                Ok(())
            }
            Command::CreateSnippet => {
                // The form has the keys once Settings shows it.
                self.font_field = None;
                self.workspace.run(command, args)
            }
            _ => self.workspace.run(command, args),
        }
    }
}
