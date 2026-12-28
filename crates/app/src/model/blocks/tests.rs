use super::*;
use crate::model::layout::Rect;

const A: NodeId = NodeId("a");
const B: NodeId = NodeId("b");
const REST: NodeId = NodeId("rest");

/// A block `id` of `size`, its least `least`.
fn block(id: NodeId, size: Length, least: f32) -> Node {
    Node {
        id,
        holds: Holds::Block(Block::Panes),
        size,
        least,
        most: f32::INFINITY,
        without_room: WithoutRoom::Shrink,
        claim: 0,
        gap: 0.0,
        inset: Sides::default(),
    }
}

fn row(nodes: Vec<Node>) -> Node {
    Node { holds: Holds::Row(nodes), ..block(NodeId("row"), Length::Rest(1.0), 0.0) }
}

/// Where `id` starts and how long it is in `tree`, a row `width` wide.
fn across(tree: &Node, width: f32, asks: &Asks, id: NodeId) -> Option<(f32, f32)> {
    let places = arrange(tree, (width, 100.0), asks);
    places.spot(id).map(|spot| (spot.content.x, spot.content.w))
}

/// `a` of `Fixed(100)`, at least 60 and at most 150, before a rest of at
/// least 200, with `without_room`.
fn fixed_beside_rest(without_room: WithoutRoom) -> Node {
    let a = Node { most: 150.0, without_room, ..block(A, Length::Fixed(100.0), 60.0) };
    row(vec![a, Node { gap: 10.0, ..block(REST, Length::Rest(1.0), 200.0) }])
}

#[test]
fn a_fixed_node_is_its_length_and_gives_way_to_its_siblings_least_down_to_its_own() {
    let tree = fixed_beside_rest(WithoutRoom::Shrink);
    let at = |width| across(&tree, width, &Asks::default(), A).unwrap().1;
    assert_eq!(at(1000.0), 100.0);
    assert_eq!(at(310.0), 100.0, "100 + 10 + 200");
    assert_eq!(at(290.0), 80.0, "what the rest's least leaves");
    assert_eq!(at(270.0), 60.0);
    assert_eq!(at(200.0), 60.0, "never under its least");
}

#[test]
fn the_length_asked_for_is_held_between_a_nodes_least_and_most() {
    let tree = fixed_beside_rest(WithoutRoom::Shrink);
    let at = |len| across(&tree, 1000.0, &Asks::default().with(A, Ask::Chosen(len)), A).unwrap().1;
    assert_eq!((at(10.0), at(120.0), at(400.0)), (60.0, 120.0, 150.0));
    let expanded = Asks::default().with(A, Ask::Expanded);
    assert_eq!(across(&tree, 340.0, &expanded, A).unwrap().1, 130.0, "all but the rest's least and the gap");
}

#[test]
fn without_room_a_node_folds_closes_or_covers_as_its_tree_says() {
    let folded = Folded { size: 20.0, inset: Sides { left: 5.0, ..Sides::default() } };
    let tree = fixed_beside_rest(WithoutRoom::Fold(folded));
    let places = arrange(&tree, (269.0, 100.0), &Asks::default());
    assert!(places.get(A).unwrap().folded);
    assert_eq!(places.spot(A).unwrap().content, Rect::new(5.0, 0.0, 15.0, 100.0));
    assert_eq!(places.spot(REST).unwrap().content.x, 30.0);
    let held = Asks::default().with(A, Ask::Held(100.0));
    assert_eq!(across(&tree, 269.0, &held, A), Some((0.0, 60.0)), "held open at its least");
    let chosen = Asks::default().with(A, Ask::Folded);
    assert!(arrange(&tree, (1000.0, 100.0), &chosen).get(A).unwrap().folded, "folded with room for it");

    let tree = fixed_beside_rest(WithoutRoom::Close);
    let places = arrange(&tree, (269.0, 100.0), &Asks::default());
    assert_eq!((places.get(A), places.closed.as_slice()), (None, [A].as_slice()));
    assert_eq!(places.spot(REST).unwrap().content.w, 269.0, "its room and its gap go to the rest");

    let tree = fixed_beside_rest(WithoutRoom::Cover { under: 500.0 });
    let places = arrange(&tree, (499.0, 100.0), &Asks::default());
    assert_eq!(places.spot(A).unwrap().slot, Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(places.spot(REST).unwrap().slot, Rect::new(0.0, 0.0, 499.0, 100.0), "its neighbour keeps its room");
    assert_eq!(across(&tree, 500.0, &Asks::default(), REST), Some((110.0, 390.0)), "beside it from there");
}

#[test]
fn nodes_claim_their_room_in_the_order_the_tree_states_not_the_one_they_stand_in() {
    let closing =
        |id, claim| Node { claim, without_room: WithoutRoom::Close, ..block(id, Length::Fixed(100.0), 100.0) };
    let closed = |a, b| {
        let tree = row(vec![block(REST, Length::Rest(1.0), 200.0), closing(A, a), closing(B, b)]);
        arrange(&tree, (350.0, 100.0), &Asks::default()).closed
    };
    assert_eq!((closed(0, 1), closed(1, 0)), (vec![B], vec![A]));
}

#[test]
fn nodes_share_what_is_left_by_weight() {
    let tree = row(vec![block(A, Length::Rest(1.0), 0.0), block(B, Length::Rest(3.0), 0.0)]);
    let at = |id| across(&tree, 400.0, &Asks::default(), id);
    assert_eq!((at(A), at(B)), (Some((0.0, 100.0)), Some((100.0, 300.0))));
}

#[test]
fn a_node_as_long_as_its_content_keeps_a_share_where_its_siblings_content_leaves_less() {
    let tree = row(vec![
        block(REST, Length::Rest(1.0), 0.0),
        Node { gap: 12.0, ..block(A, Length::Content { share: 0.4 }, 0.0) },
    ]);
    let at = |theirs: f32, its: f32| {
        let asks = Asks::default().with(REST, Ask::Content(theirs)).with(A, Ask::Content(its));
        let mut places = arrange(&tree, (500.0, 100.0), &asks);
        assert_eq!(places.drawn.len(), 1, "not before its content is known");
        arrange_inside(&mut places, &tree, NodeId("row"), &asks);
        let [rest, a] = [REST, A].map(|id| places.spot(id).unwrap().content);
        assert_eq!((rest.w + 12.0, a.right()), (a.x, 500.0));
        a.w
    };
    assert_eq!(at(100.0, 80.0), 80.0, "all of it");
    assert_eq!(at(200.0, 400.0), 288.0, "what its siblings leave");
    assert_eq!(at(1000.0, 400.0), 200.0, "its share");
    assert_eq!(at(1000.0, 150.0), 150.0, "no more than its content");
}

/// Each size of a node, as long as 100 of a row 300 wide leaves it: beside
/// `REST`, which fills the row, or sharing it with one of twice its weight.
fn of_each_size() -> [(&'static str, Length); 3] {
    [("fixed", Length::Fixed(100.0)), ("content", Length::Content { share: 0.0 }), ("rest", Length::Rest(1.0))]
}

/// `node` beside `REST` of weight 2 and of at least `keeps`, in a row
/// `width` wide, its content 100 long.
fn beside_rest(node: Node, keeps: f32, width: f32, ask: Option<Ask>) -> Places {
    let id = node.id;
    let tree = row(vec![node, block(REST, Length::Rest(2.0), keeps)]);
    let asks = Asks::default().with(id, ask.unwrap_or(Ask::Content(100.0)));
    let mut places = arrange(&tree, (width, 100.0), &asks);
    if places.drawn.len() == 1 {
        arrange_inside(&mut places, &tree, NodeId("row"), &asks);
    }
    places
}

fn widths(places: &Places) -> [Option<f32>; 2] {
    [A, REST].map(|id| places.spot(id).map(|spot| spot.content.w))
}

#[test]
fn a_node_of_any_size_is_held_between_its_least_and_its_most_and_its_siblings_get_the_rest() {
    for (what, size) in of_each_size() {
        let at = |least, most| {
            let node = Node { most, ..block(A, size, least) };
            widths(&beside_rest(node, 0.0, 300.0, None))
        };
        assert_eq!(at(0.0, f32::INFINITY), [Some(100.0), Some(200.0)], "{what}: neither");
        assert_eq!(at(140.0, f32::INFINITY), [Some(140.0), Some(160.0)], "{what}: its least");
        assert_eq!(at(0.0, 60.0), [Some(60.0), Some(240.0)], "{what}: its most");
    }
}

#[test]
fn a_node_of_any_size_without_room_for_its_least_does_as_its_tree_says() {
    let folded = Folded { size: 20.0, inset: Sides::default() };
    for (what, size) in of_each_size() {
        let at = |without_room, width| {
            let node = Node { without_room, ..block(A, size, 100.0) };
            beside_rest(node, 200.0, width, None)
        };
        for without_room in [WithoutRoom::Fold(folded), WithoutRoom::Close] {
            assert_eq!(widths(&at(without_room, 300.0)), [Some(100.0), Some(200.0)], "{what}: just room");
        }
        let places = at(WithoutRoom::Fold(folded), 299.0);
        assert!(places.get(A).unwrap().folded, "{what}");
        assert_eq!(widths(&places), [Some(20.0), Some(279.0)], "{what}: folded");
        let places = at(WithoutRoom::Close, 299.0);
        assert_eq!((widths(&places), places.closed), ([None, Some(299.0)], vec![A]), "{what}: closed");
        let places = at(WithoutRoom::Cover { under: 300.0 }, 299.0);
        assert_eq!(widths(&places)[1], Some(299.0), "{what}: covered, its neighbour keeps its room");
        let shrunk = widths(&at(WithoutRoom::Shrink, 299.0));
        assert_eq!(shrunk, [Some(100.0), Some(199.0)], "{what}: its least all the same");
    }
}

#[test]
fn a_node_of_any_size_folds_when_asked_to() {
    let folded = Folded { size: 20.0, inset: Sides::default() };
    for (what, size) in of_each_size() {
        let node = Node { without_room: WithoutRoom::Fold(folded), ..block(A, size, 0.0) };
        let places = beside_rest(node, 0.0, 300.0, Some(Ask::Folded));
        assert!(places.get(A).unwrap().folded, "{what}");
        assert_eq!(widths(&places), [Some(20.0), Some(280.0)], "{what}");
    }
}

#[test]
fn nodes_that_share_the_rest_share_again_what_one_held_to_its_most_leaves() {
    let rest = |id, weight, least, most| Node { most, ..block(id, Length::Rest(weight), least) };
    let tree =
        row(vec![rest(A, 1.0, 0.0, 50.0), rest(B, 1.0, 130.0, f32::INFINITY), rest(REST, 2.0, 0.0, f32::INFINITY)]);
    let at = |id, width| across(&tree, width, &Asks::default(), id).unwrap().1;
    assert_eq!([A, B, REST].map(|id| at(id, 400.0)), [50.0, 130.0, 220.0]);
    assert_eq!([A, B, REST].map(|id| at(id, 1000.0)).iter().sum::<f32>(), 1000.0);
}

#[test]
fn nodes_that_share_too_little_for_their_leasts_take_theirs_in_the_order_they_claim_it() {
    let rest = |id, claim| Node { claim, ..block(id, Length::Rest(1.0), 200.0) };
    let tree = row(vec![rest(A, 1), rest(B, 0)]);
    let at = |id| across(&tree, 300.0, &Asks::default(), id).unwrap().1;
    assert_eq!((at(A), at(B)), (100.0, 200.0), "and never run out of the row");
}

/// What a window's nodes ask for, by name; `rows` for how high its lists are.
fn yoris_asks() -> Vec<(&'static str, Asks)> {
    let closed = || [CHAT, SHELLS, EXTENSION].into_iter().fold(Asks::default(), |asks, id| asks.with(id, Ask::Closed));
    let open = |ids: &[NodeId]| {
        let shut = [CHAT, SHELLS, EXTENSION].into_iter().filter(|id| !ids.contains(id));
        shut.fold(Asks::default(), |asks, id| asks.with(id, Ask::Closed))
    };
    vec![
        ("alone", closed()),
        ("folded", closed().with(SIDEBAR, Ask::Folded)),
        ("widest", closed().with(SIDEBAR, Ask::Chosen(400.0))),
        ("held", closed().with(SIDEBAR, Ask::Held(300.0))),
        ("chat", open(&[CHAT])),
        ("expanded", open(&[CHAT]).with(CHAT, Ask::Expanded)),
        ("shells", open(&[SHELLS])),
        ("extension", open(&[EXTENSION])),
        ("chat and extension", open(&[CHAT, EXTENSION])),
    ]
}

/// A window of `size`, its sidebar's rows from [`ROWS_TOP`] down: how high
/// its machines, its agents and the note over the account are.
#[derive(Debug, Clone, Copy)]
struct Shown {
    size: (f32, f32),
    machines: f32,
    agents: f32,
    note: f32,
}

const ROWS_TOP: f32 = 100.0;

/// Places of `tree` in the window `shown`.
fn filled(tree: &Node, asks: &Asks, shown: &Shown) -> Places {
    let mut places = arrange(tree, shown.size, asks);
    let agents = if shown.agents > 0.0 { Ask::Content(shown.agents) } else { Ask::Closed };
    let inside = Asks::default()
        .with(MACHINES, Ask::Content(shown.machines))
        .with(AGENTS, agents)
        .keeping(SIDEBAR, OwnParts { top: ROWS_TOP, over_last: shown.note });
    arrange_inside(&mut places, tree, SIDEBAR, &inside);
    places
}

/// The blocks whose slots `(x, y)` is in, but for `except`.
fn blocks_at(places: &Places, (x, y): (f32, f32), except: Option<NodeId>) -> Vec<NodeId> {
    let blocks = places.drawn.iter().filter(|p| p.block.is_some() && Some(p.id) != except);
    blocks.filter(|p| p.spot.is_some_and(|s| s.slot.contains(x, y))).map(|p| p.id).collect()
}

/// Every point of the window `shown` is in one block's slot, but for the one
/// that covers the panes, or in one of the sidebar's own parts or its rail.
fn assert_tiles(what: &str, places: &Places, shown: &Shown) {
    let (width, height) = shown.size;
    let sidebar = places.get(SIDEBAR).unwrap();
    let foot = height - 76.0;
    let own = |y: f32| sidebar.folded || y < ROWS_TOP || (foot - shown.note..foot).contains(&y);
    let covers = |it: &Spot| it.slot.x < places.spot(PANES).unwrap().slot.right();
    let covering = places.spot(EXTENSION).filter(covers).map(|_| EXTENSION);
    let across = (0..width as usize).step_by(9);
    for (x, y) in across.flat_map(|x| (0..height as usize).step_by(9).map(move |y| (x as f32 + 0.5, y as f32 + 0.5))) {
        let expected = usize::from(!(sidebar.spot.unwrap().slot.contains(x, y) && own(y)));
        let blocks = blocks_at(places, (x, y), covering);
        assert_eq!(blocks.len(), expected, "{what}, {shown:?}: {x}, {y} is in {blocks:?}");
    }
}

/// No slot or content of `places` is less than nothing, and no slot runs out
/// of the window `shown`, but for the sidebar's and what is in it where it is
/// held open in a window narrower than its least.
fn assert_in_the_window(what: &str, places: &Places, shown: &Shown) {
    let (width, height) = shown.size;
    let column = [SIDEBAR, MACHINES, AGENTS, NodeId("account")];
    let runs_out = |id| what == "held" && width < SIDEBAR_MIN && column.contains(&id);
    for (id, Spot { slot, content }) in places.drawn.iter().filter_map(|p| Some((p.id, p.spot?))) {
        let least = [slot.w, slot.h, content.w, content.h].into_iter().fold(f32::INFINITY, f32::min);
        assert!(least >= 0.0, "{what}, {shown:?}: {id:?} is at {slot:?}, its content at {content:?}");
        let sides = [slot.x, slot.y, width - slot.right(), height - slot.bottom()];
        let inside = sides.iter().all(|side| *side >= 0.0);
        assert!(inside || runs_out(id), "{what}, {shown:?}: {id:?} runs out of the window: {slot:?}");
    }
}

/// A window `width` wide with room for all it lists.
fn some_listed(width: f32) -> Shown {
    Shown { size: (width, 900.0), machines: 300.0, agents: 200.0, note: 0.0 }
}

/// Windows from nothing to far wider than a screen, with much, some and nothing listed.
fn windows() -> Vec<Shown> {
    let widths = [0.0, 1.0, 9.0, 90.0, 120.0, 199.0, 260.0, 500.0, 607.5, 700.0, 955.0, 1100.0, 1440.0, 2560.0];
    let of_width = |width: f32| {
        [
            Shown { size: (width, 1.0), machines: 0.0, agents: 0.0, note: 0.0 },
            Shown { size: (width, 300.0), machines: 900.0, agents: 900.0, note: 80.0 },
            some_listed(width),
            Shown { size: (width, 700.0), machines: 300.0, agents: 0.0, note: 46.0 },
        ]
    };
    widths.into_iter().flat_map(of_width).collect()
}

#[test]
fn slots_tile_every_window_and_nothing_is_ever_less_than_nothing() {
    let look = LookNumbers::default();
    let trees = [yori(&look), mirrored(&look), yori(&LookNumbers { inset: 17.0, gap: 5.0, strip: 36.0 })];
    let windows = windows();
    let cases = trees.iter().flat_map(|tree| yoris_asks().into_iter().map(move |(what, asks)| (tree, what, asks)));
    for (tree, what, asks) in cases {
        for shown in &windows {
            let places = filled(tree, &asks, shown);
            assert_in_the_window(what, &places, shown);
            // The sidebar's own parts alone are more than the lowest is high.
            if shown.size.1 >= 300.0 {
                assert_tiles(what, &places, shown);
            }
        }
    }
}

#[test]
fn a_folded_columns_nodes_have_no_place_and_say_so() {
    let tree = yori(&LookNumbers::default());
    let places = filled(&tree, &yoris_asks()[1].1, &some_listed(1440.0));
    let inside: Vec<_> = places.drawn.iter().skip(2).take(3).map(|p| (p.kind, p.spot, p.folded)).collect();
    assert_eq!(inside, [("machines", None, true), ("agents", None, true), ("account", None, true)]);
}

#[test]
fn yoris_blocks_are_where_the_shipped_look_puts_them() {
    let tree = yori(&LookNumbers::default());
    let asks = yoris_asks();
    let places = |what: &str, width: f32| {
        let asks = &asks.iter().find(|(name, _)| *name == what).unwrap().1;
        filled(&tree, asks, &some_listed(width))
    };
    let content = |places: &Places, id| places.spot(id).map(|spot| spot.content);
    let alone = places("alone", 1440.0);
    assert_eq!(content(&alone, SIDEBAR), Some(Rect::new(10.0, 10.0, 246.0, 880.0)));
    assert_eq!(content(&alone, TABS), Some(Rect::new(266.0, 10.0, 1164.0, 36.0)));
    assert_eq!(content(&alone, PANES), Some(Rect::new(266.0, 56.0, 1164.0, 834.0)));
    assert_eq!(alone.spot(AGENTS).unwrap().slot, Rect::new(0.0, 624.0, 260.0, 200.0), "over the account's 76 px");
    let rail = places("folded", 1440.0);
    assert_eq!(content(&rail, SIDEBAR), Some(Rect::new(10.0, 56.0, 36.0, 834.0)));
    assert_eq!(content(&rail, PANES).unwrap().x, 56.0);
    let chat = places("chat", 1440.0);
    assert_eq!(content(&chat, CHAT), Some(Rect::new(1070.0, 56.0, 360.0, 834.0)));
    assert_eq!(content(&chat, PANES).unwrap().w, 1164.0 - 370.0);
    assert_eq!(content(&places("expanded", 1440.0), PANES).unwrap().w, 360.0);
    // 684 px of content is the least the extension stands beside panes in.
    let beside = places("extension", 684.0 + 276.0);
    assert_eq!((content(&beside, PANES).unwrap().w, beside.spot(EXTENSION).unwrap().slot.y), (290.0, 56.0));
    assert_eq!(content(&places("extension", 683.0 + 276.0), PANES).unwrap().w, 683.0, "it covers them");
}

#[test]
fn the_sidebar_claims_its_room_first_and_an_extension_before_the_chat() {
    let tree = yori(&LookNumbers::default());
    let asks = yoris_asks();
    let places = |what: &str, width: f32| {
        arrange(&tree, (width, 900.0), &asks.iter().find(|(name, _)| *name == what).unwrap().1)
    };
    // 392 px and the margins are the panes' whether or not the chat is open.
    for what in ["widest", "chat"] {
        assert_eq!(places(what, 640.0).spot(SIDEBAR).unwrap().slot.w, 232.0, "{what}");
        assert!(places(what, 607.0).get(SIDEBAR).unwrap().folded, "{what}");
    }
    assert_eq!(places("held", 607.0).spot(SIDEBAR).unwrap().slot.w, 200.0);
    let fits = 276.0 + 394.0 + 730.0;
    assert_eq!(places("chat and extension", fits).closed, []);
    assert_eq!(places("chat and extension", fits - 1.0).closed, [CHAT], "the extension keeps its own");
    assert_eq!(places("chat", 276.0 + 729.0).closed, [CHAT]);
    assert_eq!(places("shells", 276.0 + 729.0).closed, [SHELLS]);
}
