//! A layout's text with what a person changed in its window written in it:
//! the values that changed and nothing else, so that their order, spacing,
//! notes and unknown fields stay.

use super::json::Value;
use super::read::{read, read_placed};
use super::{Written, WrittenHolds};
use crate::model::blocks::{Length, Narrow, NodeId};
use std::collections::HashMap;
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

/// Why no bytes may be installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// The edited file exceeds the reader's byte limit.
    TooBig,
    /// The edited file would not give the intended tree.
    Verification,
}

/// Verified text and the changes which must stay with the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    /// The layout as it will be read.
    pub layout: std::sync::Arc<super::Layout>,
    /// Changes without a field at their site.
    pub unsupported: Vec<Changed>,
}

/// Collect edits at the original offsets. No intermediate file is parsed.
pub fn with_changes(text: &str, changes: &[Changed]) -> Result<Prepared, WriteError> {
    let (mut layout, places) = read_placed(text).map_err(|_| WriteError::Verification)?;
    let mut nodes = Vec::new();
    index(&layout.root, Site::Alone, &mut nodes);
    let sites = nodes.into_iter().zip(places).map(|((id, site), value)| (id, (site, value))).collect();
    let mut plan = Plan { text, sites, edits: Vec::new(), unsupported: Vec::new() };
    let mut grouped = HashMap::new();
    for change in changes {
        if plan.sites.contains_key(&change.node) {
            grouped.entry(&change.node).or_insert_with(Vec::new).push(change);
        } else {
            plan.unsupported.push(change.clone());
        }
    }
    plan.collect(&mut layout.root, &grouped)?;
    let written = apply(text, plan.edits)?;
    let verified = read(&written).map_err(|_| WriteError::Verification)?;
    if verified.root != layout.root {
        return Err(WriteError::Verification);
    }
    Ok(Prepared { layout: verified.into(), unsupported: plan.unsupported })
}

#[derive(Clone, Copy)]
pub(super) enum Site {
    Along,
    Alone,
}

pub(super) fn index(node: &Written, site: Site, nodes: &mut Vec<(NodeId, Site)>) {
    let inner = match node.holds {
        WrittenHolds::Row(_) | WrittenHolds::Column(_) => Site::Along,
        _ => Site::Alone,
    };
    for child in node.nodes() {
        index(child, inner, nodes);
    }
    for float in &node.floats {
        index(&float.node, Site::Alone, nodes);
    }
    nodes.push((node.id.clone(), site));
}

type Edit = (Range<usize>, String);

struct Plan<'a> {
    text: &'a str,
    sites: HashMap<NodeId, (Site, Value<'a>)>,
    edits: Vec<Edit>,
    unsupported: Vec<Changed>,
}

impl Plan<'_> {
    fn collect(&mut self, node: &mut Written, grouped: &HashMap<&NodeId, Vec<&Changed>>) -> Result<(), WriteError> {
        if let Some(changes) = grouped.get(&node.id) {
            for change in changes {
                self.add(node, change)?;
            }
        }
        for child in node.holds.nodes_mut() {
            self.collect(child, grouped)?;
        }
        for float in &mut node.floats {
            self.collect(&mut float.node, grouped)?;
        }
        Ok(())
    }

    fn add(&mut self, node: &mut Written, change: &Changed) -> Result<(), WriteError> {
        let &(site, place) = self.sites.get(&node.id).ok_or(WriteError::Verification)?;
        if !node.supports(site, change) {
            self.unsupported.push(change.clone());
            return Ok(());
        }
        let Some((field, value)) = node.take(change) else { return Ok(()) };
        let object = match change.below {
            None => place,
            Some(below) => on_narrow(place, below).ok_or(WriteError::Verification)?,
        };
        self.edits.push(edit(self.text, object, field, &value).ok_or(WriteError::Verification)?);
        if let Says::First(shown) = &change.says {
            let id = NodeId::from(shown.as_str());
            let &(_, target) = self.sites.get(&id).ok_or(WriteError::Verification)?;
            self.edits.push(edit(self.text, target, "id", &quoted(shown)).ok_or(WriteError::Verification)?);
        }
        Ok(())
    }
}

/// Walk backwards, collecting slices so each byte moves just once.
pub(super) fn apply(text: &str, mut edits: Vec<Edit>) -> Result<String, WriteError> {
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut end = text.len();
    let mut pieces = Vec::new();
    for (range, value) in edits.iter().rev() {
        pieces.push(text.get(range.end..end).ok_or(WriteError::Verification)?);
        pieces.push(value.as_str());
        end = range.start;
    }
    pieces.push(&text[..end]);
    if pieces.iter().map(|s| s.len() as u64).sum::<u64>() > super::MAX_FILE {
        return Err(WriteError::TooBig);
    }
    pieces.reverse();
    Ok(pieces.concat())
}

/// What `node` says of windows narrower than `below`.
pub(super) fn on_narrow(node: Value, below: f32) -> Option<Value> {
    let says = |entry: &Value| entry.field("below").and_then(super::fields::width) == Some(below);
    node.field("narrow")?.list()?.into_iter().find(says)
}

/// What to write where in `text` for `object` to have `value` in `field`: in
/// place of the value there is, or after its last field and spaced as that is.
pub(super) fn edit(text: &str, object: Value, field: &str, value: &str) -> Option<(Range<usize>, String)> {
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
    fn supports(&self, site: Site, change: &Changed) -> bool {
        if let Some(below) = change.below
            && !self.narrow.iter().any(|n| n.below == below)
        {
            return false;
        }
        match change.says {
            Says::Size(_) | Says::Folded(_) => matches!(site, Site::Along),
            Says::First(_) => matches!(self.holds, WrittenHolds::Stack { .. }) && change.below.is_none(),
            Says::Hidden(_) => true,
        }
    }

    /// Take in `change`: the field that says it, and its value there. None
    /// where the node is so already, or has no words for it.
    fn take(&mut self, change: &Changed) -> Option<(&'static str, String)> {
        let narrow = match change.below {
            Some(below) => Some(self.narrow.iter_mut().find(|narrow| narrow.below == below)?),
            None => None,
        };
        match (&change.says, narrow) {
            (Says::Size(px), narrow) => {
                let px = *px;
                let size = narrow.map_or(&mut self.along.size, |narrow| &mut narrow.size);
                anew(size, Some(Length::Fixed(px))).then(|| ("size", px.to_string()))
            }
            (Says::Folded(is), Some(Narrow { folded, .. })) => {
                anew(folded, Some(*is)).then(|| ("folded", is.to_string()))
            }
            (Says::Folded(is), None) => changed_flag(&mut self.along.folded, *is, "folded"),
            (Says::Hidden(is), Some(Narrow { hidden, .. })) => {
                anew(hidden, Some(*is)).then(|| ("hidden", is.to_string()))
            }
            (Says::Hidden(is), None) => changed_flag(&mut self.hidden, *is, "hidden"),
            (Says::First(node), _) => match &mut self.holds {
                WrittenHolds::Stack { first, .. } => {
                    anew(first, Some(node.as_str().into())).then(|| ("first", quoted(node)))
                }
                _ => None,
            },
        }
    }
}

/// Outside a narrow override, an omitted flag already means false.
fn changed_flag(field: &mut Option<bool>, value: bool, name: &'static str) -> Option<(&'static str, String)> {
    if field.unwrap_or_default() == value {
        return None;
    }
    *field = Some(value);
    Some((name, value.to_string()))
}

/// `is` in `field`: whether there was something else.
fn anew<T: PartialEq>(field: &mut T, is: T) -> bool {
    std::mem::replace(field, is) != *field
}

fn quoted(id: &str) -> String {
    format!("\"{id}\"")
}
