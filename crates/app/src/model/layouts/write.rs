//! A layout's text with what a person changed in its window written in it:
//! the values that changed and nothing else, so that their order, spacing,
//! notes and unknown fields stay.

use super::json::Value;
use super::read::{read, read_placed};
use super::{Written, WrittenHolds};
use crate::model::blocks::{Length, Narrow, NodeId};
use std::ops::Range;

/// Something a person changed about a node.
#[derive(Debug, Clone, PartialEq)]
pub struct Changed {
    /// The node.
    pub node: NodeId,
    /// The windows it was changed in, by the node's own word on narrow ones:
    /// those narrower than this. None for any other.
    pub below: Option<f32>,
    /// What it is now.
    pub says: Says,
}

/// What a node a person changed is now.
#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    /// This many pixels long.
    Size(f32),
    /// Folded, or unfolded.
    Folded(bool),
    /// Hidden, or shown.
    Hidden(bool),
    /// A stack that shows this one of its nodes.
    First(String),
}

/// `text`, a layout's file, with `changes` written in it. One its layout has
/// no words for is left out: to a node that has gone, say.
pub fn with_changes(text: &str, changes: &[Changed]) -> String {
    changes.iter().fold(text.into(), |text, change| with_change(&text, change).unwrap_or(text))
}

/// `text` with `change` written in it: none where it says so already, or
/// can't.
fn with_change(text: &str, change: &Changed) -> Option<String> {
    let (layout, places) = read_placed(text).ok()?;
    let mut meant = layout.root;
    let mut ids = Vec::new();
    as_placed(&meant, &mut ids);
    let place = |id: &NodeId| ids.iter().position(|node| node == id).map(|at| places[at]);
    let (field, value) = named(&mut meant, &change.node)?.take(change)?;
    let node = place(&change.node)?;
    let mut edits = vec![match change.below {
        None => edit(text, node, field, &value)?,
        Some(below) => edit(text, on_narrow(node, below)?, field, &value)?,
    }];
    // `first` goes by the name a node has in the file.
    if let Says::First(shown) = &change.says {
        edits.push(edit(text, place(&shown.as_str().into())?, "id", &quoted(shown))?);
    }
    let mut written = text.to_string();
    edits.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
    for (at, value) in edits {
        written.replace_range(at, &value);
    }
    // Never a file that says something else than the window shows.
    read(&written).ok().filter(|layout| layout.root == meant).map(|_| written)
}

/// The names of `node`'s nodes, in the order [`read_placed`] has them.
fn as_placed(node: &Written, ids: &mut Vec<NodeId>) {
    let over = node.floats.iter().map(|float| &float.node);
    node.nodes().iter().chain(over).for_each(|inner| as_placed(inner, ids));
    ids.push(node.id.clone());
}

fn named<'n>(node: &'n mut Written, id: &NodeId) -> Option<&'n mut Written> {
    if node.id == *id {
        return Some(node);
    }
    let over = node.floats.iter_mut().map(|float| &mut float.node);
    node.holds.nodes_mut().iter_mut().chain(over).find_map(|inner| named(inner, id))
}

/// What `node` says of windows narrower than `below`.
fn on_narrow(node: Value, below: f32) -> Option<Value> {
    let says = |entry: &Value| entry.field("below").and_then(super::fields::width) == Some(below);
    node.field("narrow")?.list()?.into_iter().find(says)
}

/// What to write where in `text` for `object` to have `value` in `field`: in
/// place of the value there is, or after its last field and spaced as that is.
fn edit(text: &str, object: Value, field: &str, value: &str) -> Option<(Range<usize>, String)> {
    let fields = object.fields()?;
    if let Some((_, there)) = fields.iter().find(|(name, _)| name == field) {
        return Some((there.range_in(text), value.into()));
    }
    let [before @ .., (_, last)] = fields.as_slice() else { return None };
    let last = last.range_in(text);
    let before = before.last().map_or(object.range_in(text).start, |(_, value)| value.range_in(text).end);
    let space = text[before..last.start].split('"').next()?.trim_start().trim_start_matches([',', '{']);
    Some((last.end..last.end, format!(",{space}\"{field}\": {value}")))
}

impl Written {
    /// Take in `change`: the field that says it, and its value there. None
    /// where the node is so already, or has no words for it.
    fn take(&mut self, change: &Changed) -> Option<(&'static str, String)> {
        let narrow = match change.below {
            Some(below) => Some(self.narrow.iter_mut().find(|narrow| narrow.below == below)?),
            None => None,
        };
        match (&change.says, narrow) {
            (Says::Size(px), narrow) => {
                let px = px.round();
                let size = narrow.map_or(&mut self.along.size, |narrow| &mut narrow.size);
                anew(size, Some(Length::Fixed(px))).then(|| ("size", px.to_string()))
            }
            (Says::Folded(is), Some(Narrow { folded, .. })) => {
                anew(folded, Some(*is)).then(|| ("folded", is.to_string()))
            }
            (Says::Folded(false), None) if self.along.folded.is_none() => None,
            (Says::Folded(is), None) => anew(&mut self.along.folded, Some(*is)).then(|| ("folded", is.to_string())),
            (Says::Hidden(is), Some(Narrow { hidden, .. })) => {
                anew(hidden, Some(*is)).then(|| ("hidden", is.to_string()))
            }
            (Says::Hidden(is), None) => ((*is || self.hidden.is_some()) && anew(&mut self.hidden, Some(*is)))
                .then(|| ("hidden", is.to_string())),
            (Says::First(node), _) => match &mut self.holds {
                WrittenHolds::Stack { first, .. } => {
                    anew(first, Some(node.as_str().into())).then(|| ("first", quoted(node)))
                }
                _ => None,
            },
        }
    }
}

/// `is` in `field`: whether there was something else.
fn anew<T: PartialEq>(field: &mut T, is: T) -> bool {
    std::mem::replace(field, is) != *field
}

fn quoted(id: &str) -> String {
    format!("\"{id}\"")
}
