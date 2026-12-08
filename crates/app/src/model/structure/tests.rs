//! Tests of the app's side of a session's structure: each edit drawn over the tabs as the daemon would apply it.

use super::*;
use yori_client::Node;

fn t(id: &str) -> TerminalId {
    TerminalId::new(id)
}

#[test]
fn edits_draw_as_the_daemon_applies_them_and_one_that_no_longer_fits_changes_nothing() {
    let (tab, a) = (TabId::fresh(), PaneId::fresh());
    let mut tabs = Vec::new();
    let begin = Op::Begin(vec![STab { id: tab, root: SNode::pane(a, Some(t("1"))) }]);
    assert!(apply(&mut tabs, &begin));
    assert!(!apply(&mut tabs, &begin), "a session with tabs keeps them");
    let (split, b) = (SplitId::fresh(), PaneId::fresh());
    let op = Op::Split { pane: a, axis: Axis::Right, split, new: b, terminal: None };
    assert_eq!(op.waits_for(), Some(b));
    assert!(op.to_arrange().is_none(), "not sent before its terminal has started");
    assert!(apply(&mut tabs, &op));
    assert!(!apply(&mut tabs, &op), "applied once: its ids are taken now");
    assert_eq!(tabs[0].root.panes().iter().map(|(p, _)| *p).collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(tabs[0].root.split_at(&[]), Some(split));
    let mut op = op;
    assert!(op.started(b, &t("2")));
    assert!(matches!(op.to_arrange(), Some(Arrange::Split { terminal, .. }) if terminal == t("2")));

    // A second tab before the first, then moved to the end.
    let (tab2, c) = (TabId::fresh(), PaneId::fresh());
    assert!(apply(&mut tabs, &Op::AddTab { tab: tab2, pane: c, terminal: Some(t("3")), before: Some(tab) }));
    assert_eq!(tabs.iter().map(|t| t.id).collect::<Vec<_>>(), vec![tab2, tab]);
    assert!(apply(&mut tabs, &Op::MoveTab { tab: tab2, before: None }));
    assert_eq!(tabs.iter().map(|t| t.id).collect::<Vec<_>>(), vec![tab, tab2]);

    // Ratios, and closing: a split's sibling takes its place; a tab's
    // last pane closes the tab.
    let half = Ratio::new(0.3).unwrap();
    assert!(apply(&mut tabs, &Op::SetRatio { split, ratio: half }));
    assert!(apply(&mut tabs, &Op::ClosePane(a)));
    assert_eq!(tabs[0].root, SNode::pane(b, None));
    assert!(!apply(&mut tabs, &Op::ClosePane(a)), "that pane was closed already");
    assert!(!apply(&mut tabs, &Op::SetRatio { split, ratio: half }), "its split went with it");
    assert!(apply(&mut tabs, &Op::ClosePane(c)));
    assert_eq!(tabs.len(), 1);
    assert!(!apply(&mut tabs, &Op::CloseTab(tab2)));
}

fn ids(tabs: &[STab]) -> Vec<Vec<PaneId>> {
    tabs.iter().map(|t| t.root.panes().iter().map(|(p, _)| *p).collect()).collect()
}

/// Two tabs: `[a | b]` and `[c]`, every pane with its terminal.
fn two_tabs() -> (Vec<STab>, TabId, TabId, PaneId, PaneId, PaneId) {
    let (one, two, a, b, c) = (TabId::fresh(), TabId::fresh(), PaneId::fresh(), PaneId::fresh(), PaneId::fresh());
    let mut tabs = vec![
        STab { id: one, root: SNode::pane(a, Some(t("1"))) },
        STab { id: two, root: SNode::pane(c, Some(t("3"))) },
    ];
    assert!(apply(
        &mut tabs,
        &Op::Split { pane: a, axis: Axis::Right, split: SplitId::fresh(), new: b, terminal: Some(t("2")) }
    ));
    (tabs, one, two, a, b, c)
}

#[test]
fn a_pane_to_a_tab_of_its_own_keeps_its_id_and_terminal_and_its_sibling_takes_the_split() {
    let (mut tabs, one, two, a, b, c) = two_tabs();
    let op = Op::ToTab { pane: b, tab: TabId::fresh(), before: Some(two) };
    assert!(op.local() && op.ready() && op.to_arrange().is_none(), "this device's own, never sent");
    assert!(apply(&mut tabs, &op));
    assert_eq!(ids(&tabs), vec![vec![a], vec![b], vec![c]], "between its tab and the next");
    assert_eq!(tabs[0].id, one);
    assert_eq!(tabs[1].root, SNode::pane(b, Some(t("2"))), "the same pane, its terminal with it");
    assert!(!apply(&mut tabs, &op), "applied once: its tab's id is taken now");
    // A tab's only pane has nothing to leave.
    assert!(!apply(&mut tabs, &Op::ToTab { pane: c, tab: TabId::fresh(), before: None }));
    assert!(!apply(&mut tabs, &Op::ToTab { pane: PaneId::fresh(), tab: TabId::fresh(), before: None }));
    // At the end.
    let (mut tabs, _, _, a, b, c) = two_tabs();
    assert!(apply(&mut tabs, &Op::ToTab { pane: a, tab: TabId::fresh(), before: None }));
    assert_eq!(ids(&tabs), vec![vec![b], vec![c], vec![a]]);
}

#[test]
fn a_pane_dropped_on_another_goes_to_the_side_it_names_or_swaps() {
    // Swapped: each takes the other's place, with its own terminal.
    let (mut tabs, _, _, a, b, _) = two_tabs();
    let swap = Op::MovePane { pane: a, onto: b, side: Side::Swap, split: SplitId::fresh() };
    assert!(swap.local() && swap.to_arrange().is_none());
    assert!(apply(&mut tabs, &swap));
    assert_eq!(tabs[0].root.panes(), vec![(b, Some(&t("2"))), (a, Some(&t("1")))]);

    // Left of `b`, in a three-pane tab: `[a | b]` with `c` below `b`.
    let (mut tabs, _, _, a, b, _) = two_tabs();
    let d = PaneId::fresh();
    assert!(apply(
        &mut tabs,
        &Op::Split { pane: b, axis: Axis::Down, split: SplitId::fresh(), new: d, terminal: Some(t("4")) }
    ));
    let split = SplitId::fresh();
    assert!(apply(&mut tabs, &Op::MovePane { pane: a, onto: d, side: Side::Left, split }));
    // `a` left its split (`b` over `d` took the tab), then split `d`.
    let SNode::Split { axis, first, second, .. } = &tabs[0].root else { panic!("{:?}", tabs[0].root) };
    assert_eq!(*axis, Axis::Down);
    assert_eq!(**first, SNode::pane(b, Some(t("2"))));
    let SNode::Split { id, axis, first, second, .. } = &**second else { panic!("{second:?}") };
    assert_eq!((*id, *axis), (split, Axis::Right));
    assert_eq!((**first).clone(), SNode::pane(a, Some(t("1"))));
    assert_eq!((**second).clone(), SNode::pane(d, Some(t("4"))));

    // Each side: which way it splits, and which part the moved pane is.
    for (side, axis, moved_first) in [
        (Side::Left, Axis::Right, true),
        (Side::Right, Axis::Right, false),
        (Side::Up, Axis::Down, true),
        (Side::Down, Axis::Down, false),
    ] {
        let (mut tabs, _, _, a, b, _) = two_tabs();
        assert!(apply(&mut tabs, &Op::MovePane { pane: b, onto: a, side, split: SplitId::fresh() }));
        let SNode::Split { axis: got, first, .. } = &tabs[0].root else { panic!() };
        assert_eq!(*got, axis, "{side:?}");
        assert_eq!(first.contains(b), moved_first, "{side:?}");
    }

    // Onto itself, a pane of another tab, or a pane gone: nothing.
    let (mut tabs, _, _, a, b, c) = two_tabs();
    let before = tabs.clone();
    for (pane, onto) in [(a, a), (a, c), (PaneId::fresh(), b), (a, PaneId::fresh())] {
        assert!(!apply(&mut tabs, &Op::MovePane { pane, onto, side: Side::Right, split: SplitId::fresh() }));
    }
    assert_eq!(tabs, before);
}

#[test]
fn a_tree_reads_back_from_the_client_crates() {
    let (a, b, s) = (PaneId::fresh(), PaneId::fresh(), SplitId::fresh());
    let node = Node::Split {
        id: s,
        axis: Axis::Down,
        ratio: Ratio::EVEN,
        first: Box::new(Node::Pane { id: a, terminal: t("1") }),
        second: Box::new(Node::Pane { id: b, terminal: t("2") }),
    };
    let back = SNode::from_node(&node);
    assert_eq!(back.to_node(), Some(node));
    assert_eq!(back.split_at(&[false]), None);
}

#[test]
fn every_edit_is_sent_as_the_daemons_once_every_terminal_it_names_has_started() {
    let (tab, pane, split, new) = (TabId::fresh(), PaneId::fresh(), SplitId::fresh(), PaneId::fresh());
    let tabs = |terminal| vec![STab { id: tab, root: SNode::pane(pane, terminal) }];
    let begun = Arrange::Begin(vec![Tab { id: tab, root: Node::Pane { id: pane, terminal: t("1") } }]);
    assert_eq!(Op::Begin(tabs(Some(t("1")))).to_arrange(), Some(begun));
    assert_eq!(Op::Begin(tabs(None)).to_arrange(), None);
    let add = |terminal| Op::AddTab { tab, pane, terminal, before: Some(tab) };
    let added = Arrange::AddTab { tab, pane, terminal: t("1"), before: Some(tab) };
    assert_eq!((add(Some(t("1"))).to_arrange(), add(None).to_arrange()), (Some(added), None));
    let split_op = |terminal| Op::Split { pane, axis: Axis::Down, split, new, terminal };
    let split_arrange = Arrange::Split { pane, axis: Axis::Down, split, new, terminal: t("2") };
    assert_eq!((split_op(Some(t("2"))).to_arrange(), split_op(None).to_arrange()), (Some(split_arrange), None));
    assert_eq!(Op::CloseTab(tab).to_arrange(), Some(Arrange::CloseTab(tab)));
    assert_eq!(Op::MoveTab { tab, before: None }.to_arrange(), Some(Arrange::MoveTab { tab, before: None }));
    assert_eq!(Op::ClosePane(pane).to_arrange(), Some(Arrange::ClosePane(pane)));
    let ratio = Ratio::EVEN;
    assert_eq!(Op::SetRatio { split, ratio }.to_arrange(), Some(Arrange::SetRatio { split, ratio }));
}
