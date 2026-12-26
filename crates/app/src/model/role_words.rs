//! A role in words, wherever the app says one: "They can"'s choices, short
//! on their segments, and the words a person's row, the state and a
//! question use.

use crate::language::Message;
use crate::language::messages::{panes, sharing};
use yori_client::Role;

/// "They can": a role's words in the dialog.
pub fn they_can(role: Role) -> Message {
    match role {
        Role::Editor => sharing::watch_and_drive_when(),
        _ => sharing::watch_only(),
    }
}

/// "They can" said short, on its segment: the click still
/// goes by [`they_can`]'s words.
pub fn they_can_short(role: Role) -> Message {
    match role {
        Role::Editor => sharing::watch_and_drive(),
        _ => sharing::watch_only(),
    }
}

/// A role as `state` names it, whatever the language.
pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::Viewer => "viewer",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}

/// A role as a person's row says it: "viewer", "editor", "owner".
pub fn role_word(role: Role) -> Message {
    match role {
        Role::Viewer => panes::viewer(),
        Role::Editor => panes::editor(),
        Role::Owner => panes::owner(),
    }
}

/// "a viewer", "an editor".
pub fn a_role(role: Role) -> Message {
    match role {
        Role::Viewer => sharing::a_viewer(),
        Role::Editor => sharing::an_editor(),
        Role::Owner => panes::an_owner(),
    }
}
