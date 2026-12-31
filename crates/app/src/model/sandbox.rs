//! Model state, effects, notices, and UI hit targets for the daemon-hosted local sandbox.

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

/// Interactive controls inside the Settings → Machines sandbox card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxHit {
    /// Start the stopped sandbox VM (bound to the rendered frame's off switch).
    Start,
    /// Stop the running/starting sandbox VM (bound to the rendered frame's on switch).
    Stop,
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
    /// Set Rosetta 2 for x86_64 Linux binaries to the rendered toggle target.
    SetRosetta(bool),
    /// Remove a mounted RW project folder bound to the rendered row's mapping.
    RemoveMount {
        /// Mounted guest directory name under `/workspace/`.
        guest_name: String,
        /// Host path shown in the rendered mount row.
        host_path: String,
    },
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
    /// A host folder was added to the mount list.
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
    /// Sandbox changed while the OS clone folder picker was open.
    CloneTargetChanged,
    /// Sandbox was busy or disconnected while the OS mount folder picker was open.
    MountTargetChanged,
    /// Operation failed with an underlying diagnostic message.
    Error(String),
}

/// Bridge effects emitted by the workspace for daemon-owned sandbox RPCs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxEffect {
    /// Atomically apply a partial configuration patch on the local daemon.
    PatchConfig(SandboxConfigPatch),
    /// Trigger a long-running lifecycle action on the local daemon.
    Action(SandboxOperation),
    /// Trigger destructive disk reset bound to the confirmed generation.
    ResetDisk {
        /// Active sandbox generation shown when confirmation was opened.
        expected_generation: Option<u64>,
    },
    /// Ask the local daemon to validate and add an RW mount bound to `expected_generation`.
    AddMount {
        /// Host project folder path to mount read-write.
        host_path: PathBuf,
        /// Confirmed sandbox generation (`Some(0)` if no generation exists yet).
        expected_generation: Option<u64>,
    },
    /// Ask the local daemon to remove a mount bound to its displayed host path.
    RemoveMount {
        /// Guest folder name to unmount.
        guest_name: String,
        /// Expected canonical host path from the rendered row.
        expected_host_path: String,
    },
    /// Ask the local daemon to clone a host project folder into the VM disk.
    CloneProject {
        /// Host project folder path to clone into the isolated VM disk.
        host_path: PathBuf,
        /// Confirmed sandbox generation from the authorizing snapshot.
        expected_generation: Option<u64>,
        /// Confirmed guest public key from the authorizing snapshot.
        expected_verified_key: Option<String>,
    },
}

/// Results sent from the bridge back to the workspace.
#[derive(Debug, Clone)]
pub enum SandboxNotice {
    /// Connection `(epoch, local_conn_nth)` of the active `WatchSandbox` stream.
    Connected(u64, u64),
    /// Live state pushed by the daemon's `WatchSandbox` stream or RPC reply.
    State(Box<SandboxState>),
    /// A mutating RPC settled on the FIFO bridge worker with its returned state.
    Settled(Option<Box<SandboxState>>),
    /// A lifecycle `SandboxAction` RPC was accepted with `op_id`.
    Accepted(u64),
    /// An `AddMount` RPC succeeded, carrying the updated state and host path.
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
    /// Initial or active sandbox watch could not attach transiently.
    Unavailable(String),
    /// Sandbox watch stopped permanently on this client connection.
    WatchStopped(Option<String>),
    /// A request was discarded before dispatch because the watch connection changed.
    Discarded(SandboxFeedback),
    /// A non-operation RPC (`PatchConfig`, `AddMount`, `RemoveMount`, `Action`) failed.
    Failed(String),
    /// Result of cloning a host project folder, paired with its originating `(generation, verified_key)`.
    Cloned(Result<SandboxCloned, String>, Option<u64>, Option<String>),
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
    let (done, total) = (progress.downloaded_bytes?, progress.total_bytes.filter(|&t| t > 0)?);
    Some((done as f64 / total as f64).clamp(0.0, 1.0) as f32)
}
#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
