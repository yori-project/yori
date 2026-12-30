//! Resolve a tree in file order. A float has the same parent as a child.
use super::{Layout, Written};
use crate::model::{
    blocks::{Block, NodeId},
    look::{ByScheme, Look, resolve::Backgrounds},
    theme::{Scheme, Theme},
    theme_choice::ThemeChoice,
};
use std::collections::HashMap;

pub(crate) struct NodeLook {
    pub fonts: crate::model::look::fonts::Faces,
    pub theme: Theme,
    pub side: Option<Theme>,
    pub backgrounds: Backgrounds,
    pub over_background: bool,
    pub block: Option<Block>,
}

type Variants = ByScheme<Look>;

impl Layout {
    pub(crate) fn root_id(&self) -> &NodeId {
        &self.root.id
    }

    pub(crate) fn follows_system(&self) -> bool {
        self.root.follows_system()
    }

    pub(crate) fn resolve_looks(
        &self,
        person: &Theme,
        mut choose: impl FnMut(&ThemeChoice) -> Theme,
    ) -> HashMap<NodeId, NodeLook> {
        let mut nodes = HashMap::new();
        let start =
            Inherited { fonts: &Default::default(), theme: person, scheme: person.scheme(), over_background: false };
        self.root.resolve(start, &mut Vec::new(), &mut choose, &mut nodes);
        nodes
    }
}

struct Inherited<'a> {
    fonts: &'a crate::model::look::fonts::Faces,
    theme: &'a Theme,
    scheme: Scheme,
    over_background: bool,
}

impl Written {
    pub(super) fn collect_barless(&self, ids: &mut std::collections::HashSet<NodeId>) {
        if self.block().is_some_and(Block::shows_terminals) && self.draws.pieces.as_deref() == Some(&[]) {
            ids.insert(self.id.clone());
        }
        for child in self.children() {
            child.collect_barless(ids);
        }
    }

    fn children(&self) -> impl Iterator<Item = &Self> {
        self.nodes().iter().chain(self.floats.iter().map(|f| &f.node))
    }

    pub(super) fn palette(&self) -> Option<&'static str> {
        if self.block() == Some(Block::Tabs) {
            return Some("chrome.strip");
        }
        let sidebar = self.draws.card.unwrap_or_else(|| super::lower::is_a_card(self))
            || self.block().is_some_and(|b| b.is_list() || b == Block::Account);
        sidebar.then_some("chrome.sidebar")
    }

    fn region(&self, theme: &Theme) -> Theme {
        match (&theme.chrome, self.palette()) {
            (Some(c), Some("chrome.strip")) => theme.with_ui(&c.strip),
            (Some(c), Some(_)) => theme.with_ui(&c.sidebar),
            _ => theme.clone(),
        }
    }

    fn follows_system(&self) -> bool {
        self.look.as_ref().is_some_and(|v| [&v.dark, &v.light].iter().any(|l| l.theme == Some(ThemeChoice::System)))
            || self.children().any(Self::follows_system)
    }

    fn resolve<'a>(
        &'a self,
        parent: Inherited,
        path: &mut Vec<&'a Variants>,
        choose: &mut impl FnMut(&ThemeChoice) -> Theme,
        nodes: &mut HashMap<NodeId, NodeLook>,
    ) {
        let choice = self.look.as_ref().and_then(|v| v.in_scheme(parent.scheme).theme.as_ref());
        let mut theme = choice.map(&mut *choose).unwrap_or_else(|| parent.theme.clone());
        // A colour override never selects a different branch for a child.
        let scheme = if choice.is_some() { theme.scheme() } else { parent.scheme };
        let mut fonts = crate::model::look::fonts::Faces::default();
        let mut backgrounds = Backgrounds::default();
        if let Some(v) = self.look.as_deref() {
            path.push(v);
            let look = v.in_scheme(scheme);
            fonts.clone_from(&look.fonts);
            let incoming = self.region(&theme);
            look.colors.apply(&mut theme, incoming);
            look.apply_sizes(&mut theme);
            backgrounds = look.resolve_node(&mut self.region(&theme));
        }
        fonts.inherit(parent.fonts);
        let block = self.block();
        if matches!(block, Some(Block::Terminal | Block::Panes)) {
            backgrounds.inherit(path.iter().rev().map(|l| l.in_scheme(scheme)), &mut theme);
        }
        let over_background = parent.over_background || backgrounds.root.is_some() || backgrounds.edges.needs_paint();
        for child in self.children() {
            child.resolve(Inherited { fonts: &fonts, theme: &theme, scheme, over_background }, path, choose, nodes);
        }
        if self.look.is_some() {
            path.pop();
        }
        let side = theme.chrome.as_ref().map(|c| theme.with_ui(&c.sidebar));
        nodes.insert(self.id.clone(), NodeLook { fonts, side, theme, backgrounds, over_background, block });
    }
}
