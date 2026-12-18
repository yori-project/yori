//! The thread that talks to the client crate: it carries
//! out the model's [`Effect`]s and sends back what the daemon says as
//! [`Notice`]s. The event loop itself never runs tokio code; this thread
//! has a runtime of its own, and the client crate one more.
//!
//! Every queue between them is bounded, and none drops terminal bytes:
//!
//! - **Notices** (to the window) wait in a queue of [`NOTICES`], except
//!   what a pane's attachment hears, which waits in that pane's own queue
//!   of [`PANE_NOTICES`]. A full queue makes its sender wait: a pane's
//!   task then stops reading its attachment (it still takes the model's
//!   calls), the client crate's own bounded queue fills, and the daemon
//!   sends that terminal the latest redraw once it has caught up (its
//!   credit stops it first: the pane grants credit only for what it fed). The
//!   window is woken once per batch, not once per notice, and takes from the
//!   panes' queues in turns, at most [`TURN`] bytes of output from each a turn,
//!   so one pane's flood never holds up another's echo and the window draws
//!   between turns.
//! - **Effects** (from the window) wait in a queue of [`EFFECTS`]. The
//!   window never waits: what doesn't fit stays with the [`Bridge`], in
//!   order, and is sent on the window's next turn.
//! - **A pane's calls** wait in a queue of [`CALLS`]; the thread waits for
//!   room, which comes at once, since a pane's task always takes its calls
//!   and the client crate's calls never wait.
//!
//! Each attached pane has a task of its own, owning its `Attachment`;
//! dropping the pane's queue (on `Detach`) ends the task, which detaches.
//! Ending the thread (dropping the [`Bridge`]) leaves every terminal running.
//!
//! **Machines**: besides the client of this machine's
//! daemon, the thread keeps a client (`connect_to`) of each other machine
//! the model says to keep ([`Effect::Keep`]), each in a task of its own
//! that dials it (at most [`DIALING`] at once, again with a growing wait
//! while it can't be reached, never again once it refuses this home's
//! key) and then tells its state, sessions and pins. Worktree lists use
//! a separate client so a Git scan cannot delay terminal requests.
//! A state is told only when what the
//! sidebar says of it changes ("direct · 18 ms" to "19 ms", never each
//! keepalive), so a connected machine wakes nothing while idle.

mod attached;
mod chat;
mod connect;
mod daemon_told;
mod diff_syntax;
mod ending;
mod forwards;
mod history;
mod listing_news;
mod machines;
mod notice;
#[cfg(test)]
mod played_daemon;
mod run;
mod share;
mod shells;
mod updates;
mod worktrees;

use crate::model::layout::PaneId;
use crate::model::workspace::Effect;
use bytes::Bytes;
pub use machines::reach_of;
pub use notice::{Notice, NoticeGroup};
use run::run;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;
use yori_client::{Client, Event, Options, Size};

/// The most notices waiting for the window, besides the panes' own.
pub const NOTICES: usize = 1024;
/// The most notices waiting for the window from one pane's attachment.
pub const PANE_NOTICES: usize = 64;
/// The most output the window takes from one pane in a turn, in bytes
/// (at least one notice).
pub const TURN: usize = 64 * 1024;
/// The most effects waiting for the client thread.
pub const EFFECTS: usize = 4096;
/// The most calls waiting for one pane's attachment.
pub const CALLS: usize = 1024;
/// The most machines being dialed at once.
pub const DIALING: usize = 8;
/// The first wait before dialing a machine again that couldn't be
/// reached, doubling to `redial_most` in the timer table (30 s; as the
/// client crate's own).
pub const REDIAL_FIRST: std::time::Duration = std::time::Duration::from_millis(250);

/// How long the window waits for a git exec's answer: the daemon ends the
/// exec after 10 s, so this only bounds a machine that
/// stops answering meanwhile.
pub const GIT_WAIT: std::time::Duration = std::time::Duration::from_secs(12);

/// What leaving a session says while its machine isn't connected.
const LEAVE_OFFLINE: &str =
    "couldn't leave: that machine isn't connected now, and leaving gives up your access there, which it has to do";

enum PaneCall {
    Input(Bytes),
    Resize(Size),
    Take,
    HandBack,
    Give(yori_client::MemberId),
    Ask,
    CancelAsk,
    NotNow(yori_client::MemberId),
    Look(bool),
    Seen(u64),
    Fed(usize),
}

/// Wakes the window once for each batch of notices.
struct Waker {
    pending: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Waker {
    fn wake(&self) {
        if !self.pending.swap(true, Ordering::SeqCst) {
            (self.wake)();
        }
    }
}

/// The client thread's side of the notice queue.
#[derive(Clone)]
struct Notify {
    tx: mpsc::Sender<Notice>,
    waker: Arc<Waker>,
}

impl Notify {
    /// Queue `notice`, waiting while the queue is full.
    async fn send(&self, notice: Notice) {
        if self.tx.send(notice).await.is_ok() {
            self.waker.wake();
        }
    }
}

/// The client thread, and the window's ends of its queues.
pub struct Bridge {
    effects: mpsc::Sender<Effect>,
    waiting: VecDeque<Effect>,
    notices: mpsc::Receiver<Notice>,
    /// Each attached pane's own queue.
    panes: std::collections::BTreeMap<PaneId, mpsc::Receiver<Notice>>,
    /// A pane's queue held more after the last turn.
    more: bool,
    waker: Arc<Waker>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Bridge {
    /// Start the thread: it connects to the daemon of `options` (starting
    /// it if none runs), and calls `wake` when notices are waiting
    /// ([`Bridge::notices`]), once until they've been taken.
    pub fn start(options: Options, wake: impl Fn() + Send + Sync + 'static) -> std::io::Result<Bridge> {
        let (effects, effects_rx) = mpsc::channel(EFFECTS);
        let (notices_tx, notices) = mpsc::channel(NOTICES);
        let waker = Arc::new(Waker { pending: AtomicBool::new(false), wake: Box::new(wake) });
        let notify = Notify { tx: notices_tx, waker: waker.clone() };
        let thread = std::thread::Builder::new().name("yori-app-client".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = notify.tx.try_send(Notice::Unavailable(format!("starting the client thread: {e}")));
                    notify.waker.wake();
                    return;
                }
            };
            runtime.block_on(crate::leaving::then_leave(options, |options| run(options, effects_rx, notify)));
        })?;
        Ok(Bridge {
            effects,
            waiting: VecDeque::new(),
            notices,
            panes: std::collections::BTreeMap::new(),
            more: false,
            waker,
            thread: Some(thread),
        })
    }

    /// Queue `effect`; never waits. [`Bridge::flush`] sends it.
    pub fn send(&mut self, effect: Effect) {
        self.waiting.push_back(effect);
    }

    /// Send what's queued, in order, as far as the client thread has room:
    /// whether everything went (if not, call again soon).
    pub fn flush(&mut self) -> bool {
        while let Some(effect) = self.waiting.pop_front() {
            match self.effects.try_send(effect) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Full(effect)) => {
                    self.waiting.push_front(effect);
                    return false;
                }
                // The thread has ended: nothing more will be done.
                Err(mpsc::error::TrySendError::Closed(_)) => self.waiting.clear(),
            }
        }
        true
    }

    /// Whether a pane's queue still held notices after the last turn: the
    /// window takes another turn once it has drawn and heard its input.
    pub fn more(&self) -> bool {
        self.more
    }

    /// The notices for this turn: every one waiting in the shared queue,
    /// then at most [`TURN`] bytes of output from each pane's. The next
    /// one queued wakes the window again; what a pane's queue still holds
    /// after this turn is said by [`Bridge::more`].
    pub fn notices(&mut self) -> Vec<Notice> {
        // Cleared before taking, so a notice queued meanwhile wakes again.
        self.waker.pending.store(false, Ordering::SeqCst);
        let (out, more) = turn(&mut self.notices, &mut self.panes);
        self.more = more;
        out
    }
}

/// One turn: every notice in the shared queue (taking in the panes' own
/// queues it announces), then at most [`TURN`] bytes of output from each
/// pane's queue, forgetting queues closed and empty. Whether a pane's
/// queue still holds more.
fn turn(
    shared: &mut mpsc::Receiver<Notice>,
    panes: &mut std::collections::BTreeMap<PaneId, mpsc::Receiver<Notice>>,
) -> (Vec<Notice>, bool) {
    let mut out = Vec::new();
    while let Ok(notice) = shared.try_recv() {
        match notice {
            Notice::Queue { pane, notices } => {
                panes.insert(pane, notices);
            }
            other => out.push(other),
        }
    }
    let mut more = false;
    panes.retain(|_, queue| !(queue.is_closed() && queue.is_empty()));
    for queue in panes.values_mut() {
        let mut bytes = 0;
        while bytes < TURN {
            let Ok(notice) = queue.try_recv() else { break };
            if let Notice::Pane { event: Event::Output(b) | Event::Redraw(b) | Event::History(b), .. } = &notice {
                bytes += b.len();
            }
            out.push(notice);
        }
        more |= !queue.is_empty();
    }
    (out, more)
}

impl Drop for Bridge {
    fn drop(&mut self) {
        // Closing the effects queue ends the thread's loop; every
        // attachment is dropped (detached), and every terminal keeps running.
        self.notices.close();
        for queue in self.panes.values_mut() {
            queue.close();
        }
        let (closed, _) = mpsc::channel(1);
        self.effects = closed;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Start `argv` on this machine apart from the app (an
/// editor opening a folder; a link's opener): no input or
/// output, a process group of its own so the app's signals never reach it,
/// reaped by a thread of its own so it never lingers as a zombie. Why it
/// couldn't open `what`, if it couldn't.
pub(crate) fn open_apart(argv: &[String], what: &str) -> Result<(), String> {
    let (program, args) = argv.split_first().ok_or("nothing to run")?;
    let mut cmd = std::process::Command::new(program);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
    let mut child = cmd.spawn().map_err(|e| format!("couldn't open {what}: {e}"))?;
    std::thread::Builder::new()
        .name("opened".into())
        .spawn(move || {
            let _ = child.wait();
        })
        .map_err(|e| format!("couldn't open {what}: {e}"))?;
    Ok(())
}

/// Read `path` with `client` for a viewer, and make it ready to draw (on
/// a blocking thread: highlighting a big file takes a while); nothing to
/// make if its stamp is still `known`.
async fn read(
    client: &Client,
    path: String,
    known: Option<yori_client::files::Stamp>,
) -> Result<crate::model::workspace::Read, String> {
    let file = client.read_file(&path).await.map_err(|e| e.to_string())?;
    if known == Some(file.stamp) {
        return Ok(crate::model::workspace::Read { file: file.path, stamp: file.stamp, doc: None });
    }
    tokio::task::spawn_blocking(move || {
        let doc = crate::model::viewer::prepare(&file.path, &file.bytes, file.size, file.cut);
        crate::model::workspace::Read { file: file.path, stamp: file.stamp, doc: Some(doc) }
    })
    .await
    .map_err(|e| format!("making the file ready: {e}"))
}

/// Write `bytes` to `path` with `client`, returning the new stamp or a typed
/// error indicating whether the daemon refused due to a stamp mismatch.
async fn write_file(
    client: &Client,
    path: String,
    bytes: Vec<u8>,
    unchanged: Option<yori_client::files::Stamp>,
) -> Result<crate::model::workspace::WrittenFile, crate::model::workspace::WriteError> {
    match client.write_file(&path, bytes, unchanged).await {
        Ok(written) => {
            Ok(crate::model::workspace::WrittenFile { file: written.path, stamp: written.stamp, size: written.size })
        }
        Err(yori_client::Error::Refused(why)) => {
            let changed_on_disk = why.contains("changed since it was read");
            Err(crate::model::workspace::WriteError { message: why, changed_on_disk })
        }
        Err(err) => Err(crate::model::workspace::WriteError { message: err.to_string(), changed_on_disk: false }),
    }
}

/// Hand `what` to `pane`'s task, waiting for room (which its task makes at once).
async fn call(panes: &HashMap<PaneId, mpsc::Sender<PaneCall>>, pane: PaneId, what: PaneCall) {
    if let Some(tx) = panes.get(&pane) {
        let _ = tx.send(what).await;
    }
}

/// Run `job` on `c`'s machine, waited for a little
/// past the daemon's own timeout for it, which ends it there.
/// How long `job` is waited for: a change as long as its own exec lets it
/// run (a pull, two minutes), and a little more for its answer to come back.
fn git_wait(job: &crate::model::changes::GitJob) -> std::time::Duration {
    use crate::model::changes::GitJob;
    let exec = match job {
        GitJob::Write { root, write } => write.exec(root).ok(),
        GitJob::List { root, write } => write.exec(root).ok(),
        GitJob::Discard { root, discard } => Some(discard.exec(root)),
        _ => return GIT_WAIT,
    };
    exec.and_then(|e| e.timeout).unwrap_or(GIT_WAIT) + std::time::Duration::from_secs(2)
}

async fn run_git(c: &Client, job: &crate::model::changes::GitJob) -> Result<crate::model::changes::GitDone, String> {
    use crate::model::changes::{GitDone, GitJob};
    let run = async {
        match job {
            GitJob::Changes { folder, compare } => c.git_changes(folder, compare.clone()).await.map(GitDone::Changes),
            GitJob::Write { root, write } => c.git_write(root, write).await.map(GitDone::Written),
            GitJob::List { root, write } => c.git_write_list(root, write).await.map(GitDone::Listed),
            GitJob::Discard { root, discard } => c.git_discard(root, discard).await.map(GitDone::Discarded),
            GitJob::Blob { root, id } => c.git_blob(root, id).await.map(|(text, cut)| GitDone::Blob(text, cut)),
            GitJob::Sizes { root, old, new, .. } => {
                c.git_sizes(root, old, new).await.map(|(a, b)| GitDone::Sizes(a, b))
            }
            GitJob::Syntax(ask) => diff_syntax::read(c, ask).await.map(GitDone::Syntax),
            GitJob::Branches { folder } => c.git_branches(folder).await.map(GitDone::Branches),
        }
    };
    match tokio::time::timeout(git_wait(job), run).await {
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(_) => Err("the machine didn't answer".to_string()),
    }
}

async fn connect(options: Options, remote_only: bool, done: mpsc::Sender<Result<Client, String>>) {
    let res = if remote_only { Client::connect_home(options).await } else { Client::connect_with(options).await };
    let _ = done.send(res.map_err(|e| e.to_string())).await;
}

#[cfg(test)]
mod tests;
