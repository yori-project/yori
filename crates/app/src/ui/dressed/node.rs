//! The active box travels with a Look, while the personal theme and pictures
//! belong to the whole window.
use super::{Backgrounds, Dressed};
use crate::model::blocks::{Block, NodeId};
use crate::ui::scene::Look;

#[derive(Clone, Copy)]
pub(in crate::ui) struct AtNode<'a> {
    pub window: &'a Dressed,
    pub backgrounds: &'a Backgrounds,
    pub over_background: bool,
    pub root: bool,
}

impl Dressed {
    pub(in crate::ui) fn root(&self) -> AtNode<'_> {
        AtNode {
            window: self,
            backgrounds: &self.backgrounds,
            over_background: self.backgrounds.root.is_some(),
            root: true,
        }
    }

    pub(super) fn boxes(&self) -> impl Iterator<Item = &Backgrounds> {
        std::iter::once(&self.backgrounds).chain(self.nodes.values().map(|n| &n.backgrounds))
    }
}

impl Look<'_> {
    pub(in crate::ui) fn in_node(&self, id: &NodeId) -> Self {
        let mut look = self.for_region(self.theme);
        if let Some(at) = self.dressed
            && let Some(node) = at.window.nodes.get(id)
        {
            look.theme = &node.theme;
            look.dressed = Some(AtNode {
                window: at.window,
                backgrounds: &node.backgrounds,
                over_background: node.over_background,
                root: at.window.root_id.as_ref() == Some(id),
            });
        }
        look
    }

    pub(in crate::ui) fn in_block(&self, block: Block) -> Self {
        let id = self.dressed.and_then(|at| at.window.nodes.iter().find(|(_, n)| n.block == Some(block)));
        match id {
            Some((id, _)) => self.in_node(id),
            None => self.for_region(self.theme),
        }
    }

    pub(in crate::ui) fn replaces_fill(&self) -> bool {
        self.dressed.is_some_and(|d| !d.root && d.backgrounds.root.is_some())
    }
}
