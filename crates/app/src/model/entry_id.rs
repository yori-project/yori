//! What an entry of a file the person may write by hand (a snippet, a quick
//! action) is known by: its `id` there, or a hash of what it says where it
//! has none that can be used.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher as _};
use toml_edit::Table;

/// The longest id taken from a file, in characters.
const MAX_ID: usize = 64;

/// A new entry's id: 16 hex digits of the system's random numbers, never
/// anything from what it says.
pub fn new_id() -> Result<String, String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| format!("no random numbers for an id: {e}"))?;
    Ok(format!("{:016x}", u64::from_be_bytes(bytes)))
}

/// Whether `id` can be an entry's.
pub(super) fn is_well_made(id: &str) -> bool {
    (1..=MAX_ID).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// The id of `table`, a `what` ("snippet"), if it has one: an error for one
/// that can't be used, or that is in `ids`, those before it.
pub(super) fn usable_id(table: &Table, what: &str, ids: &mut HashSet<String>) -> Result<Option<String>, String> {
    let Some(item) = table.get("id") else { return Ok(None) };
    let Some(id) = item.as_str().filter(|id| is_well_made(id)) else {
        return Err(format!("a {what}'s `id` is 1 to {MAX_ID} letters, digits, `-` and `_`"));
    };
    if !ids.insert(id.to_string()) {
        return Err(format!("another {what} has the id `{id}` too"));
    }
    Ok(Some(id.to_string()))
}

/// What an entry that says `said` is known by without an id: never an id
/// another could have.
pub(super) fn handle_of(said: impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    said.hash(&mut hasher);
    format!("~{:016x}", hasher.finish())
}
