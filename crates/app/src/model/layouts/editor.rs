//! Typed edits against a single verified reading. Only the config thread
//! needs offsets or parses the source.
mod patch;
mod structure;
#[cfg(test)]
mod tests;

use super::json::Value;
use super::{NewFile, Prepared, WriteError, Written, read, with_changes, write};
use crate::model::blocks::{Block, LayoutPiece, Length, Node, NodeId, Side};
use WriteError::Verification;
use std::sync::Arc;

pub(crate) const BLOCKS: [Block; 11] = read::BLOCKS;

pub(crate) fn addable(root: &Node, kind: Block) -> bool {
    !read::ONCE.contains(&kind) || !root.has(kind)
}

impl super::Layout {
    pub(crate) fn default_pieces(&self, node: &Node) -> bool {
        self.root
            .find(&node.id)
            .is_some_and(|n| n.draws.head.is_none() && n.draws.pieces.is_none() && n.draws.drop_order.is_none())
    }

    pub(crate) fn written_size(&self, node: &Node, width: f32) -> Option<Length> {
        let written = self.root.find(&node.id)?;
        let below = node.narrow_at(width).find(|n| n.size.is_some()).map(|n| n.below);
        match below {
            Some(value) => written.narrow.iter().find(|n| n.below == value)?.size,
            None => written.along.size,
        }
    }
}

pub(crate) const MAX_SIZE: f32 = super::fields::MOST_PIXELS as f32;

pub(crate) type Resize = (NodeId, f32, Option<f32>);

#[derive(Debug, Clone, Copy)]
pub(crate) struct ResizePreview {
    pub side: Side,
    pub delta: f32,
    pub pixels: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    Change { id: NodeId, field: Property, below: Option<f32> },
    ResizePair { first: Resize, second: Resize },
    Add(NodeId, Block, Side),
    Remove(NodeId),
    Move { from: NodeId, to: NodeId, side: Side },
    Save,
    Undo(Arc<str>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Property {
    Fixed(f32),
    Dragged(f32),
    Content(f32),
    Rest,
    Edge(Option<Side>),
    Hidden(bool),
    Lists(Agents),
    Shows(Terminal),
    Folders(bool),
    Card(bool),
    DefaultPieces,
    Pieces(Vec<LayoutPiece>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Agents {
    Window,
    All,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Terminal {
    Picked,
    Chosen,
}

pub(crate) fn prepare(file: &NewFile) -> Result<Prepared, WriteError> {
    let text = match &file.edit {
        None | Some(Edit::Save) => return with_changes(&file.text, &file.changes),
        Some(Edit::Undo(previous)) => previous.to_string(),
        Some(edit) => revised(&file.text, edit)?,
    };
    let layout = read(&text).map_err(|_| Verification)?;
    Ok(Prepared { layout: layout.into(), unsupported: vec![] })
}

fn revised(text: &str, edit: &Edit) -> Result<String, WriteError> {
    let (layout, places) = read::read_placed(text).map_err(|_| Verification)?;
    let mut nodes = Vec::new();
    write::index(&layout.root, write::Site::Alone, &mut nodes);
    let sites: Vec<_> = nodes.into_iter().map(|(id, _)| id).zip(places).collect();
    let replace = |id: &NodeId, field: &Property, below: Option<f32>| {
        let (node, site) = property_target(&layout.root, &sites, id, below)?;
        change(site, node, field).map(|value| (site.range_in(text), value))
    };
    let resize = |(id, px, below): &Resize| replace(id, &Property::Dragged(*px), *below);
    let patches = match edit {
        Edit::Change { id, field, below } => vec![replace(id, field, *below)?],
        Edit::ResizePair { first, second } => vec![resize(first)?, resize(second)?],
        _ => {
            let root = sites.last().ok_or(Verification)?.1;
            vec![(root.range_in(text), structure::arrange(text, &sites, edit)?)]
        }
    };
    write::apply(text, patches)
}

fn property_target<'a>(
    root: &'a Written,
    sites: &[(NodeId, Value<'a>)],
    id: &NodeId,
    below: Option<f32>,
) -> Result<(&'a Written, Value<'a>), WriteError> {
    let node = root.find(id).ok_or(Verification)?;
    let (_, at) = sites.iter().find(|(key, _)| key == id).ok_or(Verification)?;
    let site = match below {
        None => *at,
        Some(width) => write::on_narrow(*at, width).ok_or(Verification)?,
    };
    Ok((node, site))
}

fn change(at: Value, node: &Written, field: &Property) -> Result<String, WriteError> {
    use Property::*;
    let (key, value) = match field {
        Rest | Content(_) | Fixed(_) | Dragged(_) => ("size", size_value(field)),
        Edge(None) => return patch::without(at.written(), &["drag-edge"]),
        Edge(Some(edge)) => ("drag-edge", format!("\"{}\"", edge.name())),
        Hidden(hidden) => ("hidden", hidden.to_string()),
        Lists(scope) => ("lists", if *scope == Agents::All { r#""all""# } else { r#""window""# }.into()),
        Shows(choice) => ("shows", if *choice == Terminal::Picked { r#""picked""# } else { r#""chosen""# }.into()),
        Folders(on) => ("folders", on.to_string()),
        Card(on) => ("card", on.to_string()),
        DefaultPieces => return patch::without(at.written(), piece_fields(node)),
        Pieces(pieces) => return change_pieces(at, node, pieces),
    };
    patch::set(at.written(), key, &value)
}

fn size_value(field: &Property) -> String {
    match field {
        Property::Rest => r#""rest""#.into(),
        Property::Content(share) => super::kept::length(Length::Content { share: *share }),
        Property::Fixed(px) | Property::Dragged(px) => px.round().to_string(),
        _ => unreachable!("only sizing controls write size"),
    }
}

fn piece_fields(node: &Written) -> &'static [&'static str] {
    match node.block() {
        Some(block) if block.shows_terminals() => &["bar", "drop-order"],
        Some(_) => &["pieces"],
        None => &["head"],
    }
}

fn change_pieces(at: Value, node: &Written, pieces: &[LayoutPiece]) -> Result<String, WriteError> {
    let key = piece_fields(node)[0];
    let mut text = patch::set(at.written(), key, &serde_json::to_string(pieces).map_err(|_| Verification)?)?;
    if let Some(order) = &node.draws.drop_order {
        let kept: Vec<_> = order.iter().filter(|piece| pieces.contains(piece)).collect();
        if kept.len() != order.len() {
            text = patch::set(&text, "drop-order", &serde_json::to_string(&kept).map_err(|_| Verification)?)?;
        }
    }
    Ok(text)
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }
}
