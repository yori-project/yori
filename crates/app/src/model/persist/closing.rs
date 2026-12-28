//! A close as `window-state.json` keeps it until it is done.

use serde::{Deserialize, Serialize};
use yori_proto::keeping::OtherKeys;

/// A close that ends its terminal, asked for and not done yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedClose {
    /// The machine's key.
    pub machine: String,
    /// The session's id there.
    pub session: String,
    /// The terminal's id there.
    pub terminal: String,
    /// The panes it closes, by id.
    pub panes: Vec<String>,
    /// The window they were in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    /// Its panes close even if the terminal can't be ended, which is then
    /// left running: a window's close. Unsaid, they come back instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keeps_running: bool,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}
