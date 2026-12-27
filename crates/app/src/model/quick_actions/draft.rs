//! A quick action being made or edited in Settings → Quick actions: its name,
//! what it does, how it looks and the machines it shows on. A new one is
//! written once the person creates it; any other as it changes.

use super::draft_kind::InPane;
use super::{
    Action, ChosenIcon, Definition, Does, Machines, Placed, RowAt, Runs, Surface, Tint, kept_group_label, kept_label,
};
use crate::model::snippets::Input;

/// What a draft is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// A new action, to go last on `surface`, or in its group `parent`.
    New {
        /// Where it goes.
        surface: Surface,
        /// The group it goes in, if one.
        parent: Option<String>,
    },
    /// One of the person's own, as they last saw it.
    Own(Action),
    /// Something of the app's own, placed at `row`: the first edit makes it
    /// the person's, there.
    Direct {
        /// Where it is.
        row: RowAt,
        /// What it says there.
        definition: Definition,
    },
}

/// The form's state in Settings → Quick actions.
#[derive(Debug, Clone)]
pub struct QuickActionDraft {
    /// Which draft it is: what comes back later (a paste, an icon) is only
    /// for the one it was asked for.
    pub number: u64,
    /// What it is of.
    pub subject: Subject,
    /// Its name, as typed.
    pub label: Input,
    /// Its name while none is typed: that of what it does.
    pub own_name: String,
    /// What it does.
    pub does: Does,
    /// That, as the list of choices calls it.
    target: String,
    /// The machines it shows on.
    pub machines: Machines,
    /// Why it couldn't be written.
    pub error: Option<String>,
    /// What a new one said when it was opened.
    initial: Option<Definition>,
}

impl QuickActionDraft {
    /// A draft of a new action that does `does`, called `own_name` until it
    /// is named.
    pub fn new(number: u64, surface: Surface, parent: Option<String>, does: Does, own_name: String) -> Self {
        let mut draft = QuickActionDraft {
            number,
            subject: Subject::New { surface, parent },
            label: Input::new(""),
            own_name,
            target: target_word(&does),
            does,
            machines: Machines::Every,
            error: None,
            initial: None,
        };
        draft.initial = Some(draft.definition());
        draft
    }

    /// A draft of `subject`, which says `definition` and is called `own_name`
    /// where it has no name of its own.
    pub fn of(number: u64, subject: Subject, definition: &Definition, own_name: String) -> Self {
        let mut label = Input::new(&definition.label);
        label.editor.move_doc_end(false);
        QuickActionDraft {
            number,
            subject,
            label,
            own_name,
            target: target_word(&definition.does),
            does: definition.does.clone(),
            machines: definition.machines.clone(),
            error: None,
            initial: None,
        }
    }

    /// The action being edited, if it is one of the person's own.
    pub fn editing(&self) -> Option<&Action> {
        match &self.subject {
            Subject::Own(action) => Some(action),
            Subject::New { .. } | Subject::Direct { .. } => None,
        }
    }

    /// Whether it is of a new action.
    pub fn is_new(&self) -> bool {
        matches!(self.subject, Subject::New { .. })
    }

    /// Whether leaving it would lose something: only a new one isn't written
    /// as it changes.
    pub fn is_unsaved(&self) -> bool {
        self.is_new() && self.initial.as_ref() != Some(&self.definition())
    }

    /// Whether an input method is composing in its name.
    pub fn is_composing(&self) -> bool {
        self.label.editor.marked.is_some()
    }

    /// Its name as it would be kept: empty is kept for icon-only groups, while
    /// other actions fall back to what they do when none is typed.
    pub fn name(&self) -> Result<String, String> {
        let typed = self.label.editor.text();
        if self.does.is_group() {
            kept_group_label(&typed)
        } else if typed.trim().is_empty() {
            Ok(self.own_name.clone())
        } else {
            kept_label(&typed)
        }
    }

    /// What it says now; under a name that can't be kept, the last that was.
    pub fn definition(&self) -> Definition {
        let last = || self.editing().map_or_else(|| self.own_name.clone(), |a| a.definition.label.clone());
        let label = self.name().unwrap_or_else(|_| last());
        Definition { label, does: self.does.clone(), machines: self.machines.clone() }
    }

    /// It does `does` from now on, which is called `own_name`: the look a
    /// snippet has stays, and a name that only repeated what it did goes.
    pub fn set_does(&mut self, mut does: Does, own_name: String) {
        if let (Some((icon, tint)), Does::Snippet { .. }) = (self.look(), &does) {
            does.set_icon(icon.clone());
            does.set_tint(tint);
        }
        if self.label.editor.text() == self.own_name {
            self.label = Input::new("");
        }
        self.target = target_word(&does);
        self.does = does;
        self.own_name = own_name;
    }

    /// What it does, as the list of choices calls it.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The icon and tint chosen for it, where it has them.
    pub fn look(&self) -> Option<(&ChosenIcon, Tint)> {
        match &self.does {
            Does::Snippet { icon, tint, .. } | Does::Group { icon, tint, .. } => Some((icon, *tint)),
            _ => None,
        }
    }

    /// Where it opens when pressed on a pane's bar, where that is a choice.
    pub fn in_pane(&self) -> Option<InPane> {
        match &self.does {
            Does::Snippet { runs: Runs::Sent, .. } => Some(InPane::Send),
            Does::Snippet { runs: Runs::In(opens), .. } | Does::Agent { opens, .. } => Some(InPane::from_opens(*opens)),
            _ => None,
        }
    }

    /// It opens there from now on.
    pub fn set_in_pane(&mut self, mode: InPane) {
        match &mut self.does {
            Does::Snippet { runs, .. } => {
                *runs = if mode == InPane::Send { Runs::Sent } else { Runs::In(mode.as_opens()) };
            }
            Does::Agent { opens, .. } => *opens = mode.as_opens(),
            _ => {}
        }
    }

    /// Show it on the machine called `name` too, or no more. With none left
    /// it shows on every one.
    pub fn toggle_machine(&mut self, name: &str) {
        let mut names = match std::mem::replace(&mut self.machines, Machines::Every) {
            Machines::Every => Vec::new(),
            Machines::Only(names) => names,
        };
        let before = names.len();
        names.retain(|n| n.to_lowercase() != name.to_lowercase());
        if names.len() == before {
            names.push(name.to_string());
        }
        if !names.is_empty() {
            self.machines = Machines::Only(names);
        }
    }
}

fn target_word(does: &Does) -> String {
    Placed::target_of(does).map(|t| t.word()).unwrap_or_default()
}

impl Does {
    /// The icon `icon` from now on, where it has one.
    pub fn set_icon(&mut self, to: ChosenIcon) {
        if let Does::Snippet { icon, .. } | Does::Group { icon, .. } = self {
            *icon = to;
        }
    }

    /// The tint `tint` from now on, where it has one.
    pub fn set_tint(&mut self, to: Tint) {
        if let Does::Snippet { tint, .. } | Does::Group { tint, .. } = self {
            *tint = to;
        }
    }
}
