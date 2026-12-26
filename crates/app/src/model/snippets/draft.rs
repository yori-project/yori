//! A snippet being written in Settings: what is typed and chosen so far,
//! which control has the keys and what it started from. Nothing of it is
//! kept until it is saved.

use super::input::Input;
use super::{MAX_NAME, Snippet, SnippetTarget, Targeting, Text};
use crate::language::Said;
use crate::model::layout::PaneId;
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

/// The form's fields that text is typed in.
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

/// What of the form can have the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// A field.
    Field(Field),
    /// The machine it runs on.
    Machine,
    /// What it runs in.
    Target,
    /// Whether it always opens a new tab.
    NewTab,
}

impl Control {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Control::Field(field) => field.as_str(),
            Control::Machine => "machine",
            Control::Target => "target",
            Control::NewTab => "new_tab",
        }
    }
}

/// The snippet being written.
#[derive(Debug, Clone)]
pub struct Draft {
    /// Which draft it is, of those opened since the app started: a paste
    /// asked in one never lands in the next.
    pub number: u64,
    /// Why it couldn't be saved, until it is changed or saved again.
    pub error: Option<Said>,
    /// Whether the page scrolls to the control that has the keys as it is
    /// next drawn.
    pub reveal: bool,
    start: Start,
    name: Input,
    command: Input,
    targeting: Targeting,
    control: Control,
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
        let targeting = kept_targeting(&start);
        let control = Control::Field(Field::Name);
        Draft { number, error: None, reveal: true, start, name, command, targeting, control }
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

    /// What has the keys.
    pub fn control(&self) -> Control {
        self.control
    }

    /// The field that has the keys, if one does.
    pub fn field(&self) -> Option<Field> {
        match self.control {
            Control::Field(field) => Some(field),
            _ => None,
        }
    }

    /// The text of the field that has the keys, to change: `None` while
    /// another control has them.
    pub fn focused(&mut self) -> Option<&mut Editor> {
        let field = self.field()?;
        Some(&mut self.input_mut(field).editor)
    }

    /// Give `control` the keys. What an input method was composing in another
    /// goes: whether it was.
    pub fn focus(&mut self, control: Control) -> bool {
        let left = self.control != control && self.stop_composing();
        self.control = control;
        left
    }

    /// The control after the one that has the keys, or before it if `back`,
    /// of those the form shows: `None` at the end.
    pub fn beside(&self, back: bool) -> Option<Control> {
        let mut order = vec![Control::Field(Field::Name), Control::Machine, Control::Target];
        if self.offers_new_tab() {
            order.push(Control::NewTab);
        }
        order.push(Control::Field(Field::Command));
        let at = order.iter().position(|control| *control == self.control)?;
        let to = if back { at.checked_sub(1)? } else { at + 1 };
        order.get(to).copied()
    }

    /// Where it will run.
    pub fn targeting(&self) -> &Targeting {
        &self.targeting
    }

    /// Run it where `targeting` says.
    pub fn run_where(&mut self, targeting: Targeting) {
        self.targeting = targeting;
        if self.control == Control::NewTab && !self.offers_new_tab() {
            self.control = Control::Target;
        }
    }

    /// Whether the form asks if it always opens a new tab: the focused pane
    /// never is one.
    pub fn offers_new_tab(&self) -> bool {
        *self.targeting.target() != SnippetTarget::Focused
    }

    /// Whether leaving would lose something: what was typed or chosen, or a
    /// selection it started from.
    pub fn is_changed(&self) -> bool {
        let kept = match &self.start {
            Start::Snippet(snippet) => (snippet.name.as_str(), snippet.command.as_str()),
            Start::Empty | Start::Selection { .. } => ("", ""),
        };
        (self.name.editor.text().as_str(), self.command.editor.text().as_str()) != kept
            || self.targeting != kept_targeting(&self.start)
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
    pub fn text(&self) -> Result<Text, Said> {
        let text = Text::new(&self.name.editor.text(), &self.command.editor.text())?;
        Ok(text.running(self.targeting.clone()))
    }

    /// `text` typed, or put in by an input method, in the field that has the
    /// keys: a name takes it as one line.
    pub fn type_text(&mut self, text: &str) {
        let typed = match self.field() {
            Some(Field::Name) => one_line(text),
            Some(Field::Command) => text.to_string(),
            None => return,
        };
        if let Some(editor) = self.focused().filter(|_| !typed.is_empty()) {
            editor.insert_text(&typed);
        }
    }

    /// `text` pasted into `field`: its first line into Name, all of it into
    /// Command. One that could never be kept isn't put in.
    pub fn paste(&mut self, field: Field, text: &str) -> Result<(), Said> {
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

/// Where what a draft starts from runs.
fn kept_targeting(start: &Start) -> Targeting {
    match start {
        Start::Snippet(snippet) => snippet.targeting.clone(),
        Start::Empty | Start::Selection { .. } => Targeting::default(),
    }
}

fn one_line(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}
