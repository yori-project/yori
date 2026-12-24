//! A snippet being written in Settings: what is typed so far, which field
//! has the keys and what it started from. Nothing of it is kept until it is
//! saved.

use super::input::Input;
use super::{Snippet, Text};
use crate::model::layout::PaneId;
use crate::model::shown_name::MAX_NAME;
use crate::model::viewer::Editor;

/// What a draft starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// Nothing.
    Empty,
    /// The text selected in a pane, as its command.
    Selection {
        /// The command.
        command: String,
        /// The pane: the focus goes back to it once the snippet is saved.
        pane: PaneId,
    },
    /// The snippet it changes.
    Snippet(Snippet),
}

/// The form's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    /// One line.
    Name,
    /// As many lines as the command has.
    Command,
}

impl Field {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Field::Name => "name",
            Field::Command => "command",
        }
    }
}

/// The snippet being written.
#[derive(Debug, Clone)]
pub struct Draft {
    /// Which draft it is, of those opened since the app started: a paste
    /// asked in one never lands in the next.
    pub number: u64,
    /// The field that has the keys.
    pub field: Field,
    /// Why it couldn't be saved, until it is changed or saved again.
    pub error: Option<String>,
    /// Whether the page scrolls to the field that has the keys as it is next
    /// drawn.
    pub reveal: bool,
    start: Start,
    name: Input,
    command: Input,
}

impl Draft {
    /// A draft from `start`, Name having the keys.
    pub fn new(number: u64, start: Start) -> Draft {
        let (name, command) = match &start {
            Start::Empty => ("", ""),
            Start::Selection { command, .. } => ("", command.as_str()),
            Start::Snippet(snippet) => (snippet.name.as_str(), snippet.command.as_str()),
        };
        let (mut name, command) = (Input::new(name), Input::new(command));
        name.editor.move_doc_end(false);
        Draft { number, field: Field::Name, error: None, reveal: true, start, name, command }
    }

    /// The snippet it changes: `None` for a new one.
    pub fn editing(&self) -> Option<&Snippet> {
        match &self.start {
            Start::Snippet(snippet) => Some(snippet),
            _ => None,
        }
    }

    /// The pane it was started from.
    pub fn pane(&self) -> Option<PaneId> {
        match self.start {
            Start::Selection { pane, .. } => Some(pane),
            _ => None,
        }
    }

    /// `field`.
    pub fn input(&self, field: Field) -> &Input {
        match field {
            Field::Name => &self.name,
            Field::Command => &self.command,
        }
    }

    /// `field`, to change.
    pub fn input_mut(&mut self, field: Field) -> &mut Input {
        match field {
            Field::Name => &mut self.name,
            Field::Command => &mut self.command,
        }
    }

    /// The text of the field that has the keys, to change.
    pub fn focused(&mut self) -> &mut Editor {
        &mut self.input_mut(self.field).editor
    }

    /// Give `field` the keys. What an input method was composing in the
    /// other goes: whether it was.
    pub fn focus(&mut self, field: Field) -> bool {
        let left = self.field != field && self.stop_composing();
        self.field = field;
        left
    }

    /// Whether leaving would lose something: what was typed, or a selection
    /// it started from.
    pub fn is_changed(&self) -> bool {
        let kept = match &self.start {
            Start::Snippet(snippet) => (snippet.name.as_str(), snippet.command.as_str()),
            Start::Empty | Start::Selection { .. } => ("", ""),
        };
        (self.name.editor.text().as_str(), self.command.editor.text().as_str()) != kept
    }

    /// Whether an input method is composing in it.
    pub fn is_composing(&self) -> bool {
        self.name.editor.marked.is_some() || self.command.editor.marked.is_some()
    }

    /// Drop what an input method was composing: whether it was.
    pub fn stop_composing(&mut self) -> bool {
        let composing = self.is_composing();
        self.name.editor.marked = None;
        self.command.editor.marked = None;
        composing
    }

    /// What it says, or why that can't be kept.
    pub fn text(&self) -> Result<Text, String> {
        Text::new(&self.name.editor.text(), &self.command.editor.text())
    }

    /// `text` typed, or put in by an input method: a name takes it as one
    /// line.
    pub fn type_text(&mut self, text: &str) {
        let typed = match self.field {
            Field::Name => one_line(text),
            Field::Command => text.to_string(),
        };
        if !typed.is_empty() {
            self.focused().insert_text(&typed);
        }
    }

    /// `text` pasted into `field`: its first line into Name, all of it into
    /// Command. One that could never be kept isn't put in.
    pub fn paste(&mut self, field: Field, text: &str) -> Result<(), String> {
        match field {
            Field::Name => {
                let line: String = one_line(text.lines().next().unwrap_or_default()).chars().take(MAX_NAME).collect();
                self.name.editor.insert_text(&line);
            }
            Field::Command => {
                let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                let selected = self.command.editor.selection_text().map_or(0, |s| s.len());
                let total = self.command.editor.text().len().saturating_sub(selected).saturating_add(normalized.len());
                super::fits_bytes(total)?;
                self.command.editor.paste(&normalized);
            }
        }
        Ok(())
    }
}

fn one_line(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}
