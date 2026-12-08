use super::*;
use std::collections::BTreeMap;

#[test]
fn the_leave_message_reads_as_one_sentence() {
    assert!(!LEAVE_OFFLINE.contains("  "), "{LEAVE_OFFLINE}");
}

fn output(pane: u64, len: usize) -> Notice {
    Notice::Pane { pane: PaneId(pane), event: Event::Output(Bytes::from(vec![b'x'; len])) }
}

/// Which pane each pane notice of `out` came from, in order.
fn panes_of(out: &[Notice]) -> Vec<u64> {
    out.iter()
        .filter_map(|n| match n {
            Notice::Pane { pane, .. } => Some(pane.0),
            _ => None,
        })
        .collect()
}

#[test]
fn a_flooding_pane_gets_a_turn_of_64_kb_and_another_panes_echo_comes_in_the_same_turn() {
    let (shared_tx, mut shared) = mpsc::channel(NOTICES);
    let mut panes = BTreeMap::new();
    let (flood_tx, flood) = mpsc::channel(PANE_NOTICES);
    let (echo_tx, echo) = mpsc::channel(PANE_NOTICES);
    shared_tx.try_send(Notice::Queue { pane: PaneId(1), notices: flood }).unwrap();
    shared_tx.try_send(Notice::Queue { pane: PaneId(2), notices: echo }).unwrap();
    shared_tx.try_send(Notice::Sessions(Vec::new())).unwrap();
    // 64 chunks of 16 KB from pane 1 (1 MB), then one key's echo from pane 2.
    for _ in 0..PANE_NOTICES {
        flood_tx.try_send(output(1, 16 * 1024)).unwrap();
    }
    echo_tx.try_send(output(2, 1)).unwrap();

    let (out, more) = turn(&mut shared, &mut panes);
    assert!(matches!(out[0], Notice::Sessions(_)), "the shared queue first");
    assert_eq!(panes_of(&out), [1, 1, 1, 1, 2], "64 KB of the flood, then the echo, in one turn");
    assert!(more, "the flood still holds more");
    // Each later turn: another 64 KB, until it's all taken.
    let (mut turns, mut taken) = (1, 4);
    loop {
        let (out, more) = turn(&mut shared, &mut panes);
        assert!(panes_of(&out).len() <= 4);
        taken += panes_of(&out).len();
        turns += 1;
        if !more {
            break;
        }
    }
    assert_eq!((taken, turns), (PANE_NOTICES, PANE_NOTICES / 4));
}

#[test]
fn a_turn_takes_at_least_one_notice_however_big() {
    let (_shared_tx, mut shared) = mpsc::channel(1);
    let mut panes = BTreeMap::new();
    let (tx, rx) = mpsc::channel(PANE_NOTICES);
    panes.insert(PaneId(1), rx);
    tx.try_send(output(1, 1 << 20)).unwrap();
    tx.try_send(output(1, 1)).unwrap();
    let (out, more) = turn(&mut shared, &mut panes);
    assert_eq!(panes_of(&out), [1]);
    assert!(more);
}

#[test]
fn a_closed_queue_is_emptied_then_forgotten() {
    let (_shared_tx, mut shared) = mpsc::channel(1);
    let mut panes = BTreeMap::new();
    let (tx, rx) = mpsc::channel(PANE_NOTICES);
    panes.insert(PaneId(1), rx);
    tx.try_send(output(1, 10)).unwrap();
    drop(tx); // the pane's task ended (detached)
    let (out, _) = turn(&mut shared, &mut panes);
    assert_eq!(panes_of(&out), [1], "what it held still comes");
    assert_eq!(panes.len(), 1);
    let (out, more) = turn(&mut shared, &mut panes);
    assert!(out.is_empty() && !more);
    assert!(panes.is_empty(), "then the queue is gone");
}
