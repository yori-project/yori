mod hostile;
mod mistakes;
mod usual;

use super::*;
use crate::model::blocks::{Ask, Asks, Holds, LookNumbers, Node, arrange, yori};

/// The numbers of a theme.
fn look(inset: f32, gap: f32) -> LookNumbers {
    LookNumbers { inset, gap, ..LookNumbers::default() }
}

/// A layout whose root is `root`.
fn file(root: &str) -> String {
    format!(r#"{{ "format": 1, "root": {root} }}"#)
}

fn tree(root: &str) -> Node {
    read(&file(root)).expect("a layout").tree(&LookNumbers::default())
}

/// The mistake in a layout whose root is `root`.
fn mistake(root: &str) -> Mistake {
    read(&file(root)).expect_err("a mistake in it")
}

/// `node` with its claims, and those of its nodes, by their order alone among
/// siblings of one kind of size: which is all that goes by them.
fn by_order(mut node: Node) -> Node {
    let turn = |node: &Node| match node.size {
        Length::Fixed(_) => 0,
        Length::Content { .. } => 1,
        Length::Rest(_) => 2,
    };
    if let Holds::Row(nodes) | Holds::Column(nodes) = &mut node.holds {
        let mut order: Vec<usize> = (0..nodes.len()).collect();
        order.sort_by_key(|&i| (turn(&nodes[i]), nodes[i].claim, i));
        for (claim, i) in order.into_iter().enumerate() {
            nodes[i].claim = claim as u16;
        }
        *nodes = std::mem::take(nodes).into_iter().map(by_order).collect();
    }
    node
}

#[test]
fn yoris_file_is_yoris_tree_in_every_theme() {
    let layout = read(YORIS_FILE).expect("Yori's own file");
    assert_eq!(layout.notices, []);
    for inset in [0.0, 3.0, 4.0, 10.0, 24.0] {
        for gap in [0.0, 1.0, 10.0, 32.0] {
            let look = look(inset, gap);
            let (from_file, built_in) = (layout.tree(&look), yori(&look));
            assert_eq!(by_order(from_file), by_order(built_in), "an inset of {inset} and a gap of {gap}");
        }
    }
}

/// Every way Yori's sidebar and what opens beside its panes can be.
fn yoris_asks() -> Vec<Asks> {
    let sidebars = [Ask::Usual, Ask::Folded, Ask::Chosen(380.0), Ask::Held(200.0)];
    let open = [None, Some("chat"), Some("shells"), Some("extension")];
    let lists = Asks::default().with("machines", Ask::Content(700.0)).with("agents", Ask::Content(400.0));
    let beside = |asks: Asks, open: Option<&str>| {
        let closed = ["chat", "shells", "extension"].into_iter().filter(|block| Some(*block) != open);
        closed.fold(asks, |asks, block| asks.with(block, Ask::Closed))
    };
    let all = sidebars.map(|sidebar| open.map(|open| beside(lists.clone().with("sidebar", sidebar), open)));
    all.into_iter().flatten().collect()
}

#[test]
fn yoris_file_puts_every_block_where_yoris_tree_does_in_any_window() {
    let look = LookNumbers::default();
    let (from_file, built_in) = (yoris_tree(&look), yori(&look));
    for asks in yoris_asks() {
        for (width, height) in (1..2600).step_by(7).flat_map(|width| [1.0, 400.0, 900.0].map(|h| (width as f32, h))) {
            let place = |tree| arrange(tree, (width, height), &asks);
            assert_eq!(place(&from_file), place(&built_in), "{width} by {height}, {asks:?}");
        }
    }
}
