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
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use yori_client::{Client, Connection, ConnectionTold, Error, SandboxNews};

const WATCH_RETRY_DELAY: Duration = Duration::from_secs(3);

/// Serialized FIFO worker queue for sandbox mutations against the local daemon.
pub(super) struct Queue {
    tx: mpsc::UnboundedSender<(Arc<Client>, SandboxEffect)>,
}

impl Queue {
    pub(super) fn start(notify: Notify, tasks: &mut Vec<tokio::task::JoinHandle<()>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(Arc<Client>, SandboxEffect)>();
        tasks.push(tokio::spawn(async move {
            while let Some((client, effect)) = rx.recv().await {
                if let Some(notice) = execute(effect, &client).await {
                    notify.send(Notice::Sandbox(notice)).await;
                }
            }
        }));
        Self { tx }
    }

    pub(super) fn send(&self, client: Arc<Client>, effect: SandboxEffect) {
        let _ = self.tx.send((client, effect));
    }
}

/// Watch the local daemon's live sandbox state until the client closes.
/// Follows `bridge/setup.rs::told`: distinguishes transient connection errors
/// from an older daemon lacking `sandbox`, retries request-level failures on a
/// short backoff without deadlocking on an already-connected socket, and
/// retries on reconnect so daemon restarts or upgrades restore sandbox
/// management without restarting the app.
pub(super) async fn watch(client: Arc<Client>, notify: Notify) {
    let mut connection = client.connection();
    loop {
        let before = connection.now();
        match client.watch_sandbox().await {
            Ok(mut news) => {
                if !matches!(before, Connection::Serving { .. }) || connection.now() != before {
                    notify.send(Notice::Sandbox(SandboxNotice::Unavailable("reconnecting to daemon".into()))).await;
                    continue;
                }
                if !stream_until_reconnect(&mut news, &mut connection, before, &notify).await {
                    return;
                }
            }
            Err(err) => {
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
) -> bool {
    loop {
        tokio::select! {
            biased;
            conn = connection.next() => match conn {
                None => return false,
                Some(c) if c == attached => continue,
                Some(Connection::Lost) => {
                    notify.send(Notice::Sandbox(SandboxNotice::Unavailable("disconnected from daemon".into()))).await;
                    return true;
                }
                Some(_) => {
                    notify.send(Notice::Sandbox(SandboxNotice::Unavailable("reconnecting to daemon".into()))).await;
                    return true;
                }
            },
            state = news.next() => match state {
                Some(s) => {
                    if connection.now() != attached {
                        notify
                            .send(Notice::Sandbox(SandboxNotice::Unavailable("reconnecting to daemon".into())))
                            .await;
                        return true;
                    }
                    notify.send(Notice::Sandbox(SandboxNotice::State(Box::new((*s).clone())))).await;
                }
                None => return false,
            },
        }
    }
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
            connection.next().await.is_some()
        }
        Error::Disconnected => {
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable("disconnected from daemon".into()))).await;
            connection.next().await.is_some()
        }
        why => {
            tracing::debug!("sandbox state isn't known yet: {why}");
            notify.send(Notice::Sandbox(SandboxNotice::Unavailable(why.to_string()))).await;
            wait_retry_or_reconnect(connection, WATCH_RETRY_DELAY).await
        }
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
