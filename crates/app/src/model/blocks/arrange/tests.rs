//! Any tree a file may hold: placed at once, and as [`super::old_lengths`]
//! placed those it could.

use super::super::*;
use super::{lengths, old_lengths};
use crate::model::layout::Rect;
use std::time::{Duration, Instant};

/// The same numbers at every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as u32) % most
    }

    fn length(&mut self, most: u32) -> f32 {
        self.below(most) as f32
    }

    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

/// Siblings that both can place alike: any that share the rest, one as long
/// as its content, and of the fixed only the last to claim room gives way.
fn siblings(dice: &mut Dice) -> Vec<Node> {
    let count = 1 + dice.below(60);
    let content = dice.below(count);
    let gives_way = dice.below(count);
    let mut nodes = Vec::new();
    for i in 0..count {
        let fixed = dice.length(120);
        let mut node = Node::new(&format!("n{i}"), Holds::Block(Block::Empty));
        (node.size, node.least, node.most) = match dice.below(3) {
            _ if i == content => (Length::Content { share: 0.4 }, 0.0, f32::INFINITY),
            0 => (Length::Fixed(fixed), fixed, fixed),
            _ => (Length::Rest(1.0 + dice.length(5)), dice.length(30), 30.0 + dice.length(300)),
        };
        if i == gives_way && i != content {
            let folded = Folded { size: 8.0, inset: Sides::default() };
            let without_room = [WithoutRoom::Shrink, WithoutRoom::Fold, WithoutRoom::Close][dice.below(3) as usize];
            let (size, least) = (Length::Fixed(120.0), 60.0);
            node = Node { size, least, most: 200.0, without_room, folded, claim: 1, ..node };
        }
        node.gap = if dice.one_in(3) { 0.0 } else { 12.0 };
        nodes.push(node);
    }
    // Which of several has no gap is told apart only where they differ.
    let gap = nodes[0].gap;
    nodes.iter_mut().for_each(|node| node.gap = gap);
    nodes
}

#[test]
fn siblings_are_given_what_they_were_by_the_solver_before() {
    let mut dice = Dice(7);
    for round in 0..3000 {
        let nodes = siblings(&mut dice);
        let refs: Vec<&Node> = nodes.iter().collect();
        let room = dice.length(6000);
        let asks = nodes.iter().fold(Asks::default(), |asks, node| match node.size {
            Length::Fixed(_) => asks,
            _ => asks.with(node.id.clone(), Ask::Content(dice.length(500))),
        });
        let (new, old) = (lengths::lengths(&refs, room, &asks), old_lengths::lengths(&refs, room, &asks));
        for (i, (new, old)) in new.iter().zip(&old).enumerate() {
            let alike = std::mem::discriminant(new) == std::mem::discriminant(old);
            assert!(
                alike && (new.len() - old.len()).abs() < 0.01,
                "{round}, {i} of {nodes:#?} in {room}: {new:?} was {old:?}"
            );
        }
    }
}

/// The lengths of `tree`'s own rows and columns, by both, to the bit.
fn assert_same_to_the_bit(node: &Node, room: f32, asks: &Asks) {
    let asking: Vec<&Node> = node.nodes().iter().filter(|n| asks.of(&n.id) != Some(Ask::Closed)).collect();
    let (new, old) = (lengths::lengths(&asking, room, asks), old_lengths::lengths(&asking, room, asks));
    assert_eq!(new, old, "{:?} in {room}, {asks:?}", node.id);
}

#[test]
fn yoris_own_tree_is_as_it_was_to_the_bit() {
    let closed = |open: &[&str]| {
        let shut = [CHAT, SHELLS, EXTENSION].into_iter().filter(|id| !open.contains(id));
        shut.fold(Asks::default(), |asks, id| asks.with(id, Ask::Closed))
    };
    let sidebars = [Ask::Usual, Ask::Folded, Ask::Chosen(333.5), Ask::Held(400.0)];
    let beside = [closed(&[]), closed(&[CHAT]), closed(&[CHAT, EXTENSION]), closed(&[SHELLS, EXTENSION])];
    let expanded = closed(&[CHAT, EXTENSION]).with(CHAT, Ask::Expanded);
    let insets = [0.0, 3.0, 4.0, 10.0, 17.0, 24.0];
    for look in
        insets.into_iter().flat_map(|inset| [0.0, 1.0, 10.0, 32.0].map(|gap| LookNumbers { inset, gap, strip: 36.0 }))
    {
        let tree = yori(&look);
        let [sidebar, main] = tree.nodes() else { panic!("two columns") };
        for width in (0..2600).step_by(7).map(|width| width as f32 + 0.5) {
            for ask in sidebars {
                assert_same_to_the_bit(&tree, width, &Asks::default().with(SIDEBAR, ask));
            }
            beside.iter().chain([&expanded]).for_each(|asks| assert_same_to_the_bit(&main.nodes()[1], width, asks));
            let lists = Asks::default().with(MACHINES, Ask::Content(900.0)).with(AGENTS, Ask::Content(431.0));
            assert_same_to_the_bit(sidebar, width, &lists);
            assert_same_to_the_bit(sidebar, width, &lists.with(AGENTS, Ask::Closed));
        }
    }
}

/// A tree as the reader could give it, `depth` more levels deep.
fn any_tree(dice: &mut Dice, depth: u32, count: &mut u32) -> Node {
    *count += 1;
    let id = format!("n{count}");
    let nodes = |dice: &mut Dice, count: &mut u32| -> Vec<Node> {
        (0..1 + dice.below(4)).map(|_| any_tree(dice, depth - 1, count)).collect()
    };
    let holds = match dice.below(5) {
        _ if depth == 0 => Holds::Block(Block::Empty),
        0 | 1 => Holds::Row(nodes(dice, count)),
        2 | 3 => Holds::Column(nodes(dice, count)),
        _ => Holds::Stack(Stack { nodes: nodes(dice, count), first: None, switcher: Switcher::Top(36.0) }),
    };
    let size = match dice.below(3) {
        0 => Length::Fixed(dice.length(400)),
        1 => Length::Content { share: 0.3 },
        _ => Length::Rest(0.5 + dice.length(9)),
    };
    let without_room =
        [WithoutRoom::Shrink, WithoutRoom::Fold, WithoutRoom::Close, WithoutRoom::Cover { under: dice.length(900) }]
            [dice.below(4) as usize];
    let side = |dice: &mut Dice| dice.length(20) - 4.0;
    let inset = Sides { left: side(dice), top: side(dice), right: side(dice), bottom: side(dice) };
    let least = dice.length(200);
    let folded = Folded { size: 44.0, inset };
    let mut floats = Vec::new();
    if depth > 0 && dice.one_in(6) {
        let node = any_tree(dice, depth - 1, count);
        let near = |dice: &mut Dice| [Near::Start, Near::Middle, Near::End][dice.below(3) as usize];
        let at = (near(dice), near(dice));
        let (width, height) = (Extent::Fixed(dice.length(900)), Extent::Share(0.5));
        floats.push(Float { node, at, from: (dice.length(50), dice.length(50)), width, height });
    }
    let (most, claim, gap) = (least + dice.length(500), dice.below(9) as u16, dice.length(16));
    Node { size, least, most, without_room, folded, claim, gap, inset, floats, ..Node::new(&id, holds) }
}

fn within(inner: Rect, outer: Rect) -> bool {
    const HAIR: f32 = 0.02;
    inner.x >= outer.x - HAIR
        && inner.y >= outer.y - HAIR
        && inner.right() <= outer.right() + HAIR
        && inner.bottom() <= outer.bottom() + HAIR
}

#[test]
fn any_tree_in_any_window_has_finite_places_inside_what_holds_them() {
    let mut dice = Dice(41);
    for round in 0..1500 {
        let mut count = 0;
        let tree = any_tree(&mut dice, 5, &mut count);
        let asks = (1..=count)
            .fold(Asks::default(), |asks, n| asks.with(format!("n{n}").as_str(), Ask::Content(dice.length(700))));
        let size = if round % 9 == 0 { (1.0, 1.0) } else { (1.0 + dice.length(2600), 1.0 + dice.length(1500)) };
        let places = arrange(&tree, size, &asks);
        for place in &places.drawn {
            let Some(Spot { slot, content }) = place.spot else { continue };
            for length in [slot.x, slot.y, slot.w, slot.h, content.x, content.y, content.w, content.h] {
                assert!(length.is_finite(), "{round}: {place:?}");
            }
            let sides = [slot.w, slot.h, content.w, content.h];
            assert!(sides.iter().all(|side| *side >= 0.0), "{round}: {place:?}");
            let Some(parent) = place.parent.map(|at| &places.drawn[at]) else { continue };
            // A float is held in the content; so is what a stack shows.
            let outer = parent.spot.expect("nothing is placed in what has no place");
            assert!(within(slot, outer.slot) || within(slot, outer.content), "{round}: {place:?} in {parent:?}");
        }
    }
}

/// `count` siblings of `size` in one row.
fn wide(count: usize, size: Length) -> Node {
    let node = |i: usize| Node {
        size,
        least: 1.0 + (i % 7) as f32,
        most: 90.0 + (i % 11) as f32,
        without_room: if i.is_multiple_of(2) { WithoutRoom::Close } else { WithoutRoom::Shrink },
        claim: (i % 100) as u16,
        gap: 1.0,
        ..Node::new(&format!("n{i}"), Holds::Block(Block::Empty))
    };
    Node::new("row", Holds::Row((0..count).map(node).collect()))
}

/// How long the worst trees a file can hold take, the slowest of them.
fn worst() -> (&'static str, Duration) {
    let deep =
        (0..31).fold(wide(900, Length::Rest(1.0)), |inner, i| Node::new(&format!("c{i}"), Holds::Column(vec![inner])));
    let trees = [
        ("fixed", wide(1000, Length::Fixed(20.0))),
        ("content", wide(1000, Length::Content { share: 0.4 })),
        ("rest", wide(1000, Length::Rest(1.0))),
        ("deep", deep),
    ];
    let took = |(name, tree): (&'static str, Node)| {
        let content = |asks: Asks, i: usize| asks.with(format!("n{i}").as_str(), Ask::Content((i % 50) as f32));
        let asks = (0..1000).fold(Asks::default(), content);
        let start = Instant::now();
        for width in [1.0, 900.0, 9000.0] {
            assert!(!arrange(&tree, (width, 900.0), &asks).drawn.is_empty());
        }
        (name, start.elapsed() / 3)
    };
    trees.into_iter().map(took).max_by_key(|(_, took)| *took).unwrap()
}

#[test]
fn the_worst_tree_a_file_can_hold_is_placed_at_once() {
    let (name, took) = worst();
    println!("the worst tree, {name}: {took:?}");
    // Unoptimised, on a busy machine: what was cubic took minutes.
    assert!(took < Duration::from_millis(250), "{name} took {took:?}");
}
