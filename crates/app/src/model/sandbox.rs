//! Model state, effects, notices, and UI hit targets for the daemon-hosted local sandbox.

use crate::model::machines::MachineId;
pub use yori_client::SandboxCloned;
pub use yori_client::sandbox::{
    Config as SandboxConfig, ConfigPatch as SandboxConfigPatch, Format as SandboxFormat, Mount as SandboxMount,
    NetworkMode, OperationKind as SandboxOperation, OperationOutcome, Phase as SandboxPhase,
    Progress as SandboxProgress, ProgressStage, Recipe as SandboxRecipe, ResourceMode, State as SandboxState,
};
use yori_proto::keeping::OrUnknown;

#[path = "sandbox_feedback.rs"]
mod feedback;
#[path = "sandbox_legacy.rs"]
mod legacy;
#[path = "sandbox_protocol.rs"]
mod protocol;
pub use protocol::{
    ConfigMutationScope, FeedbackOrigin, HostVisibility, MountDisplay, PendingRpcKind, SandboxCloneTarget,
    SandboxEffect, SandboxFeedback, SandboxHit, SandboxMountTarget, SandboxNotice, patch_field_mask, progress_fraction,
};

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
    /// Monotonic revision bumped whenever displayed `feedback` changes.
    pub feedback_rev: u64,
    /// Monotonic revision bumped whenever any secondary/deferred feedback slot changes.
    pub secondary_feedback_rev: u64,
    /// True when displayed `feedback` originated from daemon `problems[0]` or a watch error.
    pub feedback_from_problem: bool,
    /// Provenance of displayed `feedback` for exact dismissal.
    pub(crate) feedback_origin: FeedbackOrigin,
    /// Operation ID that produced the current non-problem `feedback` error, if any.
    pub feedback_op_id: Option<u64>,
    /// Mutation scope of a displayed RPC refusal (`Some(None)` when unscoped) to preserve across reconnects.
    pub feedback_rpc_scope: Option<Option<ConfigMutationScope>>,
    /// Independent failed operation error temporarily hidden behind a daemon problem.
    pub deferred_operation_error: Option<(u64, SandboxFeedback)>,
    /// Originating `(generation, verified_key)` for `Mounted` / `Cloned` feedback.
    pub feedback_target: Option<(Option<u64>, Option<String>)>,
    /// Discarded-request feedback preserved across transient watch errors until recovery.
    pub pending_discarded_feedback: Option<SandboxFeedback>,
    /// True when a dispatched mutation lost its connection and its outcome is unknown.
    pub pending_outcome_unknown: bool,
    /// Deferred scoped config/mount RPC refusals preserved independently by mutation scope.
    pub pending_scoped_refusals: Vec<(ConfigMutationScope, SandboxFeedback)>,
    /// Deferred clone outcome preserved separately from unrelated RPC refusals.
    pub pending_clone_feedback: Option<SandboxFeedback>,
    /// Originating `(generation, verified_key)` for deferred clone feedback.
    pub pending_clone_target: Option<(Option<u64>, Option<String>)>,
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
    /// Kind per queued current-connection RPC (FIFO matching `pending_rpcs`).
    pub pending_rpc_kinds: std::collections::VecDeque<PendingRpcKind>,
    /// In-flight RPCs queued before a disconnect whose replies are discarded.
    pub stale_pending_rpcs: usize,
    /// FIFO kinds/scopes for pre-disconnect stale RPCs (matching `stale_pending_rpcs`).
    pub stale_rpc_kinds: std::collections::VecDeque<PendingRpcKind>,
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
    /// Live host folder mounts currently active in the running VM, when known.
    pub effective_mounts: Option<Vec<SandboxMount>>,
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
        Self::for_host(cfg!(all(target_os = "macos", target_arch = "aarch64")))
    }
}

impl SandboxModel {
    fn for_host(supported: bool) -> Self {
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
            feedback_rev: 0,
            secondary_feedback_rev: 0,
            feedback_from_problem: false,
            feedback_origin: FeedbackOrigin::Direct,
            feedback_op_id: None,
            feedback_rpc_scope: None,
            deferred_operation_error: None,
            feedback_target: None,
            pending_discarded_feedback: None,
            pending_outcome_unknown: false,
            pending_scoped_refusals: Vec::new(),
            pending_clone_feedback: None,
            pending_clone_target: None,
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
            pending_rpc_kinds: std::collections::VecDeque::new(),
            stale_pending_rpcs: 0,
            stale_rpc_kinds: std::collections::VecDeque::new(),
            pending_watch_state: None,
            last_state_rev: 0,
            effective_cpus: 0,
            effective_memory_mib: 0,
            target_memory_mib: None,
            effective_network: None,
            effective_mounts: None,
            initial_loaded: true,
            deferred_default_shell: false,
            watch_stopped: false,
            restore_supported: false,
        }
    }

    /// Initialize sandbox UI state from `layout.json` (skipping legacy reads on unsupported hosts).
    pub fn load_initial(saved_visibility: Option<&OrUnknown<HostVisibility>>, saved_id: Option<&str>) -> Self {
        let supported = cfg!(all(target_os = "macos", target_arch = "aarch64"));
        Self::load_initial_from(saved_visibility, saved_id, &crate::paths::Paths::from_env(), supported)
    }

    pub(crate) fn load_initial_from(
        saved_visibility: Option<&OrUnknown<HostVisibility>>,
        saved_id: Option<&str>,
        paths: &crate::paths::Paths,
        supported: bool,
    ) -> Self {
        let mut model = Self::for_host(supported);
        (model.visibility, model.visibility_explicit) =
            legacy::resolve_initial_visibility(saved_visibility, paths, supported);
        (model.verified_id, model.id_authoritative) = legacy::resolve_initial_sandbox_id(saved_id, paths, supported);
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

    /// True when the inline Trust protection section inside `This machine` should expand.
    pub fn is_expanded(&self) -> bool {
        self.config.enabled
            || self.busy
            || self.confirm_reset
            || self.feedback.is_some()
            || self.is_active_or_problem_phase()
    }
    /// True when the sandbox VM is currently running.
    pub fn is_running(&self) -> bool {
        self.phase == SandboxPhase::Running
    }
    /// True when a supervisor VM is running or starting and can be stopped.
    pub fn is_stoppable(&self) -> bool {
        matches!(self.phase, SandboxPhase::Running | SandboxPhase::Starting | SandboxPhase::Authenticating)
    }
    /// True when the VM's active network policy differs from saved config.
    pub fn has_effective_network_note(&self) -> bool {
        if !self.snapshot_received {
            return false;
        }
        match self.effective_network {
            Some(eff) if eff != NetworkMode::Unknown => eff != self.config.network,
            _ => self.is_potentially_live(),
        }
    }
    /// True when the VM may currently be running and live policy matters.
    pub fn is_potentially_live(&self) -> bool {
        self.snapshot_received && self.is_active_or_problem_phase()
    }
    fn is_active_or_problem_phase(&self) -> bool {
        !matches!(self.phase, SandboxPhase::Off | SandboxPhase::ImageMissing | SandboxPhase::Unsupported)
    }

    /// Distinguish active VM mounts from saved config (and explicit unknown state).
    pub fn mount_display(&self) -> MountDisplay {
        let potentially_live = self.is_potentially_live();
        let unknown_live = potentially_live && self.effective_mounts.is_none();
        let live =
            if potentially_live || self.effective_mounts.is_some() { self.effective_mounts.as_deref() } else { None };
        let configured = self
            .config
            .mounts
            .iter()
            .map(|m| {
                let pending = live.is_some_and(|active| !active.contains(m));
                (m.clone(), pending)
            })
            .collect();
        let removed_still_active = live
            .map(|active| active.iter().filter(|m| !self.config.mounts.contains(m)).cloned().collect())
            .unwrap_or_default();
        MountDisplay { configured, removed_still_active, unknown_live }
    }

    /// Number of rows rendered inside the mounts list for layout sizing.
    pub fn mount_list_row_count(&self) -> usize {
        let d = self.mount_display();
        let item_rows = d.configured.len() + d.removed_still_active.len();
        if d.unknown_live { item_rows + 1 } else { item_rows.max(1) }
    }

    /// True while a lifecycle operation or download is actively in progress.
    pub fn is_working(&self) -> bool {
        self.busy
            || matches!(self.phase, SandboxPhase::Starting | SandboxPhase::Authenticating | SandboxPhase::Stopping)
    }
    /// True when any queued current-connection RPC is a lifecycle phase transition.
    pub fn has_pending_lifecycle_rpc(&self) -> bool {
        self.pending_rpc_kinds.iter().any(|k| matches!(k, PendingRpcKind::Lifecycle))
    }

    /// True when any queued current-connection RPC is a clone retry.
    pub fn has_pending_clone_rpc(&self) -> bool {
        self.pending_rpc_kinds.iter().any(|k| matches!(k, PendingRpcKind::Clone))
    }

    /// True when any queued current-connection RPC supersedes an older clone (lifecycle or newer clone).
    pub fn has_pending_clone_superseding_rpc(&self) -> bool {
        self.pending_rpc_kinds.iter().any(|k| !matches!(k, PendingRpcKind::Config(_)))
    }

    /// Reset per-connection watch/RPC cursors while preserving stale RPC scopes in FIFO order.
    pub fn reset_connection_state(&mut self) {
        (self.connection_epoch, self.snapshot_received, self.last_state_rev, self.seen_operation_id) = (0, false, 0, 0);
        (self.confirm_reset, self.confirm_reset_generation, self.pending_watch_state, self.pending_operation_id) =
            (false, None, None, None);
        self.stale_pending_rpcs += self.pending_rpcs;
        self.stale_rpc_kinds.append(&mut self.pending_rpc_kinds);
        (self.pending_rpcs, self.busy, self.progress) = (0, false, None);
    }

    /// Classify a clone target against the latest daemon snapshot: confirmed match,
    /// temporarily unverified (e.g. `Authenticating`), or confirmed replacement.
    pub(crate) fn check_clone_target_state(
        &self,
        expected_generation: Option<u64>,
        expected_verified_key: Option<&str>,
    ) -> CloneTargetState {
        let (Some(want_gen), Some(want_key)) = (expected_generation, expected_verified_key) else {
            return CloneTargetState::Replaced;
        };
        let live_key =
            self.last_authoritative.as_ref().map(|s| s.verified_public_key.as_str()).filter(|k| !k.is_empty());
        let replaced_phase = matches!(self.phase, SandboxPhase::Unsupported | SandboxPhase::ImageMissing)
            || (self.phase == SandboxPhase::Off && self.generation.is_none());
        if replaced_phase || self.generation.is_some_and(|g| g != want_gen) || live_key.is_some_and(|k| k != want_key) {
            return CloneTargetState::Replaced;
        }
        if self.phase == SandboxPhase::Running && self.generation == Some(want_gen) && live_key == Some(want_key) {
            return CloneTargetState::Matched;
        }
        CloneTargetState::Unverified
    }

    /// True when the sandbox is running with the same generation and verified guest key.
    pub fn clone_target_matches(&self, expected_generation: Option<u64>, expected_verified_key: Option<&str>) -> bool {
        self.check_clone_target_state(expected_generation, expected_verified_key) == CloneTargetState::Matched
    }

    /// Reconcile `verified_id`/`live_verified_id` from a snapshot; returns `(id_changed, auth_changed)`.
    pub fn apply_verified_id(&mut self, state: &SandboxState) -> (bool, bool) {
        let (prev_id, prev_auth) = (self.verified_id.clone(), self.id_authoritative);
        if !state.verified_fingerprint.is_empty() {
            let id = MachineId::new(state.verified_fingerprint.clone());
            (self.live_verified_id, self.verified_id, self.id_authoritative) = (Some(id.clone()), Some(id), true);
        } else {
            self.live_verified_id = None;
            if state.phase == SandboxPhase::Off && state.generation.is_none() {
                (self.verified_id, self.id_authoritative) = (None, true);
            }
        }
        (prev_id != self.verified_id, prev_auth != self.id_authoritative)
    }

    /// Surface deferred operation errors or notices when no error, warning, or actionable notice is shown.
    pub(crate) fn advance_deferred_when_clear(&mut self) {
        if !self.feedback.as_ref().is_some_and(SandboxFeedback::is_error)
            && !self.restore_deferred_operation_error()
            && !self.feedback.as_ref().is_some_and(SandboxFeedback::is_persistent_notice)
        {
            self.apply_deferred_feedback();
        }
    }

    /// Build an indeterminate progress indicator for optimistic UI states.
    pub fn indeterminate(stage: ProgressStage, label: &str) -> SandboxProgress {
        SandboxProgress { stage, label: label.into(), downloaded_bytes: None, total_bytes: None }
    }
}

/// Target verification status of a deferred or disconnected clone notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloneTargetState {
    Matched,
    Unverified,
    Replaced,
}

#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
