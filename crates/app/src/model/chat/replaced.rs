//! What a chat says when this app's own writes replaced items a later
//! release kept in the home's chat folder (`ChatEvent::Replaced`): one line
//! for each write the client crate tells, and one for each fold of writes
//! it counted rather than told.

use crate::language::Message;
use crate::language::messages::chat as says;
use yori_client::session_chat::Replaced;

/// The line for `replaced`.
pub fn line(replaced: &Replaced) -> Message {
    says::replaced(match replaced {
        Replaced::Items { items, .. } => items.len() as u64,
        Replaced::More { items, .. } => *items,
    })
}
