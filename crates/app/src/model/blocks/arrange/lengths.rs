//! How long each node of a row or a column is along it: a sort of its nodes,
//! and then each looked at a fixed number of times, so a file with a thousand
//! of them is placed at once.

mod gaps;
mod rest;

use super::super::{Ask, Asks, Folded, Length, Node, WithoutRoom};
use gaps::Gaps;

/// What a node was given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) enum Given {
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
    pub(in super::super) fn len(&self) -> f32 {
        match self {
            Given::Takes(len) | Given::Covers(len) => *len,
            Given::Folded(folded) => folded.size,
            Given::Closed => 0.0,
        }
    }

    pub(in super::super) fn covers(&self) -> bool {
        matches!(self, Given::Covers(_))
    }
}

/// What each of `nodes` is given of a parent with `room` to give. First the
/// last to claim room fold, close or cover until the leasts of the others
/// fit; then what is over goes to each by [`Turn`], in the order they claim
/// it. Together they can be given more than there is, by nodes that take
/// their least all the same.
pub(in super::super) fn lengths(nodes: &[&Node], room: f32, asks: &Asks) -> Vec<Given> {
    let mut sharing = Sharing::of(nodes, room, asks);
    let order = sharing.order();
    sharing.make_room(&order);
    let content = order.partition_point(|i| sharing.turn(*i) < Turn::Content);
    let rest = order.partition_point(|i| sharing.turn(*i) < Turn::Rest);
    sharing.give_fixed(&order[..content]);
    sharing.give_content(&order[content..rest], &order[rest..]);
    sharing.share_the_rest(&order[rest..]);
    sharing.given.into_iter().map(|given| given.unwrap_or(Given::Takes(0.0))).collect()
}

/// When a node is given its length, by its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    Fixed,
    Content,
    Rest,
}

/// `len`, but no more than `node`'s most and no less than its least.
fn held(node: &Node, len: f32) -> f32 {
    len.min(node.most).max(node.least)
}

/// A row's or column's room as its nodes are given theirs.
struct Sharing<'a> {
    nodes: &'a [&'a Node],
    asks: Vec<Option<Ask>>,
    room: f32,
    given: Vec<Option<Given>>,
    /// The gaps between the nodes that take room.
    gaps: Gaps<'a>,
}

impl<'a> Sharing<'a> {
    fn of(nodes: &'a [&'a Node], room: f32, asks: &Asks) -> Sharing<'a> {
        Sharing {
            nodes,
            asks: nodes.iter().map(|node| asks.of(&node.id)).collect(),
            room,
            given: vec![None; nodes.len()],
            gaps: Gaps::none(nodes),
        }
    }

    fn size(&self, i: usize) -> Length {
        match self.asks[i] {
            Some(Ask::Chosen(len) | Ask::Held(len)) => Length::Fixed(len),
            _ => self.nodes[i].size,
        }
    }

    fn turn(&self, i: usize) -> Turn {
        match self.size(i) {
            Length::Fixed(_) => Turn::Fixed,
            Length::Content { .. } => Turn::Content,
            Length::Rest(_) => Turn::Rest,
        }
    }

    /// The nodes in the order they are given room.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.nodes.len()).collect();
        order.sort_by_key(|i| (self.turn(*i), self.nodes[*i].claim));
        order
    }

    /// Fold, close or lay over their neighbours those asked to be so, and
    /// then the last to claim room, until the leasts of the others fit.
    fn make_room(&mut self, order: &[usize]) {
        let mut needed = 0.0;
        for i in 0..self.nodes.len() {
            let node = self.nodes[i];
            match node.without_room {
                _ if self.asks[i] == Some(Ask::Folded) => self.given[i] = Some(Given::Folded(node.folded)),
                WithoutRoom::Cover { under } if self.room < under => {
                    self.given[i] = Some(Given::Covers(held(node, self.wanted(i))));
                    continue;
                }
                _ => {}
            }
            self.gaps.add(i);
            needed += self.given[i].map_or(node.least, |given| given.len());
        }
        for &i in order.iter().rev() {
            if needed + self.gaps.between() <= self.room {
                return;
            }
            needed -= self.gives_way(i);
        }
    }

    /// The `i`th node gives way as its tree says, if it does: what of its
    /// least that leaves the others.
    fn gives_way(&mut self, i: usize) -> f32 {
        let node = self.nodes[i];
        if self.given[i].is_some() || matches!(self.asks[i], Some(Ask::Held(_))) {
            return 0.0;
        }
        match node.without_room {
            WithoutRoom::Fold if node.folded.size < node.least => {
                self.given[i] = Some(Given::Folded(node.folded));
                node.least - node.folded.size
            }
            WithoutRoom::Close => {
                self.given[i] = Some(Given::Closed);
                self.gaps.remove(i);
                node.least
            }
            WithoutRoom::Fold | WithoutRoom::Shrink | WithoutRoom::Cover { .. } => 0.0,
        }
    }

    /// How long the `i`th node would be with room for it.
    fn wanted(&self, i: usize) -> f32 {
        match (self.asks[i], self.size(i)) {
            (Some(Ask::Expanded), _) | (_, Length::Rest(_)) => self.room,
            (_, Length::Fixed(len)) => len,
            (_, Length::Content { .. }) => self.content(i),
        }
    }

    /// Each of `fixed` its length, as far as the leasts of all the others
    /// leave room.
    fn give_fixed(&mut self, fixed: &[usize]) {
        let leasts: f32 = (0..self.nodes.len()).map(|i| self.given[i].map_or(self.nodes[i].least, taken)).sum();
        let mut over = (self.room - leasts - self.gaps.between()).max(0.0);
        for &i in fixed {
            if self.given[i].is_some() {
                continue;
            }
            let node = self.nodes[i];
            let more = held(node, self.wanted(i)) - node.least;
            // What it wants, to the bit, where there is room for it.
            let len = if more <= over { held(node, self.wanted(i)) } else { node.least + over };
            over = (over - more).max(0.0);
            self.given[i] = Some(Given::Takes(len));
        }
    }

    /// Each of `content` the length of its content, or where its siblings'
    /// doesn't leave that much, its share.
    fn give_content(&mut self, content: &[usize], rest: &[usize]) {
        let waiting = |i: &&usize| self.given[**i].is_none();
        let content: Vec<usize> = content.iter().filter(waiting).copied().collect();
        let rest: Vec<usize> = rest.iter().filter(waiting).copied().collect();
        for &i in &content {
            self.gaps.remove(i);
        }
        let mut left = self.left();
        let to_share = left;
        let mut leasts: f32 = content.iter().chain(&rest).map(|i| self.nodes[*i].least).sum();
        let mut contents: f32 = content.iter().chain(&rest).map(|i| self.content(*i)).sum();
        for i in content {
            let node = self.nodes[i];
            let share = if let Length::Content { share } = node.size { share } else { 0.0 };
            let gap = self.gaps.add(i);
            leasts -= node.least;
            let theirs = contents - self.content(i);
            let leaves = (to_share - theirs - gap).max(0.0).max(share * to_share);
            let wanted = held(node, self.content(i).min(leaves).min(to_share));
            let len = wanted.min((left - gap - leasts).max(node.least));
            contents = theirs + len;
            left = (left - gap - len).max(0.0);
            self.given[i] = Some(Given::Takes(len));
        }
    }

    fn share_the_rest(&mut self, rest: &[usize]) {
        let rest: Vec<usize> = rest.iter().filter(|i| self.given[**i].is_none()).copied().collect();
        let sharing: Vec<&Node> = rest.iter().map(|i| self.nodes[*i]).collect();
        for (i, len) in rest.iter().zip(rest::shared(&sharing, self.left())) {
            self.given[*i] = Some(Given::Takes(len));
        }
    }

    /// The length of the `i`th node's content, as far as it can have it.
    fn content(&self, i: usize) -> f32 {
        let content = if let Some(Ask::Content(len)) = self.asks[i] { len } else { 0.0 };
        held(self.nodes[i], content)
    }

    /// What the nodes given theirs so far leave.
    fn left(&self) -> f32 {
        let left = self.given.iter().flatten().fold(self.room, |left, given| left - taken(*given));
        (left - self.gaps.between()).max(0.0)
    }
}

/// How much of the parent's room `given` takes from the others.
fn taken(given: Given) -> f32 {
    if given.covers() { 0.0 } else { given.len() }
}
