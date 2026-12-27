//! Quick actions: what the person has the app do with one press, defined
//! once in the config folder's `actions.toml` and placed on the sidebar's
//! rows, the pane bars and the new-tab menu. What one is, where it may go,
//! and a change to them, asked of the file's own text. Reading the text is
//! [`parse`]'s, changing it [`edit`]'s; neither touches the disk, and
//! nothing here runs anything.

mod arranging;
mod draft;
mod draft_kind;
mod edit;
mod edit_entry;
mod edit_list;
mod glyph_shape;
pub mod icon_file;
mod parse;
mod read_lists;
mod surface;
mod tint_colour;
mod words;

pub use arranging::{History, Landing, Lifted, NEW_GROUP, Refusal, RowAt, Slot, Step, Way};
pub use draft::{QuickActionDraft, Subject};
pub use draft_kind::{ActionKind, InPane};
pub use edit::apply;
pub use glyph_shape::Shape;
pub(crate) use parse::REPOSITORIES;
pub use parse::parse;
pub use surface::{Placed, Surface, Surfaces};
pub use words::{Builtin, Glyph, Opens, Panel, Tint};

/// The file's name in the config folder.
pub const FILE: &str = "actions.toml";
/// The most actions kept.
pub const MAX_ACTIONS: usize = 64;
/// The most a surface shows.
pub const MAX_PLACED: usize = 12;

/// The quick actions and where they are placed, as read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickActions {
    /// The person's own, in their file's order.
    pub actions: Vec<Action>,
    /// What each surface shows.
    pub surfaces: Surfaces,
}

impl QuickActions {
    /// The action known by `handle`.
    pub fn find(&self, handle: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.handle == handle)
    }
}

/// A quick action, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// What it is known by: its id in the file, or, where the file gives it
    /// none that can be used, a hash of what it says
    /// ([`super::entry_id`]). A surface's list can name only the first kind.
    pub handle: String,
    /// What it is.
    pub definition: Definition,
}

/// What a quick action says of itself.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Definition {
    /// Its name, as shown.
    pub label: String,
    /// What pressing it does.
    pub does: Does,
    /// Where it shows.
    pub machines: Machines,
}

/// What pressing a quick action does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Does {
    /// Run a snippet: its id, never its command, so it runs what the
    /// snippet says when it is pressed.
    Snippet {
        /// The snippet's id.
        id: String,
        /// Where it runs.
        runs: Runs,
        /// The icon chosen for it.
        icon: ChosenIcon,
        /// The glyph's colour.
        tint: Tint,
    },
    /// Start an agent.
    Agent {
        /// Which.
        agent: Agent,
        /// Where.
        opens: Opens,
    },
    /// Open one of the app's own views.
    Panel(Panel),
    /// Open an extension, by its repository (`owner/name`).
    Extension(String),
    /// Do what one of the app's own buttons does.
    Builtin(Builtin),
    /// Open a vertical dropdown containing these sub-actions (flat: no nested
    /// groups).
    Group {
        /// Sub-actions in display order.
        items: Vec<Placed>,
        /// The icon chosen for the group button.
        icon: ChosenIcon,
        /// The glyph's colour.
        tint: Tint,
    },
}

impl Does {
    /// Its kind's word in the file.
    pub fn kind(&self) -> &'static str {
        match self {
            Does::Snippet { .. } => "snippet",
            Does::Agent { .. } => "agent",
            Does::Panel(_) => "panel",
            Does::Extension(_) => "extension",
            Does::Builtin(_) => "builtin",
            Does::Group { .. } => "group",
        }
    }

    /// What a group holds; nothing for any other.
    pub fn items(&self) -> &[Placed] {
        match self {
            Does::Group { items, .. } => items,
            _ => &[],
        }
    }

    /// Whether this action is a group of sub-actions.
    pub fn is_group(&self) -> bool {
        matches!(self, Does::Group { .. })
    }

    /// Whether it acts on a pane, so it does nothing on a sidebar row.
    pub fn needs_pane(&self) -> bool {
        matches!(
            self,
            Does::Panel(Panel::History | Panel::Chat)
                | Does::Builtin(Builtin::SplitDown | Builtin::KeepTerminal | Builtin::Find)
        )
    }
}

/// Where a snippet runs when its action is pressed on a pane's bar. Anywhere
/// else it opens a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Runs {
    /// In the pane's program, as typed.
    Sent,
    /// In a terminal of its own.
    In(Opens),
}

/// Which agent an action starts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Agent {
    /// The favourite agent, as the glossary has it.
    Favourite,
    /// The catalog's, by its id.
    Entry(String),
}

/// The icon of a snippet's action.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ChosenIcon {
    /// One of the app's.
    Glyph(Glyph),
    /// The person's own file, by its name in [`icon_file::FOLDER`].
    File(String),
}

/// The machines an action shows on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Machines {
    /// Every one.
    Every,
    /// Those with these names: at least one.
    Only(Vec<String>),
}

impl Machines {
    /// Whether the machine called `name` is one: by its whole name, letter
    /// case aside.
    pub fn include(&self, name: &str) -> bool {
        match self {
            Machines::Every => true,
            Machines::Only(names) => names.iter().any(|n| n.to_lowercase() == name.to_lowercase()),
        }
    }
}

/// A change to `actions.toml`, asked by the person. It carries what they last
/// saw, so it never lands over a change they haven't seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// What differs between two states of the quick actions, all of it or
    /// none; what doesn't differ is left as the file has it.
    Edit(Box<Edited>),
    /// A surface's list goes back to its default.
    Reset {
        /// Which.
        surface: Surface,
        /// The list as the person saw it.
        before: Vec<Placed>,
    },
}

/// The quick actions before and after an edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    /// As the person saw them.
    pub from: QuickActions,
    /// As they are from now on.
    pub to: QuickActions,
    /// Each action of `from` that had no id the file could use, and the id
    /// `to` knows it by.
    pub named: Vec<(String, String)>,
}

/// `label` as it is kept and shown.
fn kept_label(label: &str) -> Result<String, String> {
    super::shown_name::kept_name(label, "a quick action needs a label")
}

/// A group's `label` as it is kept and shown: empty is allowed for icon-only
/// group buttons.
fn kept_group_label(label: &str) -> Result<String, String> {
    match kept_label(label) {
        Ok(kept) => Ok(kept),
        Err(_) if label.chars().all(|c| c.is_whitespace() || c.is_control()) => Ok(String::new()),
        Err(why) => Err(why),
    }
}

#[cfg(test)]
mod group_label_tests;
#[cfg(test)]
mod tests;
