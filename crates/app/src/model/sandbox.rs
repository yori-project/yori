//! Model state, effects, notices, and UI hit targets for the daemon-hosted
//! local sandbox machine (Phase 1). Pure decision logic backed by
//! `yori_client::sandbox` types with no local VM supervision or toolkit calls.

use crate::model::machines::MachineId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
pub use yori_client::SandboxCloned;
pub use yori_client::sandbox::{
    Config as SandboxConfig, ConfigPatch as SandboxConfigPatch, Format as SandboxFormat, Mount as SandboxMount,
    NetworkMode, OperationKind as SandboxOperation, OperationOutcome, Phase as SandboxPhase,
    Progress as SandboxProgress, ProgressStage, Recipe as SandboxRecipe, ResourceMode, State as SandboxState,
};
use yori_proto::keeping::OrUnknown;

#[path = "sandbox_legacy.rs"]
mod legacy;

/// How `This machine` and the local sandbox appear in the sidebar.
/// Device-local preference in `layout.json` (migrated from v0.2.x `sandbox.toml`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostVisibility {
    /// Show both `This machine` and the sandbox in the sidebar.
    #[default]
    Both,
    /// Hide `This machine` while the sandbox is running; sandbox is the default.
    SandboxOnly,
}

/// Interactive controls inside the Settings → Machines sandbox card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxHit {
    /// Start or stop the VM according to its live running state.
    StartOrStop,
    /// Restart the running VM to apply changed boot-time settings.
    Restart,
    /// Show the destructive disk-reset confirmation row.
    AskReset,
    /// Confirm wiping and recreating the isolated VM disk.
    ConfirmReset,
    /// Dismiss the disk-reset confirmation row.
    CancelReset,
    /// Re-download and verify the signed base image without wiping `disk.img`.
    RepairImage,
    /// Switch sidebar visibility between `Both` and `SandboxOnly`.
    Visibility(HostVisibility),
    /// Switch network isolation policy (`Internet`, `Offline`, `Full`).
    Network(NetworkMode),
    /// Toggle Rosetta 2 for x86_64 Linux binaries on Apple Silicon.
    ToggleRosetta,
    /// Remove a mounted RW project folder by its guest name.
    RemoveMount(String),
    /// Open the OS folder picker to mount a host project folder read-write.
    PickMount,
    /// Open the OS folder picker to clone a host project folder into the VM.
    PickClone,
}

/// Structured user-facing feedback rendered through the active language pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxFeedback {
    /// Sandbox VM started and paired.
    Running,
    /// Sandbox VM stopped cleanly.
    Stopped,
    /// Sandbox VM disk wiped to a fresh base clone.
    DiskReset,
    /// Verified base Linux image re-downloaded without wiping `disk.img`.
    ImageRepaired,
    /// Settings saved and require a VM restart to take effect.
    RestartToApply,
    /// A host project folder was added to the mount list.
    Mounted {
        /// Mounted guest directory name under `/workspace/`.
        guest_name: String,
    },
    /// A host project folder was cloned into the VM's isolated disk.
    Cloned {
        /// Destination path inside the guest VM.
        guest_path: String,
    },
    /// Local daemon connection was temporarily lost and is reconnecting.
    Reconnecting,
    /// Sandbox watch stopped permanently on this connection.
    WatchStopped,
    /// Operation failed with an underlying diagnostic message.
    Error(String),
}

/// Bridge effects emitted by the workspace for daemon-owned sandbox RPCs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxEffect {
    /// Atomically apply a partial configuration patch on the local daemon.
    PatchConfig(SandboxConfigPatch),
    /// Trigger a long-running lifecycle action on the local daemon (the daemon
    /// updates `enabled` atomically as part of `Start`/`Stop`).
    Action(SandboxOperation),
    /// Trigger destructive disk reset bound to the generation the user confirmed.
    ResetDisk {
        /// Active sandbox generation shown when confirmation was opened.
        expected_generation: Option<u64>,
    },
    /// Ask the local daemon to validate and add an RW mount.
    AddMount {
        /// Host project folder path to mount read-write.
        host_path: PathBuf,
    },
    /// Ask the local daemon to remove a mount by guest name.
    RemoveMount {
        /// Guest folder name to unmount.
        guest_name: String,
    },
    /// Ask the local daemon to clone a host project folder into the VM disk.
    CloneProject {
        /// Host project folder path to clone into the isolated VM disk.
        host_path: PathBuf,
    },
}

/// Results sent from the bridge back to the workspace.
#[derive(Debug, Clone)]
pub enum SandboxNotice {
    /// Marks the monotonic connection epoch of the active `WatchSandbox` stream
    /// so queued mutations are bound to the exact snapshot/connection that enabled them.
    Connected(u64),
    /// Live state pushed by the daemon's `WatchSandbox` stream or RPC reply.
    State(Box<SandboxState>),
    /// A mutating RPC settled successfully on the FIFO bridge worker, carrying
    /// the returned authoritative state when the RPC returns one.
    Settled(Option<Box<SandboxState>>),
    /// A lifecycle `SandboxAction` RPC was accepted by the daemon with `op_id`;
    /// keep optimistic state until the watch stream acknowledges `op_id`.
    Accepted(u64),
    /// An `AddMount` RPC succeeded, carrying the updated state and the
    /// requested host path so the exact mounted guest name is surfaced.
    Mounted {
        /// Updated daemon sandbox state after adding the mount.
        state: Box<SandboxState>,
        /// Canonical host path requested by this `AddMount` RPC.
        host_path: PathBuf,
    },
    /// Daemon does not advertise the `sandbox` capability (older daemon).
    Unsupported(String),
    /// Local daemon connection dropped transiently while watching sandbox state.
    Disconnected,
    /// Initial or active sandbox watch could not attach transiently; unblocks
    /// startup restoration while reconnect recovery stays active.
    Unavailable(String),
    /// Sandbox watch exited permanently (`Closed`, `Refused`, `NotTrusted`, or
    /// ended stream) and will not reconnect on this client.
    WatchStopped(Option<String>),
    /// A non-operation RPC (`PatchConfig`, `AddMount`, `RemoveMount`, `Action`) failed.
    Failed(String),
    /// Result of cloning a host project folder into the VM's isolated disk.
    Cloned(Result<SandboxCloned, String>),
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
    /// True once `visibility` was explicitly saved in `layout.json` or
    /// migrated as `SandboxOnly` from legacy `sandbox.toml`.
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
    /// Verified [`MachineId`] reported by the daemon for the current live
    /// generation; required for `SandboxOnly` host hiding and shell routing.
    pub live_verified_id: Option<MachineId>,
    /// True once `verified_id` (including explicit `None`) is authoritative,
    /// preventing cleared IDs from re-importing legacy `state.json`.
    pub id_authoritative: bool,
    /// True while a lifecycle or mount/clone operation is running.
    pub busy: bool,
    /// True while the inline destructive disk-reset confirmation is open.
    pub confirm_reset: bool,
    /// Generation captured when the disk-reset confirmation prompt was opened;
    /// `ConfirmReset` is rejected if the prompt closed or generation changed.
    pub confirm_reset_generation: Option<u64>,
    /// Latest structured feedback shown at the foot of the sandbox card.
    pub feedback: Option<SandboxFeedback>,
    /// Last daemon-reported `problems[0]` copied into `feedback`, so subsequent
    /// snapshots can update or clear it when the daemon's problems change.
    pub last_problem: Option<String>,
    /// Live progress while starting, downloading, verifying, stopping, or resetting.
    pub progress: Option<SandboxProgress>,
    /// Last operation ID whose completion was already turned into feedback.
    pub seen_operation_id: u64,
    /// Last operation outcome turned into feedback (used to avoid replaying an
    /// identical outcome across reconnects while accepting equal-ID new ones).
    pub last_seen_operation: Option<OperationOutcome>,
    /// Lifecycle operation ID accepted by the daemon that the watch stream has
    /// not yet acknowledged; suppresses pre-action idle snapshots until caught up.
    pub pending_operation_id: Option<u64>,
    /// True once at least one authoritative daemon sandbox snapshot has arrived.
    pub snapshot_received: bool,
    /// Last authoritative snapshot pushed by the daemon.
    pub last_authoritative: Option<SandboxState>,
    /// Active watch stream epoch (0 when disconnected or not yet attached).
    pub connection_epoch: u64,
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
    /// True once the initial daemon snapshot has been received (or when
    /// `SandboxOnly` is not set at startup so restore needs no wait).
    pub initial_loaded: bool,
    /// True when initial startup deferred opening a fallback host shell while
    /// `SandboxOnly` was awaiting an authoritative sandbox snapshot or reach.
    pub deferred_default_shell: bool,
    /// True once the sandbox watch exited terminally (`WatchStopped`) so
    /// startup no longer defers the default shell waiting for a snapshot.
    pub watch_stopped: bool,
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
            last_problem: None,
            progress: None,
            seen_operation_id: 0,
            last_seen_operation: None,
            pending_operation_id: None,
            snapshot_received: false,
            last_authoritative: None,
            connection_epoch: 0,
            pending_rpcs: 0,
            stale_pending_rpcs: 0,
            pending_watch_state: None,
            last_state_rev: 0,
            effective_cpus: 0,
            effective_memory_mib: 0,
            target_memory_mib: None,
            initial_loaded: true,
            deferred_default_shell: false,
            watch_stopped: false,
        }
    }
}

impl SandboxModel {
    /// Initialize sandbox UI state from `layout.json` with one-time fallback
    /// reads of legacy v0.2.x `sandbox.toml` and `state.json` before the first
    /// daemon snapshot arrives.
    pub fn load_initial(saved_visibility: Option<&OrUnknown<HostVisibility>>, saved_id: Option<&str>) -> Self {
        Self::load_initial_from(saved_visibility, saved_id, &crate::paths::Paths::from_env())
    }

    pub(crate) fn load_initial_from(
        saved_visibility: Option<&OrUnknown<HostVisibility>>,
        saved_id: Option<&str>,
        paths: &crate::paths::Paths,
    ) -> Self {
        let mut model = Self::default();
        let (visibility, explicit) = legacy::resolve_initial_visibility(saved_visibility, paths);
        let (verified_id, id_authoritative) = legacy::resolve_initial_sandbox_id(saved_id, paths);
        model.visibility = visibility;
        model.visibility_explicit = explicit;
        model.verified_id = verified_id;
        model.id_authoritative = id_authoritative;
        model.initial_loaded =
            crate::paths::remote_only_mode() || !(model.supported && visibility == HostVisibility::SandboxOnly);
        model
    }

    /// Host-verified [`MachineId`] of the sandbox machine, if known.
    pub fn machine_id(&self) -> Option<MachineId> {
        self.verified_id.clone()
    }

    /// True when the sandbox is running, verified on its current generation,
    /// and configured to hide `This machine`.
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

    /// True while a lifecycle operation or download is actively in progress.
    pub fn is_working(&self) -> bool {
        self.busy
            || matches!(self.phase, SandboxPhase::Starting | SandboxPhase::Authenticating | SandboxPhase::Stopping)
    }
    /// Record an unseen daemon operation outcome into structured feedback.
    pub fn apply_operation_outcome(&mut self, outcome: OperationOutcome) {
        if outcome.id <= self.seen_operation_id {
            return;
        }
        self.seen_operation_id = outcome.id;
        self.last_seen_operation = Some(outcome.clone());
        if !outcome.ok {
            let err = outcome.error.unwrap_or_else(|| "sandbox operation failed".into());
            self.feedback = Some(SandboxFeedback::Error(err));
            return;
        }
        self.feedback = match outcome.kind {
            SandboxOperation::Start | SandboxOperation::Restart => Some(SandboxFeedback::Running),
            SandboxOperation::Stop => Some(SandboxFeedback::Stopped),
            SandboxOperation::ResetDisk => Some(SandboxFeedback::DiskReset),
            SandboxOperation::RepairImage => Some(SandboxFeedback::ImageRepaired),
            SandboxOperation::Unknown => None,
        };
    }

    /// Build an indeterminate progress indicator for optimistic UI states.
    pub fn indeterminate(stage: ProgressStage, label: &str) -> SandboxProgress {
        SandboxProgress { stage, label: label.into(), downloaded_bytes: None, total_bytes: None }
    }
}

/// Progress fraction in `0.0..=1.0` when `total_bytes` is known and non-zero.
pub fn progress_fraction(progress: &SandboxProgress) -> Option<f32> {
    let done = progress.downloaded_bytes?;
    let total = progress.total_bytes.filter(|&t| t > 0)?;
    Some((done as f64 / total as f64).clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
