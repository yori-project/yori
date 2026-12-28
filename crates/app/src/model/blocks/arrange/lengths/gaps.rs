//! The gaps between the nodes of a row that take room of it.

use super::Node;

/// The nodes taking room, and what is kept between them: each one's own gap,
/// but for the first of them, which has none.
pub(super) struct Gaps<'a> {
    nodes: &'a [&'a Node],
    taking: Vec<bool>,
    /// The first that takes room, or how many nodes there are.
    first: usize,
    /// The gaps of all that do, the first's too.
    sum: f32,
}

impl<'a> Gaps<'a> {
    pub(super) fn none(nodes: &'a [&'a Node]) -> Gaps<'a> {
        Gaps { nodes, taking: vec![false; nodes.len()], first: nodes.len(), sum: 0.0 }
    }

    /// The `i`th node takes room: how much more is kept for it.
    pub(super) fn add(&mut self, i: usize) -> f32 {
        let before = self.first;
        self.taking[i] = true;
        self.sum += self.nodes[i].gap;
        self.first = self.first.min(i);
        if i > before { self.nodes[i].gap } else { self.gap_of(before) }
    }

    /// The `i`th node takes none any more.
    pub(super) fn remove(&mut self, i: usize) {
        self.taking[i] = false;
        self.sum -= self.nodes[i].gap;
        while self.taking.get(self.first) == Some(&false) {
            self.first += 1;
        }
    }

    pub(super) fn between(&self) -> f32 {
        self.sum - self.gap_of(self.first)
    }

    fn gap_of(&self, i: usize) -> f32 {
        self.nodes.get(i).map_or(0.0, |node| node.gap)
    }
}
