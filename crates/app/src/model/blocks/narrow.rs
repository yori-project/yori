//! What a tree is instead in a narrow window.

use super::{Extent, Float, Holds, Length, Node};
use std::borrow::Cow;

/// What a node is in a window narrower than `below`: where it says nothing,
/// as in any other.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Narrow {
    /// The window's width it is for, in logical pixels.
    pub below: f32,
    /// How long the node is.
    pub size: Option<Length>,
    /// Whether it is folded.
    pub folded: Option<bool>,
    /// Whether it is hidden.
    pub hidden: Option<bool>,
    /// How wide a float is.
    pub width: Option<Extent>,
    /// How high a float is.
    pub height: Option<Extent>,
}

impl Node {
    /// It as it is in a window `width` wide.
    pub fn at_width(&self, width: f32) -> Cow<'_, Node> {
        if !self.walk().any(|node| node.narrow_at(width).next().is_some()) {
            return Cow::Borrowed(self);
        }
        let mut narrowed = self.clone();
        narrowed.become_narrow(width);
        Cow::Owned(narrowed)
    }

    /// Which window width it changed under, in one `width` wide.
    pub fn narrowed_below(&self, width: f32) -> Option<f32> {
        self.narrow_at(width).next().map(|narrow| narrow.below)
    }

    /// What it says of a window `width` wide, the narrowest first: its word
    /// goes before the others'.
    pub(crate) fn narrow_at(&self, width: f32) -> impl DoubleEndedIterator<Item = &Narrow> {
        let mut said: Vec<&Narrow> = self.narrow.iter().filter(|narrow| width < narrow.below).collect();
        said.sort_by(|a, b| a.below.total_cmp(&b.below));
        said.into_iter()
    }

    fn become_narrow(&mut self, width: f32) {
        let said: Vec<Narrow> = self.narrow_at(width).rev().copied().collect();
        for narrow in said {
            self.size = narrow.size.unwrap_or(self.size);
            self.starts_folded = narrow.folded.unwrap_or(self.starts_folded);
            self.hidden = narrow.hidden.unwrap_or(self.hidden);
        }
        for float in &mut self.floats {
            float.become_narrow(width);
        }
        match &mut self.holds {
            Holds::Row(nodes) | Holds::Column(nodes) => nodes.iter_mut().for_each(|node| node.become_narrow(width)),
            Holds::Stack(stack) => stack.nodes.iter_mut().for_each(|node| node.become_narrow(width)),
            Holds::Block(_) => {}
        }
    }
}

impl Float {
    fn become_narrow(&mut self, width: f32) {
        let said: Vec<Narrow> = self.node.narrow_at(width).rev().copied().collect();
        for narrow in said {
            self.width = narrow.width.unwrap_or(self.width);
            self.height = narrow.height.unwrap_or(self.height);
        }
        self.node.become_narrow(width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::blocks::Block;

    #[test]
    fn the_narrowest_that_applies_has_the_say_for_each_field_and_wider_again_nothing_has() {
        let narrow = |below, size, hidden| Narrow { below, size, hidden, ..Narrow::default() };
        let list = Node {
            size: Length::Fixed(320.0),
            narrow: vec![narrow(900.0, Some(Length::Fixed(240.0)), Some(false)), narrow(640.0, None, Some(true))],
            ..Node::new("list", Holds::Block(Block::Agents))
        };
        let tree = Node::new("window", Holds::Row(vec![list]));
        let at = |width| {
            let tree = tree.at_width(width);
            (tree.nodes()[0].size, tree.nodes()[0].hidden, tree.nodes()[0].narrowed_below(width))
        };
        assert_eq!(at(900.0), (Length::Fixed(320.0), false, None));
        assert_eq!(at(899.0), (Length::Fixed(240.0), false, Some(900.0)));
        assert_eq!(at(639.0), (Length::Fixed(240.0), true, Some(640.0)));
        assert!(matches!(tree.at_width(900.0), Cow::Borrowed(_)), "nothing is copied where nothing changes");
    }
}
