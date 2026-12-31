//! Lifecycle and configuration operation handlers executed sequentially by
//! [`super::SandboxWorker`].

use super::identity::{register_verified, resolve_host_identity};
use super::{error_status, run_detached};
use crate::bridge::Notify;
use crate::bridge::notice::Notice;
use crate::model::machines::MachineId;
use crate::model::sandbox::{SandboxFeedback, SandboxNotice};
use std::path::PathBuf;
use std::sync::Arc;
use yori_client::{Client, Options};
use yori_sandbox::{
    SandboxConfig, SandboxManager, SandboxPaths, SandboxProgress, SandboxStatus, load_persisted_identity,
};

fn emit_progress(notify: &Notify, progress: SandboxProgress) {
    notify.try_send(Notice::Sandbox(SandboxNotice::Progress(progress)));
}

pub(super) async fn handle_refresh(paths: SandboxPaths, here: Option<Arc<Client>>) -> SandboxNotice {
    let p_clone = paths.clone();
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(p_clone);
        let (config, problems) = mgr.load_config();
        let status = mgr.status();
        (config, status, problems)
    })
    .await;
    match res {
        Ok((config, mut status, mut problems)) => {
            let verified_id = match register_verified(&paths, here.as_ref(), &config.name, &mut status).await {
                Ok(id) => id,
                Err(err) => {
                    problems.push(err);
                    None
                }
            };
            SandboxNotice::Loaded { config, status, verified_id, problems }
        }
        Err(e) => error_status(e, None),
    }
}

pub(super) async fn handle_save_config(paths: SandboxPaths, cfg: SandboxConfig) -> SandboxNotice {
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(paths);
        let saved = mgr.save_config(&cfg);
        let status = mgr.status();
        (cfg, status, saved)
    })
    .await;
    match res {
        Ok((config, status, Ok(()))) => {
            let feedback = status.restart_needed.then_some(SandboxFeedback::RestartToApply);
            SandboxNotice::ConfigUpdated { config, status, feedback }
        }
        Ok((config, status, Err(e))) => {
            SandboxNotice::ConfigUpdated { config, status, feedback: Some(SandboxFeedback::Error(e.to_string())) }
        }
        Err(e) => error_status(e, None),
    }
}

pub(super) async fn handle_start(
    paths: SandboxPaths,
    cfg: SandboxConfig,
    here: Option<Arc<Client>>,
    options: Options,
    notify: &Notify,
) -> SandboxNotice {
    emit_progress(notify, SandboxProgress::indeterminate("Checking host daemon identity…"));
    let host = match resolve_host_identity(here.as_ref(), &options).await {
        Ok(h) => h,
        Err(err) => return error_status(err, None),
    };
    let p_clone = paths.clone();
    let progress_notify = notify.clone();
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(p_clone);
        let mut on_progress = |p: SandboxProgress| emit_progress(&progress_notify, p);
        match mgr.start_with_progress(&cfg, &host, &mut on_progress) {
            Ok(status) => (cfg, Ok(status)),
            Err(e) => (mgr.load_config().0, Err((mgr.status(), e.to_string()))),
        }
    })
    .await;

    match res {
        Ok((cfg, Ok(mut status))) => {
            emit_progress(notify, SandboxProgress::indeterminate("Pairing sandbox with this Mac…"));
            finish_verified_start(paths, cfg, here.as_ref(), &mut status).await
        }
        Ok((persisted_cfg, Err((live_status, err)))) => SandboxNotice::Status {
            config: Some(persisted_cfg),
            status: live_status,
            verified_id: None,
            feedback: Some(SandboxFeedback::Error(err)),
        },
        Err(e) => error_status(e, None),
    }
}

async fn finish_verified_start(
    paths: SandboxPaths,
    cfg: SandboxConfig,
    here: Option<&Arc<Client>>,
    status: &mut SandboxStatus,
) -> SandboxNotice {
    let verified_id = match register_verified(&paths, here, &cfg.name, status).await {
        Ok(id) => id,
        Err(err) => {
            let persisted = run_detached(move || SandboxManager::for_host(paths).load_config().0).await.ok();
            return SandboxNotice::Status {
                config: persisted,
                status: status.clone(),
                verified_id: None,
                feedback: Some(SandboxFeedback::Error(err)),
            };
        }
    };
    let save_cfg = cfg.clone();
    let saved = run_detached(move || SandboxManager::for_host(paths).save_config(&save_cfg).map_err(|e| e.to_string()))
        .await
        .and_then(|r| r);
    match saved {
        Ok(()) => SandboxNotice::Status {
            config: Some(cfg),
            status: status.clone(),
            verified_id,
            feedback: Some(SandboxFeedback::Running),
        },
        Err(err) => SandboxNotice::Status {
            config: Some(cfg),
            status: status.clone(),
            verified_id,
            feedback: Some(SandboxFeedback::Error(err)),
        },
    }
}

pub(super) async fn handle_stop(paths: SandboxPaths, cfg: SandboxConfig) -> SandboxNotice {
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(paths);
        let _ = mgr.save_config(&cfg);
        (cfg, mgr.stop().map_err(|e| (mgr.status(), e.to_string())))
    })
    .await;
    match res {
        Ok((cfg, Ok(status))) => SandboxNotice::Status {
            config: Some(cfg),
            status,
            verified_id: None,
            feedback: Some(SandboxFeedback::Stopped),
        },
        Ok((cfg, Err((live_status, err)))) => SandboxNotice::Status {
            config: Some(cfg),
            status: live_status,
            verified_id: None,
            feedback: Some(SandboxFeedback::Error(err)),
        },
        Err(e) => error_status(e, None),
    }
}

pub(super) async fn handle_restart(
    paths: SandboxPaths,
    here: Option<Arc<Client>>,
    options: Options,
    notify: &Notify,
) -> SandboxNotice {
    let p_clone = paths.clone();
    let (mut latest_cfg, problems) = match run_detached(move || SandboxManager::for_host(p_clone).load_config()).await {
        Ok(loaded) => loaded,
        Err(e) => return error_status(e, None),
    };
    if let Some(problem) = problems.into_iter().next() {
        return error_status(problem, Some(latest_cfg));
    }
    emit_progress(notify, SandboxProgress::indeterminate("Stopping sandbox…"));
    let mut stop_cfg = latest_cfg.clone();
    stop_cfg.enabled = false;
    let stopped = handle_stop(paths.clone(), stop_cfg).await;
    if let SandboxNotice::Status { feedback: Some(SandboxFeedback::Error(_)), .. } = stopped {
        return stopped;
    }
    latest_cfg.enabled = true;
    handle_start(paths, latest_cfg, here, options, notify).await
}

pub(super) async fn handle_reset(paths: SandboxPaths, here: Option<Arc<Client>>, notify: &Notify) -> SandboxNotice {
    emit_progress(notify, SandboxProgress::indeterminate("Stopping sandbox…"));
    let p_stop = paths.clone();
    if let Err(err) =
        run_detached(move || SandboxManager::for_host(p_stop).stop().map_err(|e| e.to_string())).await.and_then(|r| r)
    {
        return error_status(err, None);
    }
    emit_progress(notify, SandboxProgress::indeterminate("Removing previous pairing…"));
    if let Err(err) = forget_previous_pairing(&paths, here.as_ref()).await {
        return error_status(err, None);
    }
    emit_progress(notify, SandboxProgress::indeterminate("Resetting sandbox disk…"));
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(paths);
        let (mut cfg, _) = mgr.load_config();
        cfg.enabled = false;
        if let Err(e) = mgr.save_config(&cfg) {
            return (cfg, Err(e.to_string()));
        }
        (cfg, mgr.reset().map_err(|e| e.to_string()))
    })
    .await;
    match res {
        Ok((cfg, Ok(status))) => SandboxNotice::Status {
            config: Some(cfg),
            status,
            verified_id: None,
            feedback: Some(SandboxFeedback::DiskReset),
        },
        Ok((cfg, Err(err))) => error_status(err, Some(cfg)),
        Err(e) => error_status(e, None),
    }
}

async fn forget_previous_pairing(paths: &SandboxPaths, here: Option<&Arc<Client>>) -> Result<(), String> {
    let Some(id) = load_persisted_identity(paths) else {
        return Ok(());
    };
    let Some(client) = here else {
        return Err("host daemon is unavailable; reconnect before resetting paired sandbox identity".into());
    };
    let paired = client.machines().await.map_err(|e| format!("check paired machines before reset: {e}"))?;
    if !paired.iter().any(|m| MachineId::of(&m.fingerprint).as_str() == id.fingerprint) {
        return Ok(());
    }
    client.forget(&id.fingerprint).await.map_err(|e| format!("could not forget previous sandbox pairing: {e}"))
}

pub(super) async fn handle_repair_image(paths: SandboxPaths, notify: &Notify) -> SandboxNotice {
    let progress_notify = notify.clone();
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(paths);
        let mut on_progress = |p: SandboxProgress| emit_progress(&progress_notify, p);
        mgr.repair_base_image_with_progress(&mut on_progress).map_err(|e| Box::new((mgr.status(), e.to_string())))
    })
    .await;
    match res {
        Ok(Ok(status)) => SandboxNotice::Status {
            config: None,
            status,
            verified_id: None,
            feedback: Some(SandboxFeedback::ImageRepaired),
        },
        Ok(Err(boxed)) => {
            let (live_status, err) = *boxed;
            SandboxNotice::Status {
                config: None,
                status: live_status,
                verified_id: None,
                feedback: Some(SandboxFeedback::Error(err)),
            }
        }
        Err(e) => error_status(e, None),
    }
}

pub(super) async fn handle_add_mount(
    paths: SandboxPaths,
    mut config: SandboxConfig,
    host_path: PathBuf,
) -> SandboxNotice {
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(paths.clone());
        let feedback = match config.add_mount(host_path, &paths) {
            Ok(spec) => match mgr.save_config(&config) {
                Ok(()) => SandboxFeedback::Mounted { guest_name: spec.guest_name },
                Err(e) => SandboxFeedback::Error(e.to_string()),
            },
            Err(e) => SandboxFeedback::Error(e.to_string()),
        };
        let status = mgr.status();
        (config, status, feedback)
    })
    .await;
    match res {
        Ok((config, status, feedback)) => SandboxNotice::ConfigUpdated { config, status, feedback: Some(feedback) },
        Err(e) => error_status(e, None),
    }
}

pub(super) async fn handle_clone(paths: SandboxPaths, host_path: PathBuf, notify: &Notify) -> SandboxNotice {
    emit_progress(notify, SandboxProgress::indeterminate("Cloning project into sandbox…"));
    let res = run_detached(move || {
        let mgr = SandboxManager::for_host(paths);
        mgr.clone_project(&host_path, None).map_err(|e| e.to_string())
    })
    .await;
    match res {
        Ok(outcome) => SandboxNotice::Cloned(outcome),
        Err(e) => SandboxNotice::Cloned(Err(e)),
    }
}
