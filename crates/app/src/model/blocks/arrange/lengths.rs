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

/// What each of `nodes` is given of a parent with `room` to give: first those
/// asked to fold, then by [`Turn`]. Together they can be given more than
/// there is, by nodes that take their least all the same.
pub(super) fn lengths(nodes: &[&Node], room: f32, asks: &Asks) -> Vec<Given> {
    let asked = |node: &&Node| (asks.of(node.id) == Some(Ask::Folded)).then(|| folded(node));
    let mut sharing = Sharing { nodes, asks, room, given: nodes.iter().map(asked).collect() };
    for i in sharing.waiting(Turn::Fixed) {
        sharing.given[i] = Some(sharing.fixed_length(i));
    }
    let to_share = sharing.left();
    for i in sharing.waiting(Turn::Content) {
        sharing.given[i] = Some(sharing.content_length(i, to_share));
    }
    for i in sharing.waiting(Turn::Rest).into_iter().rev() {
        sharing.given[i] = sharing.gives_way(i);
    }
    sharing.share_the_rest();
    sharing.given.into_iter().map(|given| given.unwrap_or(Given::Takes(0.0))).collect()
}

/// When a node is given its length, by its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    Fixed,
    Content,
    Rest,
}

impl Turn {
    fn of(node: &Node) -> Turn {
        match node.size {
            Length::Fixed(_) => Turn::Fixed,
            Length::Content { .. } => Turn::Content,
            Length::Rest(_) => Turn::Rest,
        }
    }
}

fn weight(node: &Node) -> f32 {
    match node.size {
        Length::Rest(weight) => weight,
        Length::Fixed(_) | Length::Content { .. } => 0.0,
    }
}

/// `len`, but no more than `node`'s most and no less than its least.
fn held(node: &Node, len: f32) -> f32 {
    len.min(node.most).max(node.least)
}

/// A row's or column's room as its nodes are given theirs.
struct Sharing<'a> {
    nodes: &'a [&'a Node],
    asks: &'a Asks,
    room: f32,
    given: Vec<Option<Given>>,
}

impl Sharing<'_> {
    /// The nodes of `turn` not given theirs yet, in the order they claim it.
    fn waiting(&self, turn: Turn) -> Vec<usize> {
        let waits = |i: &usize| self.given[*i].is_none() && Turn::of(self.nodes[*i]) == turn;
        let mut waiting: Vec<usize> = (0..self.nodes.len()).filter(waits).collect();
        waiting.sort_by_key(|i| self.nodes[*i].claim);
        waiting
    }

    fn fixed_length(&self, i: usize) -> Given {
        let node = self.nodes[i];
        let room = self.room_for(i);
        let wanted = match (self.asks.of(node.id), node.size) {
            (Some(Ask::Expanded), _) => room,
            (Some(Ask::Chosen(len) | Ask::Held(len)), _) | (_, Length::Fixed(len)) => len,
            (_, Length::Rest(_) | Length::Content { .. }) => node.least,
        };
        self.fitted(i, held(node, wanted), room)
    }

    /// The length of a node as long as its content, of the `to_share` it
    /// shares with its siblings.
    fn content_length(&self, i: usize, to_share: f32) -> Given {
        let node = self.nodes[i];
        let share = match node.size {
            Length::Content { share } => share,
            Length::Fixed(_) | Length::Rest(_) => 0.0,
        };
        let others = (0..self.nodes.len()).filter(|j| *j != i && Turn::of(self.nodes[*j]) != Turn::Fixed);
        let theirs: f32 = others.map(|j| self.given[j].map_or(self.content(j), |given| given.len())).sum();
        let room = (to_share - theirs - self.gap_of(i)).max(0.0);
        let wanted = self.content(i).min(room.max(share * to_share)).min(to_share);
        self.fitted(i, held(node, wanted), self.room_for(i))
    }

    /// What a node that shares the rest is given where its siblings' leasts
    /// don't leave it its own: none where it shares it all the same.
    fn gives_way(&self, i: usize) -> Option<Given> {
        let node = self.nodes[i];
        let weights: f32 = self.waiting(Turn::Rest).iter().map(|j| weight(self.nodes[*j])).sum();
        let share = held(node, self.left() * weight(node) / weights);
        match self.fitted(i, share, self.room_for(i)) {
            Given::Takes(_) => None,
            given => Some(given),
        }
    }

    /// The `i`th node, which would be `wanted` long and has `room`.
    fn fitted(&self, i: usize, wanted: f32, room: f32) -> Given {
        let node = self.nodes[i];
        match node.without_room {
            WithoutRoom::Cover { under } if self.room < under => Given::Covers(wanted),
            _ if room >= node.least => Given::Takes(wanted.min(room)),
            _ if matches!(self.asks.of(node.id), Some(Ask::Held(_))) => Given::Takes(node.least),
            WithoutRoom::Fold(_) => folded(node),
            WithoutRoom::Close => Given::Closed,
            WithoutRoom::Shrink | WithoutRoom::Cover { .. } => Given::Takes(node.least),
        }
    }

    /// Share what is left by weight, and share again what a node held to its
    /// least or its most takes from the others or leaves them. Too little for
    /// their leasts goes to them in the order they claim it.
    fn share_the_rest(&mut self) {
        let leasts: f32 = self.waiting(Turn::Rest).iter().map(|i| self.nodes[*i].least).sum();
        if leasts > self.left() {
            for i in self.waiting(Turn::Rest) {
                self.given[i] = Some(Given::Takes(self.nodes[i].least.min(self.left())));
            }
        }
        loop {
            let waiting = self.waiting(Turn::Rest);
            let weights: f32 = waiting.iter().map(|i| weight(self.nodes[*i])).sum();
            let left = self.left();
            let share = |i: usize| left * weight(self.nodes[i]) / weights;
            let moved = |i: usize| held(self.nodes[i], share(i)) - share(i);
            let all_moved: f32 = waiting.iter().map(|i| moved(*i)).sum();
            let settles = |i: &usize| all_moved == 0.0 || moved(*i) * all_moved > 0.0;
            let settled: Vec<(usize, f32)> =
                waiting.into_iter().filter(settles).map(|i| (i, held(self.nodes[i], share(i)))).collect();
            if settled.is_empty() {
                return;
            }
            for (i, len) in settled {
                self.given[i] = Some(Given::Takes(len));
            }
        }
    }

    /// What the `i`th node can take: what is left, but for the leasts of
    /// those given theirs after it. All that share the rest share it at once.
    fn room_for(&self, i: usize) -> f32 {
        let turn = Turn::of(self.nodes[i]);
        let after = |j: &usize| {
            let theirs = Turn::of(self.nodes[*j]);
            *j != i && self.given[*j].is_none() && (theirs > turn || theirs == Turn::Rest)
        };
        let kept: f32 = (0..self.nodes.len()).filter(after).map(|j| self.nodes[j].least + self.gap_of(j)).sum();
        self.left() - self.gap_of(i) - kept
    }

    /// The length of the `i`th node's content, as far as it can have it.
    fn content(&self, i: usize) -> f32 {
        let content = match self.asks.of(self.nodes[i].id) {
            Some(Ask::Content(len)) => len,
            _ => 0.0,
        };
        held(self.nodes[i], content)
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
        let taking = (0..self.nodes.len()).filter(|i| match self.given[*i] {
            Some(given) => given.takes(),
            None => Some(*i) == one || Turn::of(self.nodes[*i]) == Turn::Rest,
        });
        taking.skip(1).map(|i| self.nodes[i].gap).sum()
    }
}

fn folded(node: &Node) -> Given {
    match node.without_room {
        WithoutRoom::Fold(folded) => Given::Folded(folded),
        WithoutRoom::Shrink | WithoutRoom::Close | WithoutRoom::Cover { .. } => Given::Takes(node.least),
    }
}
