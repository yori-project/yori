//! Thin bridge forwarding sandbox watch and lifecycle RPCs to the local
//! `yori-daemon` via `yori-client` (Phase 1). No VM supervision or disk/config
//! persistence happens in `yori-app`.

use super::Notify;
use super::notice::Notice;
use crate::model::sandbox::{SandboxConfig, SandboxEffect, SandboxNotice, SandboxOperation, SandboxState};
use std::sync::Arc;
use yori_client::{Client, Error};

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

/// Dispatch one sandbox RPC against the local daemon on a background task.
pub(super) fn run(
    effect: SandboxEffect,
    here: &Arc<Client>,
    notify: &Notify,
    tasks: &mut Vec<tokio::task::JoinHandle<()>>,
) {
    let client = here.clone();
    let notify = notify.clone();
    tasks.push(tokio::spawn(async move {
        if let Some(notice) = execute(effect, &client).await {
            notify.send(Notice::Sandbox(notice)).await;
        }
    }));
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
        SandboxEffect::SaveConfig(cfg) => Some(state_notice(client.sandbox_save_config(cfg).await)),
        SandboxEffect::Start(cfg) => save_and_act(client, cfg, SandboxOperation::Start).await,
        SandboxEffect::Stop(cfg) => save_and_act(client, cfg, SandboxOperation::Stop).await,
        SandboxEffect::Action(op) => action_notice(client.sandbox_action(op).await),
        SandboxEffect::AddMount { host_path } => {
            Some(state_notice(client.sandbox_add_mount(host_path.to_string_lossy().into_owned()).await))
        }
        SandboxEffect::RemoveMount { guest_name } => Some(state_notice(client.sandbox_remove_mount(guest_name).await)),
        SandboxEffect::CloneProject { host_path } => {
            let path = host_path.to_string_lossy().into_owned();
            Some(SandboxNotice::Cloned(client.sandbox_clone_project(path, None).await.map_err(|e| e.to_string())))
        }
    }
}

async fn save_and_act(client: &Client, cfg: SandboxConfig, op: SandboxOperation) -> Option<SandboxNotice> {
    if let Err(err) = client.sandbox_save_config(cfg).await {
        return Some(SandboxNotice::Failed(err.to_string()));
    }
    action_notice(client.sandbox_action(op).await)
}

fn state_notice(res: Result<SandboxState, Error>) -> SandboxNotice {
    match res {
        Ok(state) => SandboxNotice::State(Box::new(state)),
        Err(err) => SandboxNotice::Failed(err.to_string()),
    }
}

fn action_notice(res: Result<u64, Error>) -> Option<SandboxNotice> {
    res.err().map(|err| SandboxNotice::Failed(err.to_string()))
}
