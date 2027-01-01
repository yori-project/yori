//! Layouts in files: what one says ([`Layout`], from [`read`]) and the tree
//! of blocks it is in a theme ([`Layout::tree`]). Pure: text goes in, and a
//! tree or the first [`Mistake`] comes out. A layout runs nothing: no field
//! names a program, a script or an address, and only the config reader opens validated local pictures and fonts.
//!
//! A file may be a stranger's, so all of it is bounded: [`MAX_NODES`] deep to
//! [`MAX_DEPTH`], and each field by its own range.

mod copy;
pub(crate) mod editor;
mod fields;
mod found;
mod json;
mod kept;
mod looks;
mod lower;
pub(crate) use looks::NodeLook;
mod mistake;
pub mod names;
mod read;
pub(crate) mod scene;
#[cfg(test)]
mod tests;
pub(crate) mod window;
mod write;

pub use copy::{CopyResult, Copying, NewFile, Over};
pub(crate) use found::Folder;
pub use found::{FileRead, Found};
pub use kept::Kept;
pub use mistake::{At, Mistake, Notice, NoticeOf, Step, Wrong, is_unseen, shown_word, spelled};
pub use read::read;
pub use write::{Changed, Prepared, Says, WriteError, with_changes};

use crate::model::blocks::{Block, Extent, LayoutPiece, Length, Narrow, Near, NodeId, Side, WithoutRoom};
#[cfg(test)]
use crate::model::blocks::{LookNumbers, Node};
use std::sync::Arc;

/// The most blocks, rows, columns and stacks in one layout.
pub const MAX_NODES: usize = 1000;
/// The most levels of them.
pub const MAX_DEPTH: usize = 32;
/// Changes retained per window, including those only a later release understands.
pub const MOST_CHANGES: usize = 1000;
/// The most bytes in a layout's file.
pub const MAX_FILE: u64 = 4 << 20;
/// The name of Yori's own layout.
pub const YORI: &str = "yori";
/// Other shipped layouts, available without a config folder.
pub const SHIPPED: [(&str, &str); 6] = [
    ("focus", include_str!("../../layouts/focus/layout.json")),
    ("agents", include_str!("../../layouts/agents/layout.json")),
    (scene::NAME, include_str!("../../layouts/scene/layout.json")),
    ("zen-cockpit", include_str!("../../layouts/zen-cockpit/layout.json")),
    ("command-deck", include_str!("../../layouts/command-deck/layout.json")),
    ("glass", include_str!("../../layouts/glass/layout.json")),
];

/// The shipped layout called `name`, in its own spelling, and its file.
pub fn shipped(name: &str) -> Option<(&'static str, &'static str)> {
    SHIPPED.into_iter().find(|(id, _)| names::same(id, name))
}
/// The file in a layout's folder.
pub const FILE: &str = "layout.json";

/// The two references supplied in the person's layouts folder.
pub const SCHEMA: &str = "layout-schema-1.json";
/// The authoring guide for this schema.
pub const GUIDE: &str = "guide-1.md";

/// Yori's own layout, as a file: every window's until a person picks another.
pub const YORIS_FILE: &str = include_str!("../../layouts/yori/layout.json");

/// Every built-in file in picker order, including the default.
pub(crate) fn built_ins() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once((YORI, YORIS_FILE)).chain(SHIPPED)
}

/// The tree of Yori's own layout, in a look of `look`.
#[cfg(test)]
pub fn yoris_tree(look: &LookNumbers) -> Node {
    yoris().tree(look)
}

/// Yori's own layout.
pub fn yoris() -> Layout {
    match read(YORIS_FILE) {
        Ok(layout) => layout,
        Err(mistake) => unreachable!("the app is built with a layout that reads: {mistake:?}"),
    }
}

/// A layout as its file says it, whatever the theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The file, which a copy is made from.
    pub text: Arc<str>,
    root: Written,
    pub(crate) barless: std::collections::HashSet<NodeId>,
    pub(crate) window: window::WindowRequest,
    pub(crate) has_look: bool,
    pub(crate) needs_fonts: bool,
    pub(crate) font_files: std::collections::BTreeSet<String>,
    pub(crate) images: std::collections::BTreeSet<String>,
    /// What in its file this version passes over, the first of them.
    pub notices: Vec<Notice>,
    /// How many more there are.
    pub more_notices: usize,
}

/// A node as a file says it: nothing where it says nothing.
#[derive(Debug, Clone, PartialEq)]
struct Written {
    look: Option<Arc<super::look::ByScheme<super::look::Look>>>,
    id: NodeId,
    holds: WrittenHolds,
    along: Along,
    padding: Padding,
    hidden: Option<bool>,
    narrow: Vec<Narrow>,
    floats: Vec<WrittenFloat>,
    draws: WrittenDraws,
}

#[derive(Debug, Clone, PartialEq)]
enum WrittenHolds {
    Row(Vec<Written>),
    Column(Vec<Written>),
    Stack { nodes: Vec<Written>, first: Option<NodeId>, switcher: SwitcherAt },
    Block(Block),
}

impl WrittenHolds {
    fn nodes_mut(&mut self) -> &mut [Written] {
        match self {
            WrittenHolds::Row(nodes) | WrittenHolds::Column(nodes) | WrittenHolds::Stack { nodes, .. } => nodes,
            WrittenHolds::Block(_) => &mut [],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum SwitcherAt {
    Top,
    Bottom,
    Nowhere,
}

/// How a node is along its parent.
#[derive(Debug, Clone, PartialEq, Default)]
struct Along {
    size: Option<Length>,
    least: Option<Least>,
    most: Option<Least>,
    gap: Option<Distance>,
    edge: Option<Side>,
    without_room: Option<WithoutRoom>,
    priority: Option<u8>,
    /// It is folded until the person unfolds it, or the other way round.
    folded: Option<bool>,
}

/// A length a node is at least, or at most.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Least {
    /// Its margins included.
    Whole(f32),
    /// Besides its margins.
    Inside(f32),
}

/// A length that can be the theme's.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Distance {
    Pixels(f32),
    Gap,
    Inset,
}

/// A node's own margins: none where it says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Padding {
    left: Option<Distance>,
    top: Option<Distance>,
    right: Option<Distance>,
    bottom: Option<Distance>,
}

#[derive(Debug, Clone, PartialEq)]
struct WrittenFloat {
    node: Written,
    at: (Near, Near),
    from: (f32, f32),
    width: Extent,
    height: Extent,
}

/// What a node says of what it draws.
#[derive(Debug, Clone, PartialEq, Default)]
struct WrittenDraws {
    card: Option<bool>,
    head: Option<Vec<LayoutPiece>>,
    pieces: Option<Arc<[LayoutPiece]>>,
    drop_order: Option<Arc<[LayoutPiece]>>,
    without_folders: bool,
    every_agent: Option<bool>,
    shows_chosen: bool,
}

impl Written {
    fn nodes(&self) -> &[Written] {
        match &self.holds {
            WrittenHolds::Row(nodes) | WrittenHolds::Column(nodes) | WrittenHolds::Stack { nodes, .. } => nodes,
            WrittenHolds::Block(_) => &[],
        }
    }

    fn block(&self) -> Option<Block> {
        if let WrittenHolds::Block(block) = self.holds { Some(block) } else { None }
    }

    /// Whether `block` is anywhere in it or over it.
    fn has(&self, block: Block) -> bool {
        self.has_any(&|found| found == block)
    }

    /// Whether terminals are drawn anywhere in it or over it.
    fn has_terminals(&self) -> bool {
        self.has_any(&Block::shows_terminals)
    }

    fn has_any(&self, wanted: &dyn Fn(Block) -> bool) -> bool {
        self.block().is_some_and(wanted)
            || self.nodes().iter().any(|node| node.has_any(wanted))
            || self.floats.iter().any(|float| float.node.has_any(wanted))
    }
}
