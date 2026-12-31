//! The tree of blocks a layout is in a theme: each field it leaves out by its
//! node's type, and each length that is the theme's.

mod usual;

use super::{Along, Distance, Layout, Least, SwitcherAt, Written, WrittenDraws, WrittenFloat, WrittenHolds};
use crate::model::blocks::{
    Block, Draws, Float, Folded, Holds, LayoutPiece, Length, LookNumbers, Node, RAIL_CONTENT, Side, Sides, Stack,
    Switcher, WithoutRoom,
};
use usual::{Axis, Usual, usual};

/// How much of the gap beside a dragged side is the dragged node's, for its
/// handle; and the least a folded node keeps at each side of its icons.
const HANDLE: f32 = 4.0;

impl Layout {
    /// It in a theme whose numbers are `look`.
    pub fn tree(&self, look: &LookNumbers) -> Node {
        self.tree_with(look, None)
    }

    pub(crate) fn tree_with(&self, look: &LookNumbers, sizes: Option<&crate::model::blocks::NodeSizes>) -> Node {
        let mut lowering =
            Lowering { sizes, minima: Default::default(), look: *look, every_agent: !self.root.has(Block::Panes) };
        lowering.node(&self.root, &Among { axis: None, claim: 0, gap: 0.0, beside: Sides::default() })
    }
}

/// What a node is by those beside it.
struct Among {
    /// How its parent places it: none where it isn't one of a row or column.
    axis: Option<Axis>,
    claim: u16,
    gap: f32,
    /// What it has of the gaps beside it, where one is dragged.
    beside: Sides,
}

struct Lowering<'a> {
    sizes: Option<&'a crate::model::blocks::NodeSizes>,
    minima: std::collections::HashMap<(crate::model::blocks::NodeId, Axis), f32>,
    look: LookNumbers,
    /// A list of agents that doesn't say has every one.
    every_agent: bool,
}

impl Lowering<'_> {
    fn numbers(&self, node: &Written) -> &LookNumbers {
        self.sizes.and_then(|s| s.get(&node.id)).map_or(&self.look, |n| &n.numbers)
    }
    fn node(&mut self, written: &Written, among: &Among) -> Node {
        let inset = self.inset(written, &among.beside);
        let without_room = self.without_room(written, among.axis);
        let draws = self.draws(written);
        let folds = without_room == WithoutRoom::Fold
            || draws.head.contains(&LayoutPiece::Collapse)
            || written.along.folded.is_some()
            || written.narrow.iter().any(|narrow| narrow.folded.is_some());
        let folded = if folds { folded(among.axis, inset, &draws) } else { Folded::default() };
        let node = Node {
            folded,
            inset,
            without_room,
            draws,
            claim: among.claim,
            gap: among.gap,
            floats: written.floats.iter().map(|float| self.float(float)).collect(),
            hidden: written.hidden.unwrap_or_default(),
            starts_folded: written.along.folded == Some(true),
            narrow: written.narrow.clone(),
            ..Node::new(written.id.as_str(), self.holds(written))
        };
        self.along(node, written, among)
    }

    /// `node` as long as `written` says, and between what.
    fn along(&mut self, node: Node, written: &Written, among: &Among) -> Node {
        let Some(axis) = among.axis else { return node };
        let Along { size, least, most, .. } = &written.along;
        let usual = self.usual(written, axis, among.gap);
        // The margins besides those it says: a size leaves out the gap.
        let (start, end) = axis.ends(&node.inset);
        let gap = if written.along.edge.is_some() { 0.0 } else { sum(axis.ends(&among.beside)) };
        let whole = |least: Least| match least {
            Least::Whole(px) => px + gap,
            Least::Inside(px) => start + end + px,
        };
        let longer = |length: Length| match length {
            Length::Fixed(px) => Length::Fixed(px + gap),
            shared => shared,
        };
        let least = least.map_or(usual.least + gap, whole);
        let narrow =
            node.narrow.iter().map(|narrow| crate::model::blocks::Narrow { size: narrow.size.map(longer), ..*narrow });
        Node {
            size: longer(size.unwrap_or(usual.size)),
            size_gap: gap,
            least,
            most: most.map_or(f32::INFINITY, whole).max(least),
            narrow: narrow.collect(),
            ..node
        }
    }

    fn holds(&mut self, written: &Written) -> Holds {
        match &written.holds {
            WrittenHolds::Row(nodes) => Holds::Row(self.siblings(nodes, Axis::Across)),
            WrittenHolds::Column(nodes) => Holds::Column(self.siblings(nodes, Axis::Down)),
            WrittenHolds::Stack { nodes, first, switcher } => {
                let alone = Among { axis: None, claim: 0, gap: 0.0, beside: Sides::default() };
                Holds::Stack(Stack {
                    nodes: nodes.iter().map(|node| self.node(node, &alone)).collect(),
                    first: first.clone(),
                    switcher: match switcher {
                        SwitcherAt::Top => Switcher::Top(self.numbers(written).strip),
                        SwitcherAt::Bottom => Switcher::Bottom(self.numbers(written).strip),
                        SwitcherAt::Nowhere => Switcher::None,
                    },
                })
            }
            WrittenHolds::Block(block) => Holds::Block(*block),
        }
    }

    /// The nodes of a row or a column, the gap beside a side that is dragged
    /// shared between the two: the dragged one has its first few pixels.
    fn siblings(&mut self, nodes: &[Written], axis: Axis) -> Vec<Node> {
        let claims = claims(nodes);
        let mut among: Vec<Among> = claims
            .into_iter()
            .map(|claim| Among { axis: Some(axis), claim, gap: 0.0, beside: Sides::default() })
            .collect();
        for i in 1..nodes.len() {
            let gap = self.gap(&nodes[i]);
            let dragged_after = nodes[i - 1].along.edge.is_some_and(is_end);
            let dragged_before = nodes[i].along.edge.is_some_and(|edge| !is_end(edge));
            let (before, after) = match (dragged_after, dragged_before) {
                (true, _) => (HANDLE, gap - HANDLE),
                (false, true) => (gap - HANDLE, HANDLE),
                (false, false) => {
                    among[i].gap = gap;
                    continue;
                }
            };
            *axis.end(&mut among[i - 1].beside) += before;
            *axis.start(&mut among[i].beside) += after;
        }
        nodes.iter().zip(&among).map(|(node, among)| self.node(node, among)).collect()
    }

    fn float(&mut self, float: &WrittenFloat) -> Float {
        let alone = Among { axis: None, claim: 0, gap: 0.0, beside: Sides::default() };
        let WrittenFloat { at, from, width, height, .. } = *float;
        Float { node: self.node(&float.node, &alone), at, from, width, height }
    }

    fn px(&self, written: &Written, distance: Distance) -> f32 {
        match distance {
            Distance::Pixels(px) => px,
            Distance::Gap => self.numbers(written).gap,
            Distance::Inset => self.numbers(written).inset,
        }
    }

    /// The gap before `written`, which has a sibling there.
    fn gap(&self, written: &Written) -> f32 {
        self.px(written, written.along.gap.unwrap_or(Distance::Gap))
    }

    /// `written`'s margins, and what it has of the gaps `beside` it.
    fn inset(&self, written: &Written, beside: &Sides) -> Sides {
        let own = |distance: Option<Distance>| distance.map_or(0.0, |distance| self.px(written, distance));
        let padding = &written.padding;
        Sides {
            left: own(padding.left) + beside.left,
            top: own(padding.top) + beside.top,
            right: own(padding.right) + beside.right,
            bottom: own(padding.bottom) + beside.bottom,
        }
    }

    fn without_room(&self, written: &Written, axis: Option<Axis>) -> WithoutRoom {
        let usual = |axis| match written.block() {
            Some(block) => usual(block, axis, 0., self.numbers(written)).without_room,
            None if written.has_terminals() => WithoutRoom::Shrink,
            None => WithoutRoom::Fold,
        };
        written.along.without_room.unwrap_or_else(|| axis.map_or(WithoutRoom::Shrink, usual))
    }

    fn draws(&self, written: &Written) -> Draws {
        let WrittenDraws { card, head, pieces, drop_order, without_folders, every_agent, shows_chosen } =
            &written.draws;
        // Level with the panes of Yori's own layout, which are under a strip.
        let level = 2.0 * self.numbers(written).inset + self.numbers(written).strip;
        Draws {
            covers: self.sizes.and_then(|s| s.get(&written.id)).is_some_and(|n| n.covers),
            card: card.unwrap_or_else(|| is_a_card(written)),
            head_level: if head.as_ref().is_none_or(Vec::is_empty) { 0.0 } else { level },
            head: head.clone().unwrap_or_default(),
            pieces: pieces.clone(),
            drop_order: drop_order.clone(),
            edge: written.along.edge,
            without_folders: *without_folders,
            every_agent: written.block() == Some(Block::Agents) && every_agent.unwrap_or(self.every_agent),
            shows_chosen: *shows_chosen,
        }
    }

    /// What `written`, `gap` after its sibling, is along `axis` where it
    /// doesn't say.
    fn usual(&mut self, written: &Written, axis: Axis, gap: f32) -> Usual {
        match written.block() {
            Some(block) => usual(block, axis, gap, self.numbers(written)),
            None => Usual {
                size: Length::Rest(1.0),
                least: self.minimum(written, axis),
                without_room: self.without_room(written, Some(axis)),
            },
        }
    }

    fn minimum(&mut self, group: &Written, axis: Axis) -> f32 {
        let key = (group.id.clone(), axis);
        if let Some(&least) = self.minima.get(&key) {
            return least;
        }
        let least = self.needs(group, axis);
        self.minima.insert(key, least);
        least
    }

    /// How long a row, column or stack is along `axis` for what is in it: a
    /// node that folds is a strip then, and one that closes or covers another
    /// needs nothing.
    fn needs(&mut self, group: &Written, axis: Axis) -> f32 {
        #[cfg(test)]
        crate::model::counted::count(|costs| &mut costs.measured);
        let along = match &group.holds {
            WrittenHolds::Row(_) => Axis::Across,
            WrittenHolds::Column(_) => Axis::Down,
            WrittenHolds::Stack { .. } | WrittenHolds::Block(_) => axis.other(),
        };
        let nodes = group.nodes();
        let each = nodes.iter().enumerate().map(|(i, node)| {
            let gap = if along == axis && i > 0 { self.gap(node) } else { 0.0 };
            match self.without_room(node, Some(along)) {
                WithoutRoom::Close | WithoutRoom::Cover { .. } => 0.0,
                WithoutRoom::Fold if along == axis => gap + RAIL_CONTENT + 2.0 * HANDLE,
                WithoutRoom::Shrink | WithoutRoom::Fold => gap + self.needs_one(node, along == axis, axis),
            }
        });
        let inside = if along == axis { each.sum() } else { each.fold(0.0, f32::max) };
        inside + self.switcher(group, axis) + sum(axis.ends(&self.inset(group, &Sides::default())))
    }

    /// How long the row a stack is switched with is along `axis`.
    fn switcher(&self, group: &Written, axis: Axis) -> f32 {
        match group.holds {
            WrittenHolds::Stack { switcher: SwitcherAt::Top, .. } if axis == Axis::Down => self.numbers(group).strip,
            _ => 0.0,
        }
    }

    /// The least `node` is along `axis`, which is its parent's if `along`.
    fn needs_one(&mut self, node: &Written, along: bool, axis: Axis) -> f32 {
        match node.along.least.filter(|_| along) {
            Some(Least::Whole(px)) => px,
            Some(Least::Inside(px)) => px + sum(axis.ends(&self.inset(node, &Sides::default()))),
            None => self.usual(node, axis, 0.0).least,
        }
    }
}

/// `inset` as a strip has it, and how long the strip is along `axis`.
fn folded(axis: Option<Axis>, inset: Sides, draws: &Draws) -> Folded {
    let clear = Sides { left: inset.left.max(HANDLE), right: inset.right.max(HANDLE), ..inset };
    match axis {
        Some(Axis::Down) => {
            let clear = Sides { top: inset.top.max(HANDLE), bottom: inset.bottom.max(HANDLE), ..clear };
            Folded { size: clear.top + RAIL_CONTENT + clear.bottom, inset: clear }
        }
        // Its icons start where its rows do.
        Some(Axis::Across) | None => {
            let top = if draws.head.is_empty() { inset.top } else { draws.head_level };
            Folded { size: clear.left + RAIL_CONTENT + clear.right, inset: Sides { top, ..clear } }
        }
    }
}

/// Whether a row or column is a card where it doesn't say: one that has lists
/// and the account alone.
pub(super) fn is_a_card(written: &Written) -> bool {
    let is_listed = |node: &Written| {
        node.block().is_some_and(|block| block.is_list() || matches!(block, Block::Account | Block::Empty))
    };
    let draws_something = |node: &Written| node.block() != Some(Block::Empty);
    let nodes = written.nodes();
    let holds_siblings = matches!(written.holds, WrittenHolds::Row(_) | WrittenHolds::Column(_));
    holds_siblings && nodes.iter().all(is_listed) && nodes.iter().any(draws_something)
}

/// When each of `nodes` takes its room: those with a priority first, the
/// highest first, and then by how near each is to the middle of them, as near
/// the earlier.
fn claims(nodes: &[Written]) -> Vec<u16> {
    let holds = |block: &Block| nodes.iter().any(|node| node.has(*block));
    let most_wanted = [Block::Panes, Block::Terminal].into_iter().find(holds);
    let middle = |i: usize| {
        let is_rest = |node: &Written| matches!(node.along.size, Some(Length::Rest(_)));
        let unsaid = |node: &Written| node.along.size.is_none() && takes_the_rest(node);
        match most_wanted {
            Some(block) => nodes[i].has(block),
            None => is_rest(&nodes[i]) || unsaid(&nodes[i]),
        }
    };
    let mut middles: Vec<usize> = (0..nodes.len()).filter(|i| middle(*i)).collect();
    if middles.is_empty() {
        middles.push(0);
    }
    let from_middle = |i: usize| middles.iter().map(|middle| middle.abs_diff(i)).min().unwrap_or(0);
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| {
        let priority = nodes[i].along.priority;
        (priority.is_none(), std::cmp::Reverse(priority), from_middle(i), i)
    });
    let mut claims = vec![0; nodes.len()];
    for (claim, i) in order.into_iter().enumerate() {
        claims[i] = u16::try_from(claim).unwrap_or(u16::MAX);
    }
    claims
}

/// Whether a node that doesn't say takes what its siblings leave: in a column
/// or a row, whichever makes no difference to who is in the middle.
fn takes_the_rest(node: &Written) -> bool {
    match node.block() {
        None => true,
        Some(block) => block.shows_terminals() || matches!(block, Block::Empty | Block::Machines | Block::Files),
    }
}

fn is_end(side: Side) -> bool {
    matches!(side, Side::Right | Side::Bottom)
}

fn sum((start, end): (f32, f32)) -> f32 {
    start + end
}
