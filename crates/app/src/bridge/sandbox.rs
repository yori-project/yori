//! Serialized bridge worker for the local sandbox VM (M10j).
//!
//! All sandbox lifecycle and configuration mutations flow through one sequential
//! `mpsc` worker so Start, Stop, Restart, Reset, and config writes never overlap.
//! Blocking VM/download operations run on detached OS threads bridged via
//! `oneshot` so quitting `yori-app` never stalls Tokio runtime shutdown.
//! On unsupported hosts and idle Macs with sandbox disabled, no background
//! polling threads run.

mod identity;
mod ops;

use super::Notify;
use super::notice::Notice;
use crate::model::sandbox::{SandboxEffect, SandboxFeedback, SandboxNotice};
use identity::register_verified;
use ops::{
    handle_add_mount, handle_clone, handle_refresh, handle_repair_image, handle_reset, handle_restart,
    handle_save_config, handle_start, handle_stop,
};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use yori_client::{Client, Options};
use yori_sandbox::{RecipeKind, SandboxConfig, SandboxManager, SandboxPaths, SandboxPhase, SandboxStatus, host_recipe};

const WATCH_INTERVAL: Duration = Duration::from_secs(3);

struct CommandJob {
    effect: SandboxEffect,
    here: Option<Arc<Client>>,
    options: Options,
}

#[derive(Clone, PartialEq, Eq)]
struct LiveSnapshot {
    config: Option<SandboxConfig>,
    phase: SandboxPhase,
    pubkey: Option<String>,
    udp_addr: Option<String>,
    restart_needed: bool,
}

impl LiveSnapshot {
    fn of(config: Option<SandboxConfig>, status: &SandboxStatus) -> Self {
        Self {
            config,
            phase: status.phase.clone(),
            pubkey: status.endpoint.as_ref().map(|e| e.public_key.clone()),
            udp_addr: status.endpoint.as_ref().map(|e| e.udp_addr.clone()),
            restart_needed: status.restart_needed,
        }
    }

    fn needs_watch(&self) -> bool {
        self.config.as_ref().is_some_and(|c| c.enabled)
            || matches!(self.phase, SandboxPhase::Starting | SandboxPhase::Stopping | SandboxPhase::Running)
    }
}

struct WatchState {
    here: Option<Arc<Client>>,
    paths: Option<SandboxPaths>,
    last: Option<LiveSnapshot>,
}

/// Sequential sandbox worker owned by `bridge::run::Carrier`.
pub(super) struct SandboxWorker {
    tx: Option<mpsc::Sender<CommandJob>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl SandboxWorker {
    /// Start the single sequential sandbox worker task on supported hosts.
    pub(super) fn spawn(notify: Notify) -> Self {
        if !matches!(host_recipe(), RecipeKind::MacOsVirtualization) {
            return Self { tx: None, task: None };
        }
        let (tx, mut rx) = mpsc::channel::<CommandJob>(32);
        let task = tokio::spawn(async move {
            let mut watch = WatchState { here: None, paths: None, last: None };
            let mut tick = tokio::time::interval(WATCH_INTERVAL);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                let watching = watch.paths.is_some() && watch.last.as_ref().is_some_and(LiveSnapshot::needs_watch);
                tokio::select! {
                    maybe_job = rx.recv() => {
                        let Some(job) = maybe_job else { break };
                        let paths = sandbox_paths_for(&job.options);
                        watch.here = job.here.clone();
                        watch.paths = Some(paths.clone());
                        let notice = execute(job, paths, &notify).await;
                        watch.last = snapshot_from_notice(&notice, watch.last.as_ref());
                        notify.send(Notice::Sandbox(notice)).await;
                    }
                    _ = tick.tick(), if watching => {
                        if let Some(notice) = poll_detached_transition(&mut watch).await {
                            notify.send(Notice::Sandbox(notice)).await;
                        }
                    }
                }
            }
        });
        Self { tx: Some(tx), task: Some(task) }
    }

    /// Queue `effect` for sequential execution.
    pub(super) fn send(&self, effect: SandboxEffect, here: Option<Arc<Client>>, options: Options) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(CommandJob { effect, here, options });
        }
    }

    /// Abort the worker when the bridge shuts down.
    pub(super) fn shutdown(self) {
        drop(self.tx);
        if let Some(task) = self.task {
            task.abort();
        }
    }
}

/// Run a potentially long blocking operation on a detached OS thread so
/// `tokio::runtime::Runtime` drop on app exit never blocks waiting for it.
pub(super) async fn run_detached<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let (tx, rx) = oneshot::channel();
    std::thread::Builder::new()
        .name("yori-sandbox-op".into())
        .spawn(move || {
            let _ = tx.send(work());
        })
        .map_err(|e| format!("spawn sandbox worker thread: {e}"))?;
    rx.await.map_err(|_| "sandbox worker thread terminated unexpectedly".to_string())
}

pub(super) fn error_status(err: String, config: Option<SandboxConfig>) -> SandboxNotice {
    SandboxNotice::Status {
        config,
        status: SandboxStatus::error(err.clone()),
        verified_id: None,
        feedback: Some(SandboxFeedback::Error(err)),
    }
}

fn snapshot_from_notice(notice: &SandboxNotice, prev: Option<&LiveSnapshot>) -> Option<LiveSnapshot> {
    let prev_cfg = prev.and_then(|s| s.config.clone());
    match notice {
        SandboxNotice::Loaded { config, status, .. } | SandboxNotice::ConfigUpdated { config, status, .. } => {
            Some(LiveSnapshot::of(Some(config.clone()), status))
        }
        SandboxNotice::Status { config, status, .. } => Some(LiveSnapshot::of(config.clone().or(prev_cfg), status)),
        SandboxNotice::Cloned(_) | SandboxNotice::Progress(_) => prev.cloned(),
    }
}

async fn poll_detached_transition(watch: &mut WatchState) -> Option<SandboxNotice> {
    let paths = watch.paths.clone()?;
    let p_clone = paths.clone();
    let (config, mut status, problems) = run_detached(move || {
        let mgr = SandboxManager::for_host(p_clone);
        let (cfg, problems) = mgr.load_config();
        let st = mgr.status();
        (cfg, st, problems)
    })
    .await
    .ok()?;
    let snap = LiveSnapshot::of(Some(config.clone()), &status);
    if watch.last.as_ref() == Some(&snap) {
        return None;
    }
    watch.last = Some(snap);
    let (verified_id, reg_err) = match register_verified(&paths, watch.here.as_ref(), &config.name, &mut status).await {
        Ok(id) => (id, None),
        Err(err) => (None, Some(err)),
    };
    let feedback = reg_err.or_else(|| problems.into_iter().next()).map(SandboxFeedback::Error);
    Some(SandboxNotice::Status { config: Some(config), status, verified_id, feedback })
}

async fn execute(job: CommandJob, paths: SandboxPaths, notify: &Notify) -> SandboxNotice {
    match job.effect {
        SandboxEffect::Refresh => handle_refresh(paths, job.here).await,
        SandboxEffect::SaveConfig(cfg) => handle_save_config(paths, cfg).await,
        SandboxEffect::Start(cfg) => handle_start(paths, cfg, job.here, job.options, notify).await,
        SandboxEffect::Stop(cfg) => handle_stop(paths, cfg).await,
        SandboxEffect::Restart(_) => handle_restart(paths, job.here, job.options, notify).await,
        SandboxEffect::ResetDisk => handle_reset(paths, job.here, notify).await,
        SandboxEffect::RepairImage => handle_repair_image(paths, notify).await,
        SandboxEffect::AddMount { config, host_path } => handle_add_mount(paths, config, host_path).await,
        SandboxEffect::CloneProject { host_path } => handle_clone(paths, host_path, notify).await,
    }
}

fn sandbox_paths_for(options: &Options) -> SandboxPaths {
    let app = crate::paths::Paths::from_env();
    SandboxPaths {
        yori_home: options.home.clone(),
        app_home: app.app_home,
        config_home: app.config,
        user_home: app.home,
    }
}
