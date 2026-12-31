//! Thin bridge forwarding sandbox watch and lifecycle RPCs to the local
//! `yori-daemon` via `yori-client` (Phase 1). No VM supervision or disk/config
//! persistence happens in `yori-app`.
//!
//! All mutating effects run strictly in FIFO order on one worker task so
//! overlapping config writes and lifecycle actions never reorder, while live
//! state snapshots flow exclusively through the single ordered `watch` stream.

use super::Notify;
use super::notice::Notice;
use crate::model::sandbox::{SandboxConfig, SandboxEffect, SandboxNotice, SandboxOperation, SandboxState};
use std::sync::Arc;
use tokio::sync::mpsc;
use yori_client::{Client, Error};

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
pub(super) async fn watch(client: Arc<Client>, notify: Notify) {
    if !client.supports_sandbox() {
        notify
            .send(Notice::Sandbox(SandboxNotice::Unsupported(
                "update this machine's Yori daemon to manage its sandbox".into(),
            )))
            .await;
        return;
    }
    let mut news = match client.watch_sandbox().await {
        Ok(n) => n,
        Err(err) => {
            notify.send(Notice::Sandbox(SandboxNotice::Unsupported(err.to_string()))).await;
            return;
        }
    };
    while let Some(state) = news.next().await {
        notify.send(Notice::Sandbox(SandboxNotice::State(Box::new((*state).clone())))).await;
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
        SandboxEffect::SaveConfig(cfg) => settled_state(client.sandbox_save_config(cfg).await),
        SandboxEffect::Start(cfg) => save_and_start(client, cfg).await,
        SandboxEffect::Stop(cfg) => save_and_stop(client, cfg).await,
        SandboxEffect::Action(op) => settled_action(client.sandbox_action(op).await),
        SandboxEffect::AddMount { host_path } => {
            settled_state(client.sandbox_add_mount(host_path.to_string_lossy().into_owned()).await)
        }
        SandboxEffect::RemoveMount { guest_name } => settled_state(client.sandbox_remove_mount(guest_name).await),
        SandboxEffect::CloneProject { host_path } => {
            let path = host_path.to_string_lossy().into_owned();
            Some(SandboxNotice::Cloned(client.sandbox_clone_project(path, None).await.map_err(|e| e.to_string())))
        }
    }
}

async fn save_and_start(client: &Client, cfg: SandboxConfig) -> Option<SandboxNotice> {
    if let Err(err) = client.sandbox_save_config(cfg).await {
        return Some(SandboxNotice::Failed(err.to_string()));
    }
    settled_action(client.sandbox_action(SandboxOperation::Start).await)
}

/// Always attempt to shut down a running sandbox even if persisting `enabled = false`
/// fails (for example when the config directory is temporarily unwritable).
async fn save_and_stop(client: &Client, cfg: SandboxConfig) -> Option<SandboxNotice> {
    let save_err = client.sandbox_save_config(cfg).await.err();
    if let Err(stop_err) = client.sandbox_action(SandboxOperation::Stop).await {
        return Some(SandboxNotice::Failed(stop_err.to_string()));
    }
    match save_err {
        Some(e) => Some(SandboxNotice::Failed(format!("stopping sandbox, but saving settings failed: {e}"))),
        None => Some(SandboxNotice::Settled(None)),
    }
}

fn settled_state(res: Result<SandboxState, Error>) -> Option<SandboxNotice> {
    Some(match res {
        Ok(state) => SandboxNotice::Settled(Some(Box::new(state))),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    })
}

fn settled_action<T>(res: Result<T, Error>) -> Option<SandboxNotice> {
    Some(match res {
        Ok(_) => SandboxNotice::Settled(None),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    })
}
