use super::*;
use yori_client::Size;

fn terminal(pane: u64) -> Pane {
    Pane::new(PaneId(pane), Size::new(80, 24))
}

/// Terminal 1 in panes 1 and 2, and terminal 3 in its own.
fn shared() -> Panes {
    let mut panes = Panes::default();
    panes.insert(PaneId(1), terminal(1));
    panes.show_too(PaneId(2), PaneId(1));
    panes.insert(PaneId(3), terminal(3));
    panes
}

#[test]
fn a_terminal_stays_open_by_its_own_name_until_its_last_pane_goes() {
    let mut panes = shared();
    assert!(panes.any_in_several() && panes.are_one(PaneId(1), PaneId(2)) && !panes.are_one(PaneId(1), PaneId(3)));
    assert!(panes.remove(&PaneId(1)).is_none(), "the other shows it still");
    assert_eq!(panes.get(&PaneId(2)).unwrap().id, PaneId(1));
    assert_eq!(panes.keys().copied().collect::<Vec<_>>(), [PaneId(2), PaneId(3)]);
    assert_eq!(panes.remove(&PaneId(2)).unwrap().id, PaneId(1));
    assert!(!panes.contains_key(&PaneId(1)) && !panes.any_in_several());
}

#[test]
fn what_was_asked_of_a_pane_that_went_this_turn_is_still_about_its_terminal() {
    let mut panes = shared();
    panes.remove(&PaneId(2));
    assert_eq!((panes.name_of(PaneId(2)), panes.name_of_latest(PaneId(2))), (None, Some(PaneId(1))));
    panes.forget_gone();
    assert_eq!(panes.name_of_latest(PaneId(2)), None);
}

#[test]
fn the_pane_used_last_sizes_the_terminal_else_the_first_with_a_size() {
    let mut panes = shared();
    let sizing = |panes: &Panes, placed: &[u64]| {
        let placed: Vec<PaneId> = placed.iter().copied().map(PaneId).collect();
        placed.iter().filter(|pane| panes.sizes(**pane, placed.iter().copied())).map(|pane| pane.0).collect::<Vec<_>>()
    };
    assert_eq!(sizing(&panes, &[1, 2, 3]), [1, 3]);
    assert!(panes.use_in(PaneId(2)) && !panes.use_in(PaneId(2)), "it changes once");
    assert_eq!(sizing(&panes, &[1, 2, 3]), [2, 3]);
    assert_eq!(sizing(&panes, &[1, 3]), [1, 3], "the one used last has no size");
    panes.remove(&PaneId(2));
    assert_eq!(sizing(&panes, &[1, 3]), [1, 3]);
}
