//! Snippets: commands kept under a name on this device, in the config
//! folder's `snippets.toml`. What one is, the rules its name and command
//! follow, and a change to the list, asked of the file's own text. Reading
//! the file's text is [`parse`]'s, changing it [`edit`]'s; neither touches
//! the disk, and nothing here runs anything.

mod draft;
mod edit;
mod input;
mod parse;
mod targeting;

use crate::language::messages::snippets as says;
use crate::language::{Said, Theirs};
pub use draft::{Control, Draft, Field, Start};
pub use edit::apply;
pub use input::{Extent, Input};
pub use parse::parse;
pub use targeting::{SHELL, SnippetTarget, Targeting};

/// The file's name in the config folder.
pub const FILE: &str = "snippets.toml";
/// The longest name, in characters: all that Jump anywhere searches.
pub const MAX_NAME: usize = crate::model::jump::MAX_TITLE;
/// What bracketed paste puts around a command, and the Enter after it, in
/// bytes.
const AROUND: usize = 13;
/// The longest command, in bytes: with [`AROUND`] it goes to its terminal as
/// one input, never in pieces.
pub const MAX_COMMAND: usize = crate::model::workspace::PASTE_PIECE - AROUND;

/// A snippet, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    /// What it is known by: its id in the file, or, where the file gives it
    /// none that can be used, `~` and a hash of what it says. The second
    /// kind can't be mistaken for another entry once the file changes.
    pub handle: String,
    /// Its name, as shown.
    pub name: String,
    /// Its command, as run but for Enter.
    pub command: String,
    /// Where it runs.
    pub targeting: Targeting,
}

/// A change to the snippets, asked by the person. One that starts from an
/// entry carries it as they last saw it, so it never lands over a change to
/// it they haven't seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A new one, last.
    Add(Text),
    /// `from` says `to` from now on.
    Edit {
        /// The entry as the person saw it.
        from: Snippet,
        /// What it says from now on.
        to: Text,
    },
    /// The entry goes.
    Delete(Snippet),
}

/// A name and a command that follow the rules, and where the command runs:
/// made by [`Text::new`] only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    name: String,
    command: String,
    targeting: Targeting,
}

impl Text {
    /// `name` and `command` as typed, run in the focused pane, or why they
    /// can't be kept.
    pub fn new(name: &str, command: &str) -> Result<Text, Said> {
        Ok(Text { name: kept_name(name)?, command: kept_command(command)?, targeting: Targeting::default() })
    }

    /// The same, run where `targeting` says.
    pub fn running(self, targeting: Targeting) -> Text {
        Text { targeting, ..self }
    }

    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The command.
    pub fn command(&self) -> &str {
        &self.command
    }

    /// Where it runs.
    pub fn targeting(&self) -> &Targeting {
        &self.targeting
    }
}

/// `name` as it is kept and shown: no control characters, and none that
/// change the direction of the text around them, so a name can't pass for
/// another.
fn kept_name(name: &str) -> Result<String, Said> {
    let kept: String = name.chars().filter(|c| !c.is_control() && !changes_direction(*c)).collect();
    let kept = kept.trim();
    match kept.chars().count() {
        0 => Err(says::needs_name().into()),
        n if n > MAX_NAME => Err(says::name_too_long(Theirs::number(MAX_NAME), Theirs::number(n)).into()),
        _ => Ok(kept.to_string()),
    }
}

/// `command` as it is kept and run: each line break one LF, none at the end
/// (running it adds Enter), spaces at the end left as they are.
pub fn kept_command(command: &str) -> Result<String, Said> {
    let kept = command.replace("\r\n", "\n").replace('\r', "\n");
    let kept = kept.trim_end_matches('\n');
    if kept.trim().is_empty() {
        return Err(says::needs_command().into());
    }
    fits(kept)?;
    match kept.chars().find(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        Some(c) => Err(says::control_character(Theirs::code(format!("U+{:04X}", u32::from(c)))).into()),
        None => Ok(kept.to_string()),
    }
}

/// Refuse a `command` longer than one may be.
fn fits(command: &str) -> Result<(), Said> {
    fits_bytes(command.len())
}

/// Refuse `len` bytes if longer than a command may be.
fn fits_bytes(len: usize) -> Result<(), Said> {
    match len {
        n if n > MAX_COMMAND => Err(says::too_long(Theirs::number(n), Theirs::number(MAX_COMMAND)).into()),
        _ => Ok(()),
    }
}

/// Unicode's direction marks, embeddings, overrides and isolates, and its
/// line and paragraph separators.
fn changes_direction(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `command` as a list or a preview shows it: its first `most` lines, tabs as
/// spaces, characters that change direction or don't show written out, so
/// none can hide what would run; and how many lines are left out.
pub fn shown_command(command: &str, most: usize) -> (Vec<String>, usize) {
    let first: Vec<&str> = command.split('\n').take(most).collect();
    let (lines, _) = crate::model::viewer::shown_lines(&first.join("\n"));
    let lines = lines.iter().map(|line| line.chars().map(crate::model::changes::shown_char).collect()).collect();
    (lines, command.split('\n').count().saturating_sub(most))
}

/// Whether two names are one: letter case aside.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// A new snippet's id: 16 hex digits of the system's random numbers, never
/// anything from its name.
pub fn new_id() -> Result<String, Said> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| says::no_random(Theirs::error(e)))?;
    Ok(format!("{:016x}", u64::from_be_bytes(bytes)))
}

#[cfg(test)]
mod targeting_tests;
#[cfg(test)]
mod tests;
