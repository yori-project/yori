//! A person's changes to a layout, kept apart from its file for as long as
//! the file says what it did when they were made.

use super::write::{Changed, Says};
use super::{Layout, Written};
use crate::model::blocks::{Length, Narrow, NodeId};

/// A change a person made, and what the layout's file said in its place.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    /// The change.
    pub changed: Changed,
    /// The file's word then, as a file has it: empty where it had none.
    pub was: String,
}

impl Layout {
    /// `changes`, made to this layout, to be kept apart from it.
    pub fn kept(&self, changes: Vec<Changed>) -> Vec<Kept> {
        let kept = |changed: Changed| Some(Kept { was: self.word(&changed)?, changed });
        changes.into_iter().filter_map(kept).collect()
    }

    /// Those of `kept` that hold in this layout: where its file says anything
    /// else than it did, or the node has gone, the file has the say.
    pub fn still<'k>(&self, kept: &'k [Kept]) -> impl Iterator<Item = &'k Changed> {
        kept.iter().filter(|kept| self.word(&kept.changed).as_ref() == Some(&kept.was)).map(|kept| &kept.changed)
    }

    /// What the file says where `changed` says something else: none where it
    /// has nothing there to say it of.
    fn word(&self, changed: &Changed) -> Option<String> {
        let node = self.root.find(&changed.node)?;
        let own = Narrow { size: node.along.size, folded: node.along.folded, hidden: node.hidden, ..Narrow::default() };
        let says = match changed.below {
            None => &own,
            Some(below) => node.narrow.iter().find(|narrow| narrow.below == below)?,
        };
        let word = match &changed.says {
            Says::Size(_) => says.size.map(length),
            Says::Folded(_) => says.folded.map(|is| is.to_string()),
            Says::Hidden(_) => says.hidden.map(|is| is.to_string()),
            Says::First(child) => Some(node.first_for(child)?.as_str().to_string()),
        };
        Some(word.unwrap_or_default())
    }
}

impl Written {
    pub(super) fn find(&self, id: &NodeId) -> Option<&Written> {
        if self.id == *id {
            return Some(self);
        }
        self.nodes().iter().chain(self.floats.iter().map(|float| &float.node)).find_map(|inner| inner.find(id))
    }

    /// The node a stack names as its first.
    fn first_for(&self, child: &str) -> Option<&NodeId> {
        match &self.holds {
            super::WrittenHolds::Stack { first, nodes, .. } if nodes.iter().any(|n| n.id.as_str() == child) => {
                first.as_ref().or_else(|| nodes.first().map(|n| &n.id))
            }
            _ => None,
        }
    }
}

pub(super) fn length(length: Length) -> String {
    match length {
        Length::Fixed(px) => px.to_string(),
        Length::Rest(weight) => format!("{{\"rest\": {weight}}}"),
        Length::Content { share } => format!("{{\"content\": {share}}}"),
    }
}
