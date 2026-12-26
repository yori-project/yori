//! Starting an agent on a **prompt** in the catalog: the argv pieces an entry
//! adds after its `start` and its `conversation` to hand the agent its first
//! prompt (`prompt`), with `{prompt}` for the text, as an argument of its own,
//! so no shell reads it. They never go after `resume`: each resume would send
//! the prompt again.

use super::conversation::check_form;
use super::{Entry, Kind};
use crate::model::run::Run;

/// What stands for the prompt in the form.
const PLACEHOLDER: &str = "{prompt}";

/// How an entry takes its first prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    /// Its argv pieces.
    pieces: Vec<String>,
    /// Whether a prompt of one word gets a space after it: the program would
    /// take the word alone for one of its subcommands.
    pads_single_word: bool,
}

/// An entry's form as its file gives it, checked: an agent's only, with
/// [`PLACEHOLDER`] once, as an argument of its own.
pub(super) fn checked(
    id: &str,
    kind: Kind,
    pieces: Option<Vec<String>>,
    pads_single_word: bool,
) -> Result<Option<Form>, String> {
    let Some(pieces) = pieces else {
        return if pads_single_word { Err(format!("{id}: prompt_pad_single_word needs a prompt")) } else { Ok(None) };
    };
    if kind != Kind::Agent {
        return Err(format!("{id}: only an agent takes a prompt"));
    }
    check_form(id, "prompt", &pieces, PLACEHOLDER)?;
    Ok(Some(Form { pieces, pads_single_word }))
}

/// `run`, which starts `entry` anew, started on `prompt`: `None` for an entry
/// that can't be.
pub fn started_on(entry: &Entry, run: Run, prompt: &str) -> Option<Run> {
    let form = entry.prompt.as_ref()?;
    let one_word = !prompt.contains(|c: char| c.is_ascii_whitespace());
    let prompt = if form.pads_single_word && one_word { format!("{prompt} ") } else { prompt.to_string() };
    let pieces = form.pieces.iter().map(|piece| if piece == PLACEHOLDER { prompt.clone() } else { piece.clone() });
    run.with_arguments(pieces)
}

#[cfg(test)]
mod tests;
