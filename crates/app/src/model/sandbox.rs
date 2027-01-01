//! Model state, effects, notices, and UI hit targets for the daemon-hosted local sandbox.

use crate::model::machines::MachineId;
use serde::{Deserialize, Serialize};
pub use yori_client::SandboxCloned;
pub use yori_client::sandbox::{
    Config as SandboxConfig, ConfigPatch as SandboxConfigPatch, Format as SandboxFormat, Mount as SandboxMount,
    NetworkMode, OperationKind as SandboxOperation, OperationOutcome, Phase as SandboxPhase,
    Progress as SandboxProgress, ProgressStage, Recipe as SandboxRecipe, ResourceMode, State as SandboxState,
};
use yori_proto::keeping::OrUnknown;

#[path = "sandbox_legacy.rs"]
mod legacy;
#[path = "sandbox_protocol.rs"]
mod protocol;
pub use protocol::{SandboxCloneTarget, SandboxEffect, SandboxFeedback, SandboxHit, SandboxMountTarget, SandboxNotice};

/// How `This machine` and the local sandbox appear in the sidebar (`layout.json`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostVisibility {
    /// Show both `This machine` and the sandbox in the sidebar.
    #[default]
    Both,
    /// Hide `This machine` while the sandbox is running; sandbox is the default.
    SandboxOnly,
}

/// Live sandbox state held by [`crate::model::workspace::Workspace`].
#[derive(Debug, Clone)]
pub struct SandboxModel {
    /// Platform VM recipe reported by the local daemon.
    pub recipe: SandboxRecipe,
    /// Whether the local daemon's host recipe supports running sandbox VMs.
    pub supported: bool,
    /// Current persisted/edited sandbox configuration from the daemon.
    pub config: SandboxConfig,
    /// Device-local sidebar visibility choice (`Both` or `SandboxOnly`).
    pub visibility: HostVisibility,
    /// True once `visibility` was saved in `layout.json` or migrated from `sandbox.toml`.
    pub visibility_explicit: bool,
    /// Live VM supervisor and base-image phase.
    pub phase: SandboxPhase,
    /// Active monotonic sandbox instance generation reported by the daemon.
    pub generation: Option<u64>,
    /// Active lifecycle operation reported by the daemon, if any.
    pub active_operation: Option<SandboxOperation>,
    /// Live diagnostic detail from the daemon.
    pub detail: String,
    /// True when config changed a boot-time option requiring VM restart.
    pub restart_needed: bool,
    /// Host-verified [`MachineId`] of the local sandbox VM (cached for OSC 52).
    pub verified_id: Option<MachineId>,
    /// Verified [`MachineId`] for the current live generation (for `SandboxOnly` routing).
    pub live_verified_id: Option<MachineId>,
    /// True once `verified_id` (including explicit `None`) is authoritative.
    pub id_authoritative: bool,
    /// True while a lifecycle or mount/clone operation is running.
    pub busy: bool,
    /// True while the inline destructive disk-reset confirmation is open.
    pub confirm_reset: bool,
    /// Generation captured when the disk-reset confirmation prompt was opened.
    pub confirm_reset_generation: Option<u64>,
    /// Latest structured feedback shown at the foot of the sandbox card.
    pub feedback: Option<SandboxFeedback>,
    /// Originating `(generation, verified_key)` for `Mounted` / `Cloned` feedback.
    pub feedback_target: Option<(Option<u64>, Option<String>)>,
    /// Discarded-request feedback preserved across transient watch errors until recovery.
    pub pending_discarded_feedback: Option<SandboxFeedback>,
    /// Originating `(generation, verified_key)` for deferred `Cloned` feedback.
    pub pending_discarded_target: Option<(Option<u64>, Option<String>)>,
    /// Last daemon-reported `problems[0]` copied into `feedback`.
    pub last_problem: Option<String>,
    /// Live progress while starting, downloading, verifying, stopping, or resetting.
    pub progress: Option<SandboxProgress>,
    /// Last operation ID whose completion was already turned into feedback.
    pub seen_operation_id: u64,
    /// Last operation outcome turned into feedback across reconnects.
    pub last_seen_operation: Option<OperationOutcome>,
    /// Lifecycle operation ID accepted by the daemon not yet seen on watch.
    pub pending_operation_id: Option<u64>,
    /// True once at least one authoritative daemon sandbox snapshot has arrived.
    pub snapshot_received: bool,
    /// Last authoritative snapshot pushed by the daemon.
    pub last_authoritative: Option<SandboxState>,
    /// Active watch stream epoch (0 when disconnected or not yet attached).
    pub connection_epoch: u64,
    /// Highest local daemon `Connection::Serving { nth }` reconciled by sandbox watch.
    pub watch_conn_nth: u64,
    /// True after a newer `Serving { nth }` until its `Connected(epoch > 0, nth)` arrives.
    pub awaiting_connection_epoch: bool,
    /// In-flight mutating sandbox RPCs on the FIFO bridge worker.
    pub pending_rpcs: usize,
    /// In-flight RPCs queued before a disconnect whose replies are discarded.
    pub stale_pending_rpcs: usize,
    /// Latest `WatchSandbox` snapshot received while `pending_rpcs > 0`.
    pub pending_watch_state: Option<SandboxState>,
    /// Highest daemon-assigned `state_rev` seen so far.
    pub last_state_rev: u64,
    /// Effective CPU ceiling resolved by the daemon or running supervisor.
    pub effective_cpus: u32,
    /// Effective RAM ceiling in MiB resolved by the daemon or running supervisor.
    pub effective_memory_mib: u64,
    /// Current dynamic memory balloon target in MiB, when active.
    pub target_memory_mib: Option<u64>,
    /// Live network policy currently enforced by the running VM supervisor, when known.
    pub effective_network: Option<NetworkMode>,
    /// True once initial startup no longer waits on a daemon sandbox snapshot.
    pub initial_loaded: bool,
    /// True when startup deferred opening a fallback host shell in `SandboxOnly`.
    pub deferred_default_shell: bool,
    /// True once the sandbox watch exited terminally (`WatchStopped`).
    pub watch_stopped: bool,
    /// True when `Unsupported` temporarily hid a previously supported host.
    pub restore_supported: bool,
}

impl Default for SandboxModel {
    fn default() -> Self {
        let supported = cfg!(all(target_os = "macos", target_arch = "aarch64"));
        Self {
            recipe: if supported { SandboxRecipe::MacOsVirtualization } else { SandboxRecipe::Unsupported },
            supported,
            config: legacy::default_config(),
            visibility: HostVisibility::Both,
            visibility_explicit: false,
            phase: if supported { SandboxPhase::Off } else { SandboxPhase::Unsupported },
            generation: None,
            active_operation: None,
            detail: String::new(),
            restart_needed: false,
            verified_id: None,
            live_verified_id: None,
            id_authoritative: false,
            busy: false,
            confirm_reset: false,
            confirm_reset_generation: None,
            feedback: None,
            feedback_target: None,
            pending_discarded_feedback: None,
            pending_discarded_target: None,
            last_problem: None,
            progress: None,
            seen_operation_id: 0,
            last_seen_operation: None,
            pending_operation_id: None,
            snapshot_received: false,
            last_authoritative: None,
            connection_epoch: 0,
            watch_conn_nth: 0,
            awaiting_connection_epoch: false,
            pending_rpcs: 0,
            stale_pending_rpcs: 0,
            pending_watch_state: None,
            last_state_rev: 0,
            effective_cpus: 0,
            effective_memory_mib: 0,
            target_memory_mib: None,
            effective_network: None,
            initial_loaded: true,
            deferred_default_shell: false,
            watch_stopped: false,
            restore_supported: false,
        }
    }
}

impl SandboxModel {
    /// Initialize sandbox UI state from `layout.json` with one-time legacy fallback.
    pub fn load_initial(saved_visibility: Option<&OrUnknown<HostVisibility>>, saved_id: Option<&str>) -> Self {
        Self::load_initial_from(saved_visibility, saved_id, &crate::paths::Paths::from_env())
    }

    pub(crate) fn load_initial_from(
        saved_visibility: Option<&OrUnknown<HostVisibility>>,
        saved_id: Option<&str>,
        paths: &crate::paths::Paths,
    ) -> Self {
        let mut model = Self::default();
        (model.visibility, model.visibility_explicit) = legacy::resolve_initial_visibility(saved_visibility, paths);
        (model.verified_id, model.id_authoritative) = legacy::resolve_initial_sandbox_id(saved_id, paths);
        model.initial_loaded =
            crate::paths::remote_only_mode() || !(model.supported && model.visibility == HostVisibility::SandboxOnly);
        model
    }

    /// Daemon-confirmed live sandbox [`MachineId`] (never the unverified `layout.json` cache).
    pub fn machine_id(&self) -> Option<MachineId> {
        self.live_verified_id.clone()
    }
    /// True when the sandbox is running, verified, and hides `This machine`.
    pub fn hides_local(&self) -> bool {
        self.supported
            && self.config.enabled
            && self.visibility == HostVisibility::SandboxOnly
            && self.is_running()
            && self.live_verified_id.is_some()
    }

    /// True when the inline Trust protection section inside `This machine`
    /// should expand to reveal sandbox configuration and project folder tools.
    pub fn is_expanded(&self) -> bool {
        self.config.enabled
            || self.busy
            || self.confirm_reset
            || self.feedback.is_some()
            || matches!(
                self.phase,
                SandboxPhase::Starting
                    | SandboxPhase::Authenticating
                    | SandboxPhase::Running
                    | SandboxPhase::Stopping
                    | SandboxPhase::IdentityMismatch
                    | SandboxPhase::SupervisorUnreachable
                    | SandboxPhase::RecoveryRequired
                    | SandboxPhase::Error
                    | SandboxPhase::Unknown
            )
    }

    /// True when the sandbox VM is currently running.
    pub fn is_running(&self) -> bool {
        self.phase == SandboxPhase::Running
    }
    /// True when a supervisor VM is running or starting and can be stopped.
    pub fn is_stoppable(&self) -> bool {
        matches!(self.phase, SandboxPhase::Running | SandboxPhase::Starting | SandboxPhase::Authenticating)
    }
    /// True when the VM's active network policy differs from saved config
    /// (or is unknown while running/unreachable).
    pub fn has_effective_network_note(&self) -> bool {
        if !self.snapshot_received {
            return false;
        }
        match self.effective_network {
            Some(eff) if eff != NetworkMode::Unknown => eff != self.config.network,
            _ => matches!(
                self.phase,
                SandboxPhase::Running | SandboxPhase::SupervisorUnreachable | SandboxPhase::IdentityMismatch
            ),
        }
    }
    /// True while a lifecycle operation or download is actively in progress.
    pub fn is_working(&self) -> bool {
        self.busy
            || matches!(self.phase, SandboxPhase::Starting | SandboxPhase::Authenticating | SandboxPhase::Stopping)
    }
    /// Record an unseen daemon operation outcome into structured feedback.
    /// Returns `true` when an unseen operation outcome was applied.
    pub fn apply_operation_outcome(&mut self, outcome: OperationOutcome) -> bool {
        if outcome.id <= self.seen_operation_id {
            return false;
        }
        (self.seen_operation_id, self.last_seen_operation) = (outcome.id, Some(outcome.clone()));
        if !outcome.ok {
            self.feedback = Some(match outcome.error.filter(|e| !e.trim().is_empty()) {
                Some(err) => SandboxFeedback::Error(err),
                None => SandboxFeedback::OperationFailed,
            });
            return true;
        }
        self.feedback = match outcome.kind {
            SandboxOperation::Start | SandboxOperation::Restart => Some(SandboxFeedback::Running),
            SandboxOperation::Stop => Some(SandboxFeedback::Stopped),
            SandboxOperation::ResetDisk => Some(SandboxFeedback::DiskReset),
            SandboxOperation::RepairImage => Some(SandboxFeedback::ImageRepaired),
            SandboxOperation::Unknown => None,
        };
        true
    }
    /// Show or defer a matching live clone success behind any active diagnostic.
    pub fn record_live_clone_success(&mut self, guest_path: String, target: (Option<u64>, Option<String>)) {
        let fb = SandboxFeedback::Cloned { guest_path };
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(fb), Some(target));
        } else {
            (self.feedback, self.feedback_target) = (Some(fb), Some(target));
        }
    }

    /// Retain a concrete refusal from a pre-interruption RPC without applying stale state.
    pub fn record_stale_rpc_failure(&mut self, err: String) {
        if self.watch_stopped || err.is_empty() || self.pending_rpcs > 0 || self.should_drop_stale_error() {
            return;
        }
        let fb = SandboxFeedback::Error(err);
        let has_error = self.feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        if !self.snapshot_received || has_error {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(fb.clone()), None);
        }
        if !has_error {
            (self.feedback, self.feedback_target) = (Some(fb), None);
        }
    }

    fn should_drop_stale_error(&self) -> bool {
        self.snapshot_received && self.feedback.as_ref().is_some_and(|fb| !fb.is_error())
    }

    /// Preserve a clone outcome that settled after a watch interruption instead of dropping it.
    pub fn record_stale_clone_outcome(
        &mut self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) {
        if self.watch_stopped {
            return;
        }
        let has_error = self.feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        let Some(action) = self.classify_stale_clone(result, target, target_matches) else {
            return;
        };
        if action.defer || !self.snapshot_received || has_error {
            self.pending_discarded_feedback = Some(action.feedback.clone());
            self.pending_discarded_target = action.target.clone();
        }
        if !has_error {
            (self.feedback, self.feedback_target) = (Some(action.feedback), action.target);
        }
    }

    /// True when the sandbox is running with the same generation and verified guest key.
    pub fn clone_target_matches(&self, expected_generation: Option<u64>, expected_verified_key: Option<&str>) -> bool {
        let (Some(want_gen), Some(want_key)) = (expected_generation, expected_verified_key) else {
            return false;
        };
        let live_key =
            self.last_authoritative.as_ref().map(|s| s.verified_public_key.as_str()).filter(|k| !k.is_empty());
        self.phase == SandboxPhase::Running && self.generation == Some(want_gen) && live_key == Some(want_key)
    }

    /// Pop deferred discarded/clone feedback, verifying `Cloned` still matches the live sandbox.
    pub fn apply_deferred_feedback(&mut self) {
        let Some(fb) = self.pending_discarded_feedback.take() else {
            return;
        };
        let target = self.pending_discarded_target.take();
        if matches!(fb, SandboxFeedback::Cloned { .. })
            && !target.as_ref().is_some_and(|(g, k)| self.clone_target_matches(*g, k.as_deref()))
        {
            return;
        }
        (self.feedback, self.feedback_target) = (Some(fb), target);
    }

    fn classify_stale_clone(
        &self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) -> Option<StaleCloneAction> {
        match result {
            Ok(out) if self.snapshot_received && target_matches => Some(StaleCloneAction {
                feedback: SandboxFeedback::Cloned { guest_path: out.guest_path },
                target: Some(target),
                defer: false,
            }),
            Ok(_) => {
                Some(StaleCloneAction { feedback: SandboxFeedback::CloneOutcomeUnknown, target: None, defer: true })
            }
            Err(_) if self.should_drop_stale_error() => None,
            Err(err) => Some(StaleCloneAction { feedback: SandboxFeedback::Error(err), target: None, defer: false }),
        }
    }
    /// Build an indeterminate progress indicator for optimistic UI states.
    pub fn indeterminate(stage: ProgressStage, label: &str) -> SandboxProgress {
        SandboxProgress { stage, label: label.into(), downloaded_bytes: None, total_bytes: None }
    }
}
/// Progress fraction in `0.0..=1.0` when `total_bytes` is known and non-zero.
pub fn progress_fraction(progress: &SandboxProgress) -> Option<f32> {
    let (done, total) = (progress.downloaded_bytes?, progress.total_bytes.filter(|&t| t > 0)?);
    Some((done as f64 / total as f64).clamp(0.0, 1.0) as f32)
}

struct StaleCloneAction {
    feedback: SandboxFeedback,
    target: Option<(Option<u64>, Option<String>)>,
    defer: bool,
}
#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
