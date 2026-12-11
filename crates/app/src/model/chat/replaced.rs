//! What a chat says when this app's own writes replaced items a later
//! release kept in the home's chat folder (`ChatEvent::Replaced`): one line
//! for each write the client crate tells, and one for each fold of writes
//! it counted rather than told.

use yori_client::session_chat::Replaced;

/// The line for `replaced`.
pub fn line(replaced: &Replaced) -> String {
    let items = match replaced {
        Replaced::Items { items, .. } => items.len() as u64,
        Replaced::More { items, .. } => *items,
    };
    match items {
        1 => "1 item from a newer Yori was replaced here".into(),
        n => format!("{n} items from a newer Yori were replaced here"),
    }
}
