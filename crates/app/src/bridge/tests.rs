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

#[test]
fn the_bridge_follows_this_machines_build_and_files_through_a_restart_and_never_asks_its_status() {
    use super::played_daemon::{Connection, play, released};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _in = runtime.enter();
    let files_of_first = || {
        let aside = yori_client::FileSetAside { kind: "history".into(), copy: None };
        yori_client::FilesNotRead { left_alone: Vec::new(), set_aside: vec![aside] }
    };
    let played = play(vec![
        Connection {
            build: released("aaaaaaa"),
            files: Some(files_of_first()),
            forwards: Vec::new(),
            lacks: &[],
            sessions: Vec::new(),
            then: Vec::new(),
        },
        Connection {
            build: released("bbbbbbb"),
            files: None,
            forwards: Vec::new(),
            lacks: &[],
            sessions: Vec::new(),
            then: Vec::new(),
        },
    ]);
    let mut options = yori_client::Options::new(&played.home);
    // Never a real daemon started in its place.
    options.start_again = false;
    let (woken, wakes) = std::sync::mpsc::channel();
    let mut bridge = Bridge::start(options, move || {
        let _ = woken.send(());
    })
    .unwrap();
    let (first, second) = ("0.1.3 (aaaaaaa)", "0.1.3 (bbbbbbb)");
    let mut said = Said::default();
    let mut told_until = |what: &str, done: &dyn Fn(&Said) -> bool| {
        let started = std::time::Instant::now();
        while !done(&said) {
            let left = std::time::Duration::from_secs(10).saturating_sub(started.elapsed());
            wakes.recv_timeout(left).unwrap_or_else(|_| panic!("{what} never told"));
            bridge.notices().into_iter().for_each(|notice| said.note(notice));
        }
    };
    told_until("the first connection's", &|t| {
        t.builds.contains(&Some(first.into())) && t.files.contains(&Some(files_of_first()))
    });
    played.end.notify_one();
    told_until("the lost connection", &|t| t.builds.last() == Some(&None) && t.files.last() == Some(&None));
    played.end.notify_one();
    told_until("the second connection's build", &|t| t.builds.contains(&Some(second.into())));
    assert_eq!(said.files.last(), Some(&None), "not told since: {:?}", said.files);
    let heard = played.heard.lock().unwrap().clone();
    assert!(
        !heard.iter().any(|m| matches!(m, yori_proto::ClientMsg::Status { .. })),
        "its status was asked: {heard:?}"
    );
}

/// What the window was told of a machine's daemon, in order.
#[derive(Default)]
struct Said {
    /// Each build as shown; `None` when not told.
    builds: Vec<Option<String>>,
    files: Vec<Option<yori_client::FilesNotRead>>,
}

impl Said {
    fn note(&mut self, notice: Notice) {
        match notice {
            Notice::Build { build, .. } => self.builds.push(build.map(|b| b.shown())),
            Notice::FilesNotRead { told, .. } => self.files.push(told),
            _ => {}
        }
    }
}
