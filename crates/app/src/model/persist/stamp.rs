//! What tells one save of the state from another: a random id, the same in
//! both files, and in `window-state.json` what is known of the copies in
//! `layout.json`.
//!
//! An older version writes back the keys it doesn't know, so a `layout.json`
//! it wrote keeps the id of the copy it started from, and only the hash
//! says that it was changed.

use super::Saved;
use crate::model::entry_id;
use serde::{Deserialize, Serialize};
use sha2::Digest as _;

/// One of the two files: the state, and which save it is.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(super) struct Stamped {
    /// The save's id; none in a file from before there were any.
    #[serde(default)]
    pub save: Option<String>,
    /// The copies it knows of, in `window-state.json` alone.
    #[serde(default)]
    pub copies: Vec<CopyMark>,
    /// The state.
    #[serde(flatten)]
    pub saved: Saved,
}

/// One `layout.json` as `window-state.json` knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct CopyMark {
    /// Its save's id, if it had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save: Option<String>,
    /// The hash of its bytes.
    pub sha256: String,
    /// When it was written, in milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

/// [`Stamped`], to be written.
#[derive(Serialize)]
struct Written<'a> {
    save: &'a str,
    #[serde(skip_serializing_if = "<[CopyMark]>::is_empty")]
    copies: &'a [CopyMark],
    #[serde(flatten)]
    saved: &'a Saved,
}

/// The text of a file that holds `saved` as save `save`, knowing `copies`.
pub(super) fn text_of(save: &str, copies: &[CopyMark], saved: &Saved) -> std::io::Result<String> {
    let mut text = serde_json::to_string_pretty(&Written { save, copies, saved }).map_err(std::io::Error::other)?;
    text.push('\n');
    Ok(text)
}

/// A new save's id: 16 hex digits.
pub(super) fn new_save() -> std::io::Result<String> {
    entry_id::new_id().map_err(std::io::Error::other)
}

/// Whether `id` is as [`new_save`] makes them.
pub(super) fn is_save(id: &str) -> bool {
    id.len() == SAVE_DIGITS && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// How long a save's id is.
pub(super) const SAVE_DIGITS: usize = 16;

/// The hash of `text`'s bytes, as [`CopyMark`] keeps it.
pub(super) fn sha256_of(text: &str) -> String {
    sha2::Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}
