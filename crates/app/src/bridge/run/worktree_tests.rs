//! Channel zero is serial. A daemon waiting on Git cannot read an attach
//! behind that request, so hold the list open until the attach arrives.

use super::*;
use crate::bridge::Waker;
use crate::bridge::played_daemon::{Connection, released, welcomed};
use crate::model::worktrees::{WorktreesEffect, WorktreesNotice};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tokio::net::UnixListener;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use yori_client::fake::in_major_one::{recv, send};
use yori_client::{Size, TerminalId};
use yori_proto::{ClientMsg, Reader, ServerMsg, Writer};

const WAIT: Duration = Duration::from_secs(10);

struct Home(std::path::PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

async fn subscribed(socket: &UnixListener) -> (Reader<OwnedReadHalf>, Writer<OwnedWriteHalf>) {
    let connection = Connection {
        build: released("aaaaaaa"),
        files: None,
        forwards: Vec::new(),
        lacks: &[],
        sessions: Vec::new(),
        then: Vec::new(),
    };
    let (mut rd, mut wr) = welcomed(socket.accept().await.unwrap().0, connection).await;
    let Some((0, ClientMsg::Subscribe { id, .. })) = recv(&mut rd).await else { panic!("expected subscription") };
    let snapshot = ServerMsg::Snapshot { id: Some(id), epoch: 1, seq: 0, sessions: vec![], pins: None };
    send(&mut wr, 0, &snapshot).await.unwrap();
    (rd, wr)
}

#[tokio::test]
async fn attach_passes_a_pending_worktree_read_and_disconnect_cancels_it() {
    tokio::time::timeout(WAIT, during_refresh()).await.expect("attach waited for the worktree list or the read leaked");
}

struct Connected {
    _home: Home,
    socket: UnixListener,
    carrier: Carrier,
    notices: mpsc::Receiver<Notice>,
    main: Reader<OwnedReadHalf>,
    writer: Writer<OwnedWriteHalf>,
}

async fn connect(name: &str) -> Connected {
    let path = std::env::temp_dir().join(format!("yori-{name}-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let home = Home(path);
    let socket = UnixListener::bind(home.0.join("daemon.sock")).unwrap();
    let mut options = Options::new(&home.0);
    options.start_again = false;
    let (tx, notices) = mpsc::channel(16);
    let waker = Arc::new(Waker { pending: AtomicBool::new(false), wake: Box::new(|| {}) });
    let (connected, mut incoming) = mpsc::channel(1);
    let mut carrier = Carrier::new(
        Start { options, svg_fonts: Default::default() },
        Notify { tx, waker },
        connected,
        mpsc::channel(1).0,
        mpsc::channel(1).1,
    );
    let (main, writer) = subscribed(&socket).await;
    carrier.clients.client = Some(Arc::new(incoming.recv().await.unwrap().unwrap()));
    Connected { _home: home, socket, carrier, notices, main, writer }
}

async fn during_refresh() {
    let Connected { _home, socket, mut carrier, mut notices, mut main, writer: _writer } = connect("refresh").await;
    let client = carrier.clients.client.clone().unwrap();
    let machine = MachineId::new("local");
    carrier.carry_out(Effect::Worktrees(WorktreesEffect::List { machine: machine.clone() })).await;
    let (mut reader, mut list_writer) = tokio::select! {
        msg = recv(&mut main) => panic!("terminal connection blocked by {msg:?}"),
        pair = subscribed(&socket) => pair,
    };
    let Some((0, ClientMsg::Worktrees { id })) = recv(&mut reader).await else { panic!("expected worktree read") };
    carrier
        .carry_out(Effect::Attach {
            machine: machine.clone(),
            pane: PaneId(1),
            terminal: TerminalId::new("build/1"),
            session: None,
            size: Size { cols: 80, rows: 24 },
        })
        .await;
    assert!(matches!(recv(&mut main).await, Some((0, ClientMsg::AttachWithHistory { .. }))));
    send(&mut list_writer, 0, &measuring(id)).await.unwrap();
    assert!(next_list(&mut notices).await.unwrap().is_measuring());

    // A newer successful list supersedes the previous measurement.
    let refresh = Effect::Worktrees(WorktreesEffect::List { machine });
    carrier.carry_out(refresh.clone()).await;
    let (mut newer, mut writer) = subscribed(&socket).await;
    let Some((0, ClientMsg::Worktrees { id })) = recv(&mut newer).await else { panic!("expected second read") };
    send(&mut writer, 0, &measuring(id)).await.unwrap();
    assert!(next_list(&mut notices).await.unwrap().is_measuring());
    assert!(recv(&mut reader).await.is_none());

    // Disconnect while waiting for both a measurement and a first answer.
    carrier.carry_out(refresh).await;
    let (mut pending, _pending_writer) = subscribed(&socket).await;
    assert!(matches!(recv(&mut pending).await, Some((0, ClientMsg::Worktrees { .. }))));
    client.close_now();
    assert!(next_list(&mut notices).await.is_err());
    assert!(recv(&mut newer).await.is_none());
    assert!(recv(&mut pending).await.is_none());
}

async fn next_list(
    notices: &mut mpsc::Receiver<Notice>,
) -> Result<yori_client::worktrees::Worktrees, crate::language::Said> {
    while let Some(notice) = notices.recv().await {
        if let Notice::Worktrees(WorktreesNotice::Listed { result, .. }) = notice {
            return result;
        }
    }
    panic!("missing worktree reply");
}

fn measuring(id: u64) -> ServerMsg {
    let link = yori_proto::Worktree {
        path: "/src/topic".into(),
        head: yori_proto::Head::Branch("topic".into()),
        main: false,
        locked: false,
        gone: false,
        made_at: None,
        state: yori_proto::WorktreeState::Unreadable { reason: "unavailable".into() },
        terminals: vec![],
        size: None,
    };
    let repo = yori_proto::Repository {
        path: "/src/project".into(),
        bare: false,
        default_branch: None,
        worktrees: vec![link],
    };
    ServerMsg::WorktreeList { id, searched_at: 1, cut: false, now: 2, generation: 1, repositories: vec![repo] }
}

#[tokio::test]
async fn regression_reacquiring_an_opening_terminal_reuses_the_unanswered_attach() {
    tokio::time::timeout(WAIT, repick()).await.expect("replacement never received the first redraw");
}

async fn repick() {
    let Connected { _home, mut carrier, mut notices, mut main, mut writer, .. } = connect("repick").await;
    let attach = |pane| Effect::Attach {
        machine: MachineId::new("local"),
        pane: PaneId(pane),
        terminal: TerminalId::new("work/1"),
        session: None,
        size: Size::new(80, 24),
    };
    carrier.carry_out(attach(1)).await;
    let Some((0, ClientMsg::AttachWithHistory { id, .. })) = recv(&mut main).await else { panic!("missing attach") };
    carrier.carry_out(Effect::Detach { pane: PaneId(1) }).await;
    carrier.carry_out(attach(2)).await;
    send(
        &mut writer,
        1,
        &ServerMsg::Attached {
            id,
            terminal: "work/1".into(),
            cols: 80,
            rows: 24,
            screen: bytes::Bytes::from_static(b"ready"),
            terminal_id: None,
        },
    )
    .await
    .unwrap();
    send(&mut writer, 1, &ServerMsg::History { bytes: bytes::Bytes::new(), last: true }).await.unwrap();
    let redraw = async {
        while let Some(notice) = notices.recv().await {
            if let Notice::Queue { pane: PaneId(2), mut notices } = notice {
                while let Some(notice) = notices.recv().await {
                    if let Notice::Pane { pane: PaneId(2), event: yori_client::Event::Redraw(bytes) } = notice {
                        assert_eq!(bytes.as_ref(), b"ready");
                        return;
                    }
                }
            }
        }
        panic!("missing queue")
    };
    // The client may return credit for the history before the model
    // consumes the redraw. A close or another attach would break reuse.
    let request = async {
        loop {
            match recv(&mut main).await {
                Some((1, ClientMsg::Credit { .. })) => continue,
                other => return other,
            }
        }
    };
    tokio::select! {
        () = redraw => {},
        msg = request => panic!("unexpected second request {msg:?}"),
    }
}
