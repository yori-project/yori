//! How long each node of a row or a column is along it.

use super::super::{Ask, Asks, Folded, Length, Node, WithoutRoom};

/// What a node was given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Given {
    /// This much of its parent.
    Takes(f32),
    /// This much, over its neighbour.
    Covers(f32),
    /// What it takes folded.
    Folded(Folded),
    /// Nothing: it had no room.
    Closed,
}

impl Given {
    pub(super) fn len(&self) -> f32 {
        match self {
            Given::Takes(len) | Given::Covers(len) => *len,
            Given::Folded(folded) => folded.size,
            Given::Closed => 0.0,
        }
    }

    pub(super) fn covers(&self) -> bool {
        matches!(self, Given::Covers(_))
    }

    /// Whether it is one of the nodes that take their parent's room.
    fn takes(&self) -> bool {
        matches!(self, Given::Takes(_) | Given::Folded(_))
    }
}

/// What each of `nodes` is given of a parent with `room` to give: the
/// [`Length::Fixed`] in the order they claim it, then the nodes as long as
/// their content, and the rest to those that share it.
pub(super) fn lengths(nodes: &[&Node], room: f32, asks: &Asks) -> Vec<Given> {
    let mut sharing = Sharing { nodes, asks, room, given: vec![None; nodes.len()] };
    for i in sharing.fixed() {
        sharing.given[i] = Some(sharing.fixed_length(i));
    }
    let to_share = sharing.left();
    let gaps = sharing.gaps(None);
    for (i, node) in nodes.iter().enumerate() {
        if let Length::Content { share } = node.size {
            let len = sharing.content_length(i, to_share, share);
            sharing.given[i] = Some(Given::Takes(len));
        }
    }
    let by_content: f32 = nodes.iter().zip(&sharing.given).filter(|(n, _)| by_content(n)).map(|(_, g)| len(g)).sum();
    let left = (to_share - by_content - (sharing.gaps(None) - gaps)).max(0.0);
    let weights: f32 = nodes.iter().map(|n| weight(n)).sum();
    let share = |node: &Node| Given::Takes(left * weight(node) / weights);
    nodes.iter().zip(&sharing.given).map(|(node, given)| given.unwrap_or_else(|| share(node))).collect()
}

fn by_content(node: &Node) -> bool {
    matches!(node.size, Length::Content { .. })
}

fn len(given: &Option<Given>) -> f32 {
    given.map_or(0.0, |given| given.len())
}

fn weight(node: &Node) -> f32 {
    match node.size {
        Length::Rest(weight) => weight,
        Length::Fixed(_) | Length::Content { .. } => 0.0,
    }
}

/// A row's or column's room as its nodes are given theirs.
struct Sharing<'a> {
    nodes: &'a [&'a Node],
    asks: &'a Asks,
    room: f32,
    given: Vec<Option<Given>>,
}

impl Sharing<'_> {
    /// The nodes with a length of their own, in the order they claim it.
    fn fixed(&self) -> Vec<usize> {
        let mut fixed: Vec<usize> =
            (0..self.nodes.len()).filter(|i| matches!(self.nodes[*i].size, Length::Fixed(_))).collect();
        fixed.sort_by_key(|i| self.nodes[*i].claim);
        fixed
    }

    fn fixed_length(&self, i: usize) -> Given {
        let node = self.nodes[i];
        let usual = match node.size {
            Length::Fixed(len) => len,
            Length::Rest(_) | Length::Content { .. } => node.least,
        };
        let ask = self.asks.of(node.id);
        let room = self.left() - self.gap_of(i) - self.rests_least();
        let wanted = match ask {
            Some(Ask::Folded) => return folded(node),
            Some(Ask::Chosen(len) | Ask::Held(len)) => len.clamp(node.least, node.most),
            Some(Ask::Expanded) => room,
            _ => usual,
        };
        match node.without_room {
            WithoutRoom::Cover { under } if self.room < under => Given::Covers(wanted),
            _ if room >= node.least => Given::Takes(wanted.min(room)),
            _ if matches!(ask, Some(Ask::Held(_))) => Given::Takes(node.least),
            WithoutRoom::Fold(_) => folded(node),
            WithoutRoom::Close => Given::Closed,
            WithoutRoom::Shrink | WithoutRoom::Cover { .. } => Given::Takes(node.least),
        }
    }

    /// The length of a node as long as its content, of the `to_share` it
    /// shares with its siblings.
    fn content_length(&self, i: usize, to_share: f32, share: f32) -> f32 {
        let others = (0..self.nodes.len()).filter(|j| *j != i);
        let theirs: f32 = others
            .map(|j| {
                if by_content(self.nodes[j]) && self.given[j].is_some() { len(&self.given[j]) } else { self.content(j) }
            })
            .sum();
        let room = (to_share - theirs - self.gap_of(i)).max(0.0);
        self.content(i).min(room.max(share * to_share)).min(to_share)
    }

    fn content(&self, i: usize) -> f32 {
        match self.asks.of(self.nodes[i].id) {
            Some(Ask::Content(len)) => len,
            _ => 0.0,
        }
    }

    /// What the nodes given theirs so far leave.
    fn left(&self) -> f32 {
        let taken = self.given.iter().flatten().filter(|given| given.takes());
        let left = taken.fold(self.room, |left, given| left - given.len());
        (left - self.gaps(None)).max(0.0)
    }

    /// The gap the `i`th node adds.
    fn gap_of(&self, i: usize) -> f32 {
        self.gaps(Some(i)) - self.gaps(None)
    }

    /// The gaps between the nodes that take room: those given theirs, those
    /// that share the rest, and the `one` more asked about.
    fn gaps(&self, one: Option<usize>) -> f32 {
        let taking = (0..self.nodes.len()).filter(|i| {
            let rest = matches!(self.nodes[*i].size, Length::Rest(_));
            rest || Some(*i) == one || self.given[*i].is_some_and(|given| given.takes())
        });
        taking.skip(1).map(|i| self.nodes[i].gap).sum()
    }

    /// What the nodes that share the rest keep.
    fn rests_least(&self) -> f32 {
        self.nodes.iter().filter(|n| matches!(n.size, Length::Rest(_))).map(|n| n.least).sum()
    }
}

fn folded(node: &Node) -> Given {
    match node.without_room {
        WithoutRoom::Fold(folded) => Given::Folded(folded),
        WithoutRoom::Shrink | WithoutRoom::Close | WithoutRoom::Cover { .. } => Given::Takes(node.least),
    }
}
