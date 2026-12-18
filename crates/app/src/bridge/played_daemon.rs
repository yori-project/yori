//! A daemon of this home the bridge's tests play, in major 1, on a scratch
//! home's socket: each connection welcomed with a build and told the files
//! not read and the forwards it holds, as a daemon tells an Owner, its
//! subscription answered with the sessions it lists (and changes to them
//! told when the test says), everything else it hears kept
//! and refused, so a test sees what the bridge asks.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::UnixListener;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use yori_client::fake::in_major_one;
use yori_client::{Build, FilesNotRead, Made};
use yori_proto::forwards::{ForwardInfo, ForwardTold};
use yori_proto::{self as proto, ClientMsg, ServerMsg};

/// One connection of the daemon played: what its welcome says (its build,
/// and every capability but those it `lacks`), what it tells of the files
/// not read, the forwards it holds, the sessions it lists and the changes
/// to them it tells when the test says ([`Played::tell`]).
pub(super) struct Connection {
    pub(super) build: Build,
    pub(super) files: Option<FilesNotRead>,
    pub(super) forwards: Vec<ForwardInfo>,
    pub(super) lacks: &'static [&'static str],
    pub(super) sessions: Vec<proto::SessionInfo>,
    pub(super) then: Vec<proto::Change>,
}

/// A connection's list: what each subscription's snapshot has, and the
/// changes still to tell.
struct Listing {
    sessions: Vec<proto::SessionInfo>,
    then: Vec<proto::Change>,
}

/// What a test hears from the daemon played and tells it.
#[derive(Clone, Default)]
struct Hooks {
    heard: Arc<Mutex<Vec<ClientMsg>>>,
    end: Arc<tokio::sync::Notify>,
    tell: Arc<tokio::sync::Notify>,
}

/// The daemon played, on its scratch home.
pub(super) struct Played {
    /// Its home (`Options::new(&played.home)` reaches it).
    pub(super) home: PathBuf,
    /// Everything its clients asked but their subscriptions, in order.
    pub(super) heard: Arc<Mutex<Vec<ClientMsg>>>,
    /// Told, the connection now ends (but the last); told again, the
    /// next is welcomed, so a test sees the client between the two.
    pub(super) end: Arc<tokio::sync::Notify>,
    /// Told, the connection tells its changes to the sessions it lists.
    pub(super) tell: Arc<tokio::sync::Notify>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Played {
    fn drop(&mut self) {
        self.task.abort();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

/// A released build of 0.1.3 from `commit`.
pub(super) fn released(commit: &str) -> Build {
    Build { release: "0.1.3".into(), build: "0123456789ab".into(), made: Made::Released { commit: commit.into() } }
}

/// Play a daemon on a new scratch home, one connection after another as
/// `connections` say, on the current runtime.
pub(super) fn play(connections: Vec<Connection>) -> Played {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos();
    let home = std::env::temp_dir().join(format!("yori-pd-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let socket = UnixListener::bind(home.join("daemon.sock")).unwrap();
    let hooks = Hooks::default();
    let task = tokio::spawn(serve(socket, connections, hooks.clone()));
    Played { home, heard: hooks.heard, end: hooks.end, tell: hooks.tell, task }
}

/// Each of `connections` in turn, each but the last until `end` is told,
/// each but the first welcomed once `end` is told again.
async fn serve(socket: UnixListener, connections: Vec<Connection>, hooks: Hooks) {
    let last = connections.len() - 1;
    for (i, mut connection) in connections.into_iter().enumerate() {
        let (stream, _) = socket.accept().await.unwrap();
        if i > 0 {
            hooks.end.notified().await;
        }
        let sessions = std::mem::take(&mut connection.sessions);
        let mut listing = Listing { sessions, then: std::mem::take(&mut connection.then) };
        let (mut rd, mut wr) = welcomed(stream, connection).await;
        loop {
            let msg = tokio::select! {
                msg = in_major_one::recv(&mut rd) => msg,
                () = hooks.end.notified(), if i < last => None,
                () = hooks.tell.notified() => {
                    tell_changes(&mut wr, &mut listing).await;
                    continue;
                }
            };
            let Some((_, msg)) = msg else { break };
            answer(&mut wr, msg, &hooks.heard, &listing).await;
        }
    }
}

/// Settle `stream` in major 1, welcome it as `connection` says and tell it
/// the files not read and the forwards held.
pub(super) async fn welcomed(
    stream: tokio::net::UnixStream,
    connection: Connection,
) -> (proto::Reader<OwnedReadHalf>, proto::Writer<OwnedWriteHalf>) {
    let (mut r, mut w) = stream.into_split();
    in_major_one::settle(&mut r, &mut w).await.unwrap();
    let (mut rd, mut wr) = (proto::reader(r), proto::writer(w));
    in_major_one::hello(&mut rd).await.unwrap();
    let capabilities =
        proto::CAPABILITIES.iter().filter(|c| !connection.lacks.contains(c)).map(|c| c.to_string()).collect();
    in_major_one::welcome_as(&mut wr, capabilities, connection.build).await.unwrap();
    if let Some(files) = connection.files {
        in_major_one::send(&mut wr, 0, &ServerMsg::FilesNotRead(files)).await.unwrap();
    }
    let forwards = ServerMsg::Forwarding(ForwardTold::Changed { forwards: connection.forwards });
    in_major_one::send(&mut wr, 0, &forwards).await.unwrap();
    (rd, wr)
}

/// A subscription answered with `listing`'s sessions; anything else kept
/// in `heard` and, asked, refused.
async fn answer(
    wr: &mut proto::Writer<OwnedWriteHalf>,
    msg: ClientMsg,
    heard: &Mutex<Vec<ClientMsg>>,
    listing: &Listing,
) {
    let ClientMsg::Subscribe { id, .. } = msg else {
        let refusal = msg.id().map(|id| ServerMsg::Error { id: Some(id), message: "not played".into() });
        heard.lock().unwrap().push(msg);
        if let Some(refusal) = refusal {
            let _ = in_major_one::send(wr, 0, &refusal).await;
        }
        return;
    };
    let sessions = listing.sessions.clone();
    let _ =
        in_major_one::send(wr, 0, &ServerMsg::Snapshot { id: Some(id), epoch: 1, seq: 0, sessions, pins: None }).await;
}

/// Tell `listing`'s changes, each once, after the snapshot's sequence.
async fn tell_changes(wr: &mut proto::Writer<OwnedWriteHalf>, listing: &mut Listing) {
    for (seq, change) in (1..).zip(std::mem::take(&mut listing.then)) {
        let _ = in_major_one::send(wr, 0, &ServerMsg::Event { seq, change }).await;
    }
}
