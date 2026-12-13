use super::*;
use crate::bridge::Waker;
use crate::bridge::played_daemon::{Connection, play, released};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tokio::sync::mpsc;
use yori_client::Options;
use yori_proto::forwards::ForwardInfo;

const WAIT: Duration = Duration::from_secs(10);

/// Port `port` of build, forwarded at `local` here.
fn of_build(port: u16, local: u16) -> ForwardInfo {
    ForwardInfo { machine: "build".into(), key: [3; 32], port, local, listening: true }
}

/// The next forwards told, as each one's port and where it listens here.
async fn next_told(notices: &mut mpsc::Receiver<Notice>) -> Option<Vec<(u16, u16)>> {
    let notice = tokio::time::timeout(WAIT, notices.recv()).await.expect("nothing told").expect("the queue closed");
    match notice {
        Notice::Forwards(ForwardsNotice::Told(told)) => told.map(|f| f.iter().map(|f| (f.port, f.local)).collect()),
        other => panic!("told {other:?}"),
    }
}

#[tokio::test]
async fn the_forwards_told_end_with_the_daemon_and_the_next_daemon_tells_its_own() {
    let played = play(vec![
        Connection {
            build: released("aaaaaaa"),
            files: None,
            forwards: vec![of_build(3000, 3001)],
            lacks: &[],
            sessions: Vec::new(),
            then: Vec::new(),
        },
        Connection {
            build: released("bbbbbbb"),
            files: None,
            forwards: vec![of_build(8080, 8080)],
            lacks: &[],
            sessions: Vec::new(),
            then: Vec::new(),
        },
    ]);
    let mut options = Options::new(&played.home);
    // Never a real daemon started in its place.
    options.start_again = false;
    let client = Arc::new(tokio::time::timeout(WAIT, Client::connect_with(options)).await.unwrap().unwrap());
    let (tx, mut notices) = mpsc::channel(64);
    let waker = Arc::new(Waker { pending: AtomicBool::new(false), wake: Box::new(|| {}) });
    let telling = tokio::spawn(told(client.clone(), Notify { tx, waker }));

    let mut first = next_told(&mut notices).await;
    if first.is_none() {
        // Told before the daemon's own list came.
        first = next_told(&mut notices).await;
    }
    assert_eq!(first, Some(vec![(3000, 3001)]), "the daemon's forwards");
    // The daemon stops: its forwards end with it, so none is told, not
    // the list it told last.
    played.end.notify_one();
    assert_eq!(next_told(&mut notices).await, None, "none while no daemon answers");
    // The next daemon tells its own.
    played.end.notify_one();
    assert_eq!(next_told(&mut notices).await, Some(vec![(8080, 8080)]), "the next daemon's forwards");
    telling.abort();
}
