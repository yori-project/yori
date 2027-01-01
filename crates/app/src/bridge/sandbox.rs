//! Thin bridge forwarding sandbox watch and lifecycle RPCs to the local
//! `yori-daemon` via `yori-client` (Phase 1). No VM supervision or disk/config
//! persistence happens in `yori-app`.
//!
//! All mutating effects run strictly in FIFO order on one worker task through
//! the connection-pinned [`SandboxSession`] returned by the active watch
//! stream, so overlapping config writes never reorder and mutations can never
//! dispatch against a reconnected daemon before its first snapshot arrives.

use super::Notify;
use super::notice::Notice;
use crate::model::sandbox::{SandboxEffect, SandboxFeedback, SandboxNotice, SandboxOperation, SandboxState};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use yori_client::{Client, Connection, ConnectionTold, Error, SandboxNews, SandboxSession};

const WATCH_RETRY_DELAY: Duration = Duration::from_secs(3);
const CANONICALIZE_TIMEOUT: Duration = Duration::from_secs(2);
static NEXT_WATCH_EPOCH: AtomicU64 = AtomicU64::new(1);

/// Shared active connection epoch + connection-pinned [`SandboxSession`]
/// tracked by `watch` so queued mutations dispatch atomically on the exact
/// daemon link that produced the authorizing snapshot.
pub(super) type ActiveConnection = Arc<Mutex<Option<(u64, SandboxSession)>>>;

/// Serialized FIFO worker queue for sandbox mutations against the local daemon.
pub(super) struct Queue {
    tx: mpsc::UnboundedSender<(u64, SandboxEffect)>,
    active: ActiveConnection,
}

impl Queue {
    pub(super) fn start(notify: Notify, tasks: &mut Vec<tokio::task::JoinHandle<()>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(u64, SandboxEffect)>();
        let active: ActiveConnection = Arc::new(Mutex::new(None));
        let worker_active = active.clone();
        tasks.push(tokio::spawn(async move {
            while let Some((origin_epoch, effect)) = rx.recv().await {
                if active_session_for(&worker_active, origin_epoch).is_none() {
                    notify.send(Notice::Sandbox(SandboxNotice::Discarded(discarded_feedback(&effect)))).await;
                    continue;
                }
                let effect = prepare_effect(effect).await;
                let Some(session) = active_session_for(&worker_active, origin_epoch) else {
                    notify.send(Notice::Sandbox(SandboxNotice::Discarded(discarded_feedback(&effect)))).await;
                    continue;
                };
                if let Some(notice) = execute(effect, &session).await {
                    notify.send(Notice::Sandbox(notice)).await;
                }
            }
        }));
        Self { tx, active }
    }

    pub(super) fn active_connection(&self) -> ActiveConnection {
        self.active.clone()
    }

    pub(super) fn send(&self, epoch: u64, effect: SandboxEffect) {
        let _ = self.tx.send((epoch, effect));
    }
}

struct WatchStream<'a> {
    attached: (Connection, u64),
    session: SandboxSession,
    announced: bool,
    notify: &'a Notify,
    active: &'a ActiveConnection,
}

/// Watch the local daemon's live sandbox state until the client closes.
/// Follows `bridge/setup.rs::told`: distinguishes transient connection errors
/// from an older daemon lacking `sandbox`, treats `Refused`/`NotTrusted` as
/// terminal for the current connection while waiting for a reconnect, and
/// retries on reconnect so daemon restarts or upgrades restore sandbox
/// management without restarting the app.
pub(super) async fn watch(client: Arc<Client>, notify: Notify, active: ActiveConnection) {
    let mut connection = client.connection();
    let mut last_conn: Option<Connection> = None;
    loop {
        let Some(before) = wait_until_serving(&mut connection, &notify, &active).await else {
            return;
        };
        if last_conn.as_ref() != Some(&before) {
            last_conn = Some(before);
            notify.send(Notice::Sandbox(SandboxNotice::Connected(0, conn_nth(before)))).await;
        }
        let res = client.watch_sandbox().await;
        if !matches!(res, Err(Error::Closed)) && connection.now() != before {
            *active.lock().unwrap() = None;
            continue;
        }
        match res {
            Ok(mut news) => {
                let epoch = NEXT_WATCH_EPOCH.fetch_add(1, Ordering::SeqCst);
                let session = news.session();
                let mut stream = WatchStream {
                    attached: (before, epoch),
                    session,
                    announced: false,
                    notify: &notify,
                    active: &active,
                };
                if !stream_until_reconnect(&mut news, &mut connection, &mut stream).await {
                    *active.lock().unwrap() = None;
                    return;
                }
            }
            Err(err) => {
                *active.lock().unwrap() = None;
                if !handle_watch_error(err, &mut connection, &notify).await {
                    return;
                }
            }
        }
    }
}

async fn wait_until_serving(
    connection: &mut ConnectionTold,
    notify: &Notify,
    active: &ActiveConnection,
) -> Option<Connection> {
    loop {
        match connection.now() {
            c @ Connection::Serving { .. } => return Some(c),
            Connection::Lost => {
                *active.lock().unwrap() = None;
                notify.send(Notice::Sandbox(SandboxNotice::Disconnected)).await;
                if connection.next().await.is_none() {
                    notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(None))).await;
                    return None;
                }
            }
        }
    }
}

async fn stream_until_reconnect(
    news: &mut SandboxNews,
    connection: &mut ConnectionTold,
    stream: &mut WatchStream<'_>,
) -> bool {
    loop {
        tokio::select! {
            biased;
            conn = connection.next() => {
                if let Some(keep_watching) = handle_stream_conn_change(conn, stream).await {
                    return keep_watching;
                }
            }
            state = news.next_or_err() => {
                if let Some(keep_watching) = handle_stream_snapshot(state, connection, stream).await {
                    return keep_watching;
                }
            }
        }
    }
}

async fn handle_stream_conn_change(conn: Option<Connection>, stream: &WatchStream<'_>) -> Option<bool> {
    match conn {
        None => {
            *stream.active.lock().unwrap() = None;
            stream.notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(None))).await;
            Some(false)
        }
        Some(c) if c == stream.attached.0 => None,
        Some(_) => {
            *stream.active.lock().unwrap() = None;
            stream.notify.send(Notice::Sandbox(SandboxNotice::Disconnected)).await;
            Some(true)
        }
    }
}

async fn handle_stream_snapshot(
    state: Result<Option<Arc<SandboxState>>, Error>,
    connection: &mut ConnectionTold,
    stream: &mut WatchStream<'_>,
) -> Option<bool> {
    if !matches!(state, Err(Error::Closed)) && connection.now() != stream.attached.0 {
        *stream.active.lock().unwrap() = None;
        stream.notify.send(Notice::Sandbox(SandboxNotice::Disconnected)).await;
        return Some(true);
    }
    let s = match state {
        Ok(Some(s)) => s,
        Ok(None) => {
            *stream.active.lock().unwrap() = None;
            stream.notify.send(Notice::Sandbox(SandboxNotice::Disconnected)).await;
            if wait_retry_or_reconnect(connection, WATCH_RETRY_DELAY).await {
                return Some(true);
            }
            stream.notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(None))).await;
            return Some(false);
        }
        Err(err) => {
            *stream.active.lock().unwrap() = None;
            return Some(handle_watch_error(err, connection, stream.notify).await);
        }
    };
    *stream.active.lock().unwrap() = Some((stream.attached.1, stream.session.clone()));
    if !stream.announced {
        stream.announced = true;
        stream
            .notify
            .send(Notice::Sandbox(SandboxNotice::Connected(stream.attached.1, conn_nth(stream.attached.0))))
            .await;
    }
    stream.notify.send(Notice::Sandbox(SandboxNotice::State(Box::new((*s).clone())))).await;
    None
}

async fn handle_watch_error(err: Error, connection: &mut ConnectionTold, notify: &Notify) -> bool {
    match err {
        Error::Closed => {
            notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(None))).await;
            false
        }
        Error::Refused(why) | Error::NotTrusted(why) => {
            notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(Some(why)))).await;
            wait_for_reconnect_or_stop(connection, notify).await
        }
        Error::Unsupported(why) => {
            notify.send(Notice::Sandbox(SandboxNotice::Unsupported(why))).await;
            wait_for_reconnect_or_stop(connection, notify).await
        }
        Error::Disconnected => {
            notify.send(Notice::Sandbox(SandboxNotice::Disconnected)).await;
            wait_for_reconnect_or_stop(connection, notify).await
        }
        why => {
            tracing::debug!("sandbox state isn't known yet: {why}");
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable(why.to_string()))).await;
            if wait_retry_or_reconnect(connection, WATCH_RETRY_DELAY).await {
                true
            } else {
                notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(None))).await;
                false
            }
        }
    }
}

async fn wait_for_reconnect_or_stop(connection: &mut ConnectionTold, notify: &Notify) -> bool {
    if connection.next().await.is_some() {
        true
    } else {
        notify.send(Notice::Sandbox(SandboxNotice::WatchStopped(None))).await;
        false
    }
}

async fn wait_retry_or_reconnect(connection: &mut ConnectionTold, delay: Duration) -> bool {
    tokio::select! {
        conn = connection.next() => conn.is_some(),
        () = tokio::time::sleep(delay) => true,
    }
}

/// Report a sandbox effect attempted while the local daemon is not connected.
pub(super) fn not_connected(notify: &Notify, tasks: &mut Vec<tokio::task::JoinHandle<()>>) {
    let notify = notify.clone();
    tasks.push(tokio::spawn(async move {
        notify.send(Notice::Sandbox(SandboxNotice::Discarded(SandboxFeedback::NotConnected))).await;
    }));
}

fn discarded_feedback(effect: &SandboxEffect) -> SandboxFeedback {
    match effect {
        SandboxEffect::AddMount { .. } => SandboxFeedback::MountTargetChanged,
        SandboxEffect::CloneProject { .. } => SandboxFeedback::CloneTargetChanged,
        _ => SandboxFeedback::RequestDiscarded,
    }
}

fn active_session_for(active: &ActiveConnection, origin_epoch: u64) -> Option<SandboxSession> {
    if origin_epoch == 0 {
        return None;
    }
    active.lock().unwrap().as_ref().and_then(|(ep, s)| (*ep == origin_epoch).then(|| s.clone()))
}

async fn prepare_effect(effect: SandboxEffect) -> SandboxEffect {
    match effect {
        SandboxEffect::AddMount { host_path, expected_generation } => {
            SandboxEffect::AddMount { host_path: canonicalize_detached(host_path).await, expected_generation }
        }
        other => other,
    }
}

/// Resolve symlinks on a detached OS thread so an unresponsive network volume
/// never blocks Tokio's blocking pool or app shutdown (`Bridge::drop`).
async fn canonicalize_detached(path: PathBuf) -> PathBuf {
    let fallback = path.clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let _ = std::thread::Builder::new().name("yori-mount-canon".into()).spawn(move || {
        let resolved = std::fs::canonicalize(&path).unwrap_or(path);
        let _ = tx.send(resolved);
    });
    tokio::time::timeout(CANONICALIZE_TIMEOUT, rx).await.ok().and_then(Result::ok).unwrap_or(fallback)
}

async fn execute(effect: SandboxEffect, session: &SandboxSession) -> Option<SandboxNotice> {
    match effect {
        SandboxEffect::PatchConfig(patch) => settled_state(session.patch_config(patch).await),
        SandboxEffect::Action(op) => settled_action(session.action(op).await),
        SandboxEffect::ResetDisk { expected_generation } => {
            settled_action(session.action_for_generation(SandboxOperation::ResetDisk, expected_generation).await)
        }
        SandboxEffect::AddMount { host_path, expected_generation } => {
            let path = match utf8_host_path(&host_path) {
                Ok(p) => p,
                Err(fb) => return Some(SandboxNotice::Discarded(fb)),
            };
            Some(match session.add_mount_for_generation(path, expected_generation).await {
                Ok(state) => SandboxNotice::Mounted { state: Box::new(state), host_path },
                Err(Error::Disconnected) => {
                    SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown))
                }
                Err(err) => SandboxNotice::Failed(err.to_string()),
            })
        }
        SandboxEffect::RemoveMount { guest_name, expected_host_path } => {
            settled_state(session.remove_mount(guest_name, Some(expected_host_path)).await)
        }
        SandboxEffect::CloneProject { host_path, expected_generation, expected_verified_key } => {
            let path = match utf8_host_path(&host_path) {
                Ok(p) => p,
                Err(fb) => return Some(SandboxNotice::Discarded(fb)),
            };
            Some(
                match session
                    .clone_project_for_target(path, None, expected_generation, expected_verified_key.clone())
                    .await
                {
                    Ok(cloned) => SandboxNotice::Cloned(Ok(cloned), expected_generation, expected_verified_key),
                    Err(Error::Disconnected) => {
                        SandboxNotice::CloneDisconnected(expected_generation, expected_verified_key)
                    }
                    Err(err) => SandboxNotice::Cloned(Err(err.to_string()), expected_generation, expected_verified_key),
                },
            )
        }
    }
}

fn utf8_host_path(path: &std::path::Path) -> Result<String, SandboxFeedback> {
    path.to_str().map(str::to_owned).ok_or(SandboxFeedback::InvalidFolderPath)
}

fn conn_nth(connection: Connection) -> u64 {
    match connection {
        Connection::Serving { nth } => nth,
        Connection::Lost => 0,
    }
}

fn settled_state(res: Result<SandboxState, Error>) -> Option<SandboxNotice> {
    Some(match res {
        Ok(state) => SandboxNotice::Settled(Some(Box::new(state))),
        Err(Error::Disconnected) => SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    })
}

fn settled_action(res: Result<u64, Error>) -> Option<SandboxNotice> {
    Some(match res {
        Ok(op_id) => SandboxNotice::Accepted(op_id),
        Err(Error::Disconnected) => SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::utf8_host_path;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    #[test]
    fn utf8_host_path_rejects_non_utf8_bytes_instead_of_sending_lossy_path() {
        let bad = Path::new(OsStr::from_bytes(b"/tmp/proj-\xff"));
        assert!(utf8_host_path(bad).is_err(), "non-UTF-8 host path must be rejected");
        assert_eq!(utf8_host_path(Path::new("/tmp/proj")).as_deref(), Ok("/tmp/proj"));
    }
}
