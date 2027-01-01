//! What a person changed in a layout, as `window-state.json` keeps it with
//! their window.

use crate::model::layouts::{Changed, Kept, Says};
use serde::{Deserialize, Serialize};

/// One change to one node: `{ "layout": "work", "node": "lists",
/// "size": 350.0, "was": "320" }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedLayoutChange {
    /// The layout's name.
    pub layout: String,
    /// The node's.
    pub node: String,
    /// The windows it was made in, by the node's own word on narrow ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<f32>,
    /// What it is now.
    #[serde(flatten)]
    pub says: SavedSays,
    /// What the layout's file said then: empty where it said nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub was: String,
}

/// [`Says`], as it is saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedSays {
    /// See [`Says::Size`].
    Size(f32),
    /// See [`Says::Folded`].
    Folded(bool),
    /// See [`Says::Hidden`].
    Hidden(bool),
    /// See [`Says::First`].
    First(String),
}

impl SavedLayoutChange {
    /// `kept`, a change to the layout `layout`.
    pub fn of((layout, kept): (String, Kept)) -> SavedLayoutChange {
        let Kept { changed: Changed { node, below, says }, was } = kept;
        let says = match says {
            Says::Size(px) => SavedSays::Size(px),
            Says::Folded(is) => SavedSays::Folded(is),
            Says::Hidden(is) => SavedSays::Hidden(is),
            Says::First(node) => SavedSays::First(node),
        };
        SavedLayoutChange { layout, node: node.as_str().into(), below, says, was }
    }

    /// The change, and the layout it is to.
    pub fn kept(&self) -> (String, Kept) {
        let says = match &self.says {
            SavedSays::Size(px) => Says::Size(*px),
            SavedSays::Folded(is) => Says::Folded(*is),
            SavedSays::Hidden(is) => Says::Hidden(*is),
            SavedSays::First(node) => Says::First(node.clone()),
        };
        let changed = Changed { node: self.node.as_str().into(), below: self.below, says };
        (self.layout.clone(), Kept { changed, was: self.was.clone() })
    }
}
