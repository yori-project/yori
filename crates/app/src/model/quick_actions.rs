//! Quick actions: what the person has the app do with one press, defined
//! once in the config folder's `actions.toml` and placed on the sidebar's
//! rows, the pane bars and the new-tab menu. What one is, where it may go,
//! and a change to them, asked of the file's own text. Reading the text is
//! [`parse`]'s, changing it [`edit`]'s; neither touches the disk, and
//! nothing here runs anything.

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

pub use draft::{QuickActionDraft, QuickStart};
pub use draft_kind::{ActionKind, GroupAddTab, InPane};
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
    /// An action says `to` from now on, and is in these lists or not.
    Save {
        /// The action as the person saw it; `None` for a new one.
        from: Option<Action>,
        /// What it says from now on.
        to: Definition,
        /// The lists it joins or leaves.
        lists: Vec<Membership>,
    },
    /// The action goes, from every list too.
    Delete(Action),
    /// A surface's list says `after`.
    Arrange {
        /// Which.
        surface: Surface,
        /// The list as the person saw it.
        before: Vec<Placed>,
        /// What it says from now on.
        after: Vec<Placed>,
    },
    /// A surface's list goes back to its default.
    Reset {
        /// Which.
        surface: Surface,
        /// The list as the person saw it.
        before: Vec<Placed>,
    },
    /// Drag `dragged` onto `target` on `surface`: appends `dragged` to `target`
    /// if `target` is already a group, otherwise creates a new group holding
    /// `[target, dragged]` in `target`'s slot.
    GroupOnSurface {
        /// Surface where the drop happened.
        surface: Surface,
        /// The surface's list as the person saw it.
        before: Vec<Placed>,
        /// The row dropped onto.
        target: Placed,
        /// The row dragged.
        dragged: Placed,
        /// Default label for a newly created group.
        new_label: String,
    },
    /// Unpack `group`'s items onto `surface` in place of `group`, deleting
    /// `group` if no other surface uses it.
    Ungroup {
        /// Surface where the group is unpacked.
        surface: Surface,
        /// The surface's list as the person saw it.
        before: Vec<Placed>,
        /// The group action as the person saw it.
        group: Action,
    },
}

/// Whether a saved action is in a surface's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Membership {
    /// Which surface.
    pub surface: Surface,
    /// The list as the person saw it.
    pub before: Vec<Placed>,
    /// It is in it from now on: last, if it wasn't.
    pub member: bool,
}

/// `label` as it is kept and shown.
fn kept_label(label: &str) -> Result<String, String> {
    super::shown_name::kept_name(label, "a quick action needs a label")
}

#[cfg(test)]
mod tests;
