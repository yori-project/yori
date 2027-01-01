//! Sharing what is left by weight between nodes held to their leasts and
//! their mosts.

use super::super::super::{Length, Node};

/// How long each of `nodes` is, sharing `left`. Too little for their leasts
/// goes to them in the order they stand here; more than their mosts isn't
/// given.
pub(super) fn shared(nodes: &[&Node], left: f32) -> Vec<f32> {
    let leasts: f32 = nodes.iter().map(|node| node.least).sum();
    if leasts > left {
        let mut left = left;
        let least_or_left = |node: &&Node| {
            let len = node.least.min(left);
            left -= len;
            len
        };
        return nodes.iter().map(least_or_left).collect();
    }
    let share = share_of_one(nodes, f64::from(left));
    let of = |node: &&Node| super::held(node, (share * weight(node)).min(f64::from(left)) as f32);
    nodes.iter().map(of).collect()
}

fn weight(node: &Node) -> f64 {
    if let Length::Rest(weight) = node.size { f64::from(weight) } else { 0.0 }
}

/// What a weight of 1 is given for all of `left` to be: nodes under their
/// least there have it, and so do those over their most. As the share grows
/// from nothing, each node stops being held to its least at one share and is
/// held to its most from another: one walk over those finds where the
/// lengths add up to `left`.
fn share_of_one(nodes: &[&Node], left: f64) -> f64 {
    let mut turns: Vec<(f64, Turn)> = Vec::with_capacity(2 * nodes.len());
    for node in nodes {
        let (weight, least) = (weight(node), f64::from(node.least));
        turns.push((least / weight, Turn { held: -least, weight }));
        if node.most.is_finite() {
            let most = f64::from(node.most).max(least);
            turns.push((most / weight, Turn { held: most, weight: -weight }));
        }
    }
    turns.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    let mut held: f64 = nodes.iter().map(|node| f64::from(node.least)).sum();
    let mut growing = Growing::default();
    for (at, turn) in turns {
        if growing.nodes > 0 && held + at * growing.weight >= left {
            break;
        }
        held += turn.held;
        growing.take(turn);
    }
    if growing.nodes > 0 { ((left - held) / growing.weight).max(0.0) } else { f64::MAX }
}

/// What changes at one share: a node starts to grow with it, or stops.
struct Turn {
    /// What more is held whatever the share.
    held: f64,
    /// The weight that grows from there: less than nothing where one stops.
    weight: f64,
}

/// The nodes that grow with the share.
#[derive(Default)]
struct Growing {
    nodes: usize,
    weight: f64,
}

impl Growing {
    fn take(&mut self, turn: Turn) {
        self.weight += turn.weight;
        self.nodes = if turn.weight > 0.0 { self.nodes + 1 } else { self.nodes - 1 };
    }
}
