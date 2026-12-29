//! What a window keeps of the terminals in its blocks, never in a layout file.

use serde::{Deserialize, Serialize};

/// A terminal given to a block on this device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTerminal {
    /// The machine's key.
    pub machine: String,
    /// Its session there.
    pub session: String,
    /// Its id there.
    pub terminal: String,
    /// Layout and node for a choice. The pick belongs to the window.
    pub chosen: Option<(String, String)>,
}
