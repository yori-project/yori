//! Thin bridge forwarding sandbox watch and lifecycle RPCs to the local
//! `yori-daemon` via `yori-client` (Phase 1). No VM supervision or disk/config
//! persistence happens in `yori-app`.
//!
//! All mutating effects run strictly in FIFO order on one worker task so
//! overlapping config writes and lifecycle actions never reorder, while live
//! state snapshots flow exclusively through the single ordered `watch` stream.

use super::Notify;
use super::notice::Notice;
use crate::model::sandbox::{SandboxEffect, SandboxNotice, SandboxOperation, SandboxState};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use yori_client::{Client, Connection, ConnectionTold, Error, SandboxNews};

const WATCH_RETRY_DELAY: Duration = Duration::from_secs(3);

/// Shared active connection tracked by `watch` so queued mutations only execute
/// against the exact daemon connection whose authoritative snapshot enabled them.
pub(super) type ActiveConnection = Arc<Mutex<Option<Connection>>>;

/// Serialized FIFO worker queue for sandbox mutations against the local daemon.
pub(super) struct Queue {
    tx: mpsc::UnboundedSender<(Arc<Client>, SandboxEffect, Option<Connection>)>,
    active: ActiveConnection,
}

impl Queue {
    pub(super) fn start(notify: Notify, tasks: &mut Vec<tokio::task::JoinHandle<()>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(Arc<Client>, SandboxEffect, Option<Connection>)>();
        let active: ActiveConnection = Arc::new(Mutex::new(None));
        let worker_active = active.clone();
        tasks.push(tokio::spawn(async move {
            while let Some((client, effect, origin)) = rx.recv().await {
                let current = *worker_active.lock().unwrap();
                let still_valid = origin.is_some() && current == origin && Some(client.connection().now()) == origin;
                if !still_valid {
                    notify
                        .send(Notice::Sandbox(SandboxNotice::Failed(
                            "daemon reconnected before sandbox action ran".into(),
                        )))
                        .await;
                    continue;
                }
                if let Some(notice) = execute(effect, &client).await {
                    notify.send(Notice::Sandbox(notice)).await;
                }
            }
        }));
        Self { tx, active }
    }

    pub(super) fn active_connection(&self) -> ActiveConnection {
        self.active.clone()
    }

    pub(super) fn send(&self, client: Arc<Client>, effect: SandboxEffect) {
        let origin = *self.active.lock().unwrap();
        let _ = self.tx.send((client, effect, origin));
    }
}

/// Watch the local daemon's live sandbox state until the client closes.
/// Follows `bridge/setup.rs::told`: distinguishes transient connection errors
/// from an older daemon lacking `sandbox`, retries request-level failures on a
/// short backoff without deadlocking on an already-connected socket, and
/// retries on reconnect so daemon restarts or upgrades restore sandbox
/// management without restarting the app.
pub(super) async fn watch(client: Arc<Client>, notify: Notify, active: ActiveConnection) {
    let mut connection = client.connection();
    loop {
        let before = connection.now();
        match client.watch_sandbox().await {
            Ok(mut news) => {
                if !matches!(before, Connection::Serving { .. }) || connection.now() != before {
                    *active.lock().unwrap() = None;
                    notify.send(Notice::Sandbox(SandboxNotice::Unavailable("reconnecting to daemon".into()))).await;
                    continue;
                }
                if !stream_until_reconnect(&mut news, &mut connection, before, &notify, &active).await {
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

async fn stream_until_reconnect(
    news: &mut SandboxNews,
    connection: &mut ConnectionTold,
    attached: Connection,
    notify: &Notify,
    active: &ActiveConnection,
) -> bool {
    loop {
        tokio::select! {
            biased;
            conn = connection.next() => {
                if let Some(keep_watching) = handle_stream_conn_change(conn, attached, notify, active).await {
                    return keep_watching;
                }
            }
            state = news.next() => {
                if let Some(keep_watching) = handle_stream_snapshot(state, connection, attached, notify, active).await {
                    return keep_watching;
                }
            }
        }
    }
}

async fn handle_stream_conn_change(
    conn: Option<Connection>,
    attached: Connection,
    notify: &Notify,
    active: &ActiveConnection,
) -> Option<bool> {
    match conn {
        None => {
            *active.lock().unwrap() = None;
            notify.send(Notice::Sandbox(SandboxNotice::WatchStopped("daemon connection closed".into()))).await;
            Some(false)
        }
        Some(c) if c == attached => None,
        Some(Connection::Lost) => {
            *active.lock().unwrap() = None;
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable("disconnected from daemon".into()))).await;
            Some(true)
        }
        Some(_) => {
            *active.lock().unwrap() = None;
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable("reconnecting to daemon".into()))).await;
            Some(true)
        }
    }
}

async fn handle_stream_snapshot(
    state: Option<Arc<SandboxState>>,
    connection: &ConnectionTold,
    attached: Connection,
    notify: &Notify,
    active: &ActiveConnection,
) -> Option<bool> {
    let Some(s) = state else {
        *active.lock().unwrap() = None;
        notify.send(Notice::Sandbox(SandboxNotice::WatchStopped("sandbox watch stream closed".into()))).await;
        return Some(false);
    };
    if connection.now() != attached {
        *active.lock().unwrap() = None;
        notify.send(Notice::Sandbox(SandboxNotice::Unavailable("reconnecting to daemon".into()))).await;
        return Some(true);
    }
    *active.lock().unwrap() = Some(attached);
    notify.send(Notice::Sandbox(SandboxNotice::State(Box::new((*s).clone())))).await;
    None
}

async fn handle_watch_error(err: Error, connection: &mut ConnectionTold, notify: &Notify) -> bool {
    match err {
        Error::Closed | Error::Refused(_) | Error::NotTrusted(_) => {
            notify
                .send(Notice::Sandbox(SandboxNotice::WatchStopped(
                    "sandbox controls unavailable on this connection".into(),
                )))
                .await;
            false
        }
        Error::Unsupported(why) => {
            notify.send(Notice::Sandbox(SandboxNotice::Unsupported(why))).await;
            wait_for_reconnect_or_stop(connection, notify).await
        }
        Error::Disconnected => {
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable("disconnected from daemon".into()))).await;
            wait_for_reconnect_or_stop(connection, notify).await
        }
        why => {
            tracing::debug!("sandbox state isn't known yet: {why}");
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable(why.to_string()))).await;
            if wait_retry_or_reconnect(connection, WATCH_RETRY_DELAY).await {
                true
            } else {
                notify.send(Notice::Sandbox(SandboxNotice::WatchStopped("daemon connection closed".into()))).await;
                false
            }
        }
    }
}

async fn wait_for_reconnect_or_stop(connection: &mut ConnectionTold, notify: &Notify) -> bool {
    if connection.next().await.is_some() {
        true
    } else {
        notify.send(Notice::Sandbox(SandboxNotice::WatchStopped("daemon connection closed".into()))).await;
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
        notify.send(Notice::Sandbox(SandboxNotice::Failed("not connected to this machine's daemon".into()))).await;
    }));
}

async fn execute(effect: SandboxEffect, client: &Client) -> Option<SandboxNotice> {
    match effect {
        SandboxEffect::PatchConfig(patch) => settled_state(client.sandbox_patch_config(patch).await),
        SandboxEffect::Action(op) => settled_action(client.sandbox_action(op).await),
        SandboxEffect::ResetDisk { expected_generation } => {
            settled_action(client.sandbox_action_for_generation(SandboxOperation::ResetDisk, expected_generation).await)
        }
        SandboxEffect::AddMount { host_path } => {
            let path = host_path.to_string_lossy().into_owned();
            Some(match client.sandbox_add_mount(path).await {
                Ok(state) => SandboxNotice::Mounted { state: Box::new(state), host_path },
                Err(err) => SandboxNotice::Failed(err.to_string()),
            })
        }
        SandboxEffect::RemoveMount { guest_name } => settled_state(client.sandbox_remove_mount(guest_name).await),
        SandboxEffect::CloneProject { host_path } => {
            let path = host_path.to_string_lossy().into_owned();
            Some(SandboxNotice::Cloned(client.sandbox_clone_project(path, None).await.map_err(|e| e.to_string())))
        }
    }
}

fn settled_state(res: Result<SandboxState, Error>) -> Option<SandboxNotice> {
    Some(match res {
        Ok(state) => SandboxNotice::Settled(Some(Box::new(state))),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    })
}

fn settled_action(res: Result<u64, Error>) -> Option<SandboxNotice> {
    Some(match res {
        Ok(op_id) => SandboxNotice::Accepted(op_id),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    })
}
