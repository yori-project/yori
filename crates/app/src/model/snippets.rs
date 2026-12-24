//! Snippets: commands kept under a name on this device, in the config
//! folder's `snippets.toml`. What one is, the rules its name and command
//! follow, and a change to the list, asked of the file's own text. Reading
//! the file's text is [`parse`]'s, changing it [`edit`]'s; neither touches
//! the disk, and nothing here runs anything.

mod draft;
mod edit;
mod input;
mod parse;

pub use draft::{Draft, Field, Start};
pub use edit::apply;
pub use input::{Extent, Input};
pub use parse::parse;

use super::shown_name;

/// The file's name in the config folder.
pub const FILE: &str = "snippets.toml";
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

/// A name and a command that follow the rules: made by [`Text::new`] only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    name: String,
    command: String,
}

impl Text {
    /// `name` and `command` as typed, or why they can't be kept.
    pub fn new(name: &str, command: &str) -> Result<Text, String> {
        Ok(Text { name: kept_name(name)?, command: kept_command(command)? })
    }

    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The command.
    pub fn command(&self) -> &str {
        &self.command
    }
}

fn kept_name(name: &str) -> Result<String, String> {
    shown_name::kept_name(name, "a snippet needs a name")
}

/// `command` as it is kept and run: each line break one LF, none at the end
/// (running it adds Enter), spaces at the end left as they are.
pub fn kept_command(command: &str) -> Result<String, String> {
    let kept = command.replace("\r\n", "\n").replace('\r', "\n");
    let kept = kept.trim_end_matches('\n');
    if kept.trim().is_empty() {
        return Err("a snippet needs a command".into());
    }
    fits(kept)?;
    match kept.chars().find(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        Some(c) => Err(format!("a snippet's command can't hold the control character U+{:04X}", c as u32)),
        None => Ok(kept.to_string()),
    }
}

/// Refuse a `command` longer than one may be.
fn fits(command: &str) -> Result<(), String> {
    fits_bytes(command.len())
}

/// Refuse `len` bytes if longer than a command may be.
fn fits_bytes(len: usize) -> Result<(), String> {
    match len {
        n if n > MAX_COMMAND => Err(format!("that's too long for a snippet: {n} bytes, and {MAX_COMMAND} is the most")),
        _ => Ok(()),
    }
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

#[cfg(test)]
mod tests;
