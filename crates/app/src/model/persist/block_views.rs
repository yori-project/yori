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
    /// Fields from a later release.
    #[serde(flatten)]
    pub other: yori_proto::keeping::OtherKeys,
}

/// The last group of panes used in a layout and each group's tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPanes {
    /// Layout name on this device.
    pub layout: String,
    /// Node last used by the person.
    pub active: String,
    /// Tab shown by each node.
    pub shown: std::collections::BTreeMap<String, super::SavedTabRef>,
    /// Fields from a later release.
    #[serde(flatten)]
    pub other: yori_proto::keeping::OtherKeys,
}

/// A stack choice is valid only against the default that it replaced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTurn {
    /// Layout name on this device.
    pub layout: String,
    /// The stack's node id.
    pub stack: String,
    /// The first child according to the file.
    pub first: String,
    /// The child the person selected.
    pub child: String,
    /// Fields from a later release.
    #[serde(flatten)]
    pub other: yori_proto::keeping::OtherKeys,
}
