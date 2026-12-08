//! A role in words, wherever the Share dialog and the app's state say
//! one: "They can"'s choices, short on their segments, and the
//! words a person's row, the state and a question use.

use yori_client::Role;

/// "They can": a role's words in the dialog.
pub fn they_can(role: Role) -> &'static str {
    match role {
        Role::Editor => "Watch and drive when handed control",
        _ => "Watch only",
    }
}

/// "They can" said short, on its segment: the click still
/// goes by [`they_can`]'s words.
pub fn they_can_short(role: Role) -> &'static str {
    match role {
        Role::Editor => "Watch and drive",
        _ => "Watch only",
    }
}

/// A role as a person's row says it (`viewer`, `editor`, `owner`).
pub fn role_word(role: Role) -> &'static str {
    match role {
        Role::Viewer => "viewer",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}

/// "a viewer", "an editor".
pub fn a_role(role: Role) -> &'static str {
    match role {
        Role::Viewer => "a viewer",
        Role::Editor => "an editor",
        Role::Owner => "an owner",
    }
}
