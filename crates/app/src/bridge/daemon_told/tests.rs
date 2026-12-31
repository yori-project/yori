use super::*;
use crate::bridge::Waker;
use crate::bridge::played_daemon::{Connection, play, released};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tokio::sync::mpsc;
use yori_client::{FileSetAside, FilesNotRead, Options};

const WAIT: Duration = Duration::from_secs(10);

/// A damaged history set aside.
fn damaged() -> FilesNotRead {
    let aside = FileSetAside { kind: "history".into(), copy: Some("/h/history/7.log.corrupt-1".into()) };
    FilesNotRead { left_alone: Vec::new(), set_aside: vec![aside] }
}

/// The next notice of what the daemon says of itself.
async fn next_told(notices: &mut mpsc::Receiver<Notice>) -> Notice {
    tokio::time::timeout(WAIT, notices.recv()).await.expect("nothing told").expect("the queue closed")
}

#[tokio::test]
async fn a_machines_build_and_files_are_told_as_each_connection_says_them_and_none_while_it_is_lost() {
    let played = play(vec![
        Connection {
            build: released("aaaaaaa"),
            files: Some(damaged()),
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
    let mut options = Options::new(&played.home);
    // Never a real daemon started in its place.
    options.start_again = false;
    let client = tokio::time::timeout(WAIT, Client::connect_with(options)).await.unwrap().unwrap();
    let (tx, mut notices) = mpsc::channel(64);
    let waker = Arc::new(Waker { pending: AtomicBool::new(false), wake: Box::new(|| {}) });
    let told = tokio::spawn(daemon_told(Arc::new(client), MachineId::new("local"), Notify { tx, waker }));

    let (mut builds, mut files) = (Vec::new(), Vec::new());
    let note = |n: Notice, builds: &mut Vec<Option<String>>, files: &mut Vec<Option<usize>>| match n {
        Notice::Build { build, .. } => builds.push(build.map(|b| b.made.commit().unwrap().to_string())),
        Notice::FilesNotRead { told, .. } => files.push(told.map(|f| f.set_aside.len())),
        Notice::HomeRelay { .. } => {}
        other => panic!("told {other:?}"),
    };
    // Its first connection: the build and the files.
    while !(builds.contains(&Some("aaaaaaa".into())) && files.contains(&Some(1))) {
        note(next_told(&mut notices).await, &mut builds, &mut files);
    }
    // Restarted onto another build: lost, then a new welcome.
    played.end.notify_one();
    while !(builds.last() == Some(&None) && files.last() == Some(&None)) {
        note(next_told(&mut notices).await, &mut builds, &mut files);
    }
    played.end.notify_one();
    while !builds.contains(&Some("bbbbbbb".into())) {
        note(next_told(&mut notices).await, &mut builds, &mut files);
    }
    assert_eq!(builds.iter().flatten().collect::<Vec<_>>(), ["aaaaaaa", "bbbbbbb"], "{builds:?}");
    assert_eq!(files.last(), Some(&None), "not told since: {files:?}");
    told.abort();
}

#[tokio::test]
async fn the_bridge_opts_in_on_the_machines_connection_and_accepts_a_refusal() {
    let played = play(vec![Connection {
        build: released("aaaaaaa"),
        files: None,
        forwards: Vec::new(),
        lacks: &[],
        sessions: Vec::new(),
        then: Vec::new(),
    }]);
    let mut options = Options::new(&played.home);
    options.start_again = false;
    let client = tokio::time::timeout(WAIT, Client::connect_with(options)).await.unwrap().unwrap();
    let (tx, mut notices) = mpsc::channel(1);
    let waker = Arc::new(Waker { pending: AtomicBool::new(false), wake: Box::new(|| {}) });
    tokio::time::timeout(WAIT, opens_of(&client, MachineId::new("studio"), Notify { tx, waker })).await.unwrap();
    assert!(played.heard.lock().unwrap().iter().any(|m| matches!(m, yori_proto::ClientMsg::WatchAppActions { .. })));
    assert!(notices.recv().await.is_none());
}

#[tokio::test]
async fn an_unanswered_subscription_retries_and_delivers_the_next_open() {
    use crate::bridge::played_daemon::welcomed;
    use yori_client::fake::in_major_one::{recv, send};
    use yori_client::{OpenAsked, OpenFile, OpenInApp};
    use yori_proto::{ClientMsg, ServerMsg};

    let home = std::env::temp_dir().join(format!("yori-watch-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    let socket = tokio::net::UnixListener::bind(home.join("daemon.sock")).unwrap();
    let mut options = Options::new(&home);
    options.start_again = false;
    let connection = Connection {
        build: released("aaaaaaa"),
        files: None,
        forwards: Vec::new(),
        lacks: &[],
        sessions: Vec::new(),
        then: Vec::new(),
    };
    let welcome = async {
        let (mut rd, mut wr) = welcomed(socket.accept().await.unwrap().0, connection).await;
        let Some((0, ClientMsg::Subscribe { id, .. })) = recv(&mut rd).await else { panic!("expected subscription") };
        let snapshot = ServerMsg::Snapshot { id: Some(id), epoch: 1, seq: 0, sessions: vec![], pins: None };
        send(&mut wr, 0, &snapshot).await.unwrap();
        (rd, wr)
    };
    let connect = async { tokio::join!(Client::connect_with(options), welcome) };
    let (client, (mut rd, mut wr)) = tokio::time::timeout(WAIT, connect).await.unwrap();
    std::fs::remove_dir_all(home).unwrap();
    let client = client.unwrap();
    let (tx, mut notices) = mpsc::channel(1);
    let waker = Arc::new(Waker { pending: AtomicBool::new(false), wake: Box::new(|| {}) });
    let machine = MachineId::new("studio");
    let watch = app_actions_of(&client, machine.clone(), Notify { tx, waker });
    let daemon = async {
        let Some((0, ClientMsg::WatchAppActions { id })) = recv(&mut rd).await else { panic!("expected watch") };
        // A mismatched answer is NotAnswered, unlike an explicit refusal.
        send(&mut wr, 0, &ServerMsg::OpenedInApp { id, delivered_to: 0 }).await.unwrap();
        let Some((0, ClientMsg::WatchAppActions { id })) = recv(&mut rd).await else { panic!("expected retry") };
        send(&mut wr, 0, &ServerMsg::Done { id }).await.unwrap();
        let file = OpenFile { path: "/work/notes".into(), ..Default::default() };
        let ask = OpenAsked { terminal_id: None, target: OpenInApp::File(file) };
        send(&mut wr, 0, &ServerMsg::OpenAsked(ask.clone())).await.unwrap();
        let Notice::OpenAsked(id, heard) = next_told(&mut notices).await else { panic!("expected open") };
        assert_eq!((id, heard), (machine, ask));
    };
    tokio::select! {
        () = watch => panic!("lost the watch"),
        result = tokio::time::timeout(WAIT, daemon) => result.unwrap(),
    }
}

#[test]
fn only_an_owned_machine_is_eligible_for_app_actions() {
    use crate::model::machines::tests_support::fingerprint;
    let owner = Machine {
        name: "studio".into(),
        fingerprint: fingerprint(1),
        addresses: vec![],
        gives: Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    };
    let shared = Machine { fingerprint: fingerprint(2), gives: Gives::Sessions(vec![]), ..owner.clone() };
    let machines = [owner, shared];
    assert!(owns(&machines, &MachineId::of(&fingerprint(1))));
    assert!(!owns(&machines, &MachineId::of(&fingerprint(2))));
    assert!(!owns(&machines, &MachineId::of(&fingerprint(3))));
}
