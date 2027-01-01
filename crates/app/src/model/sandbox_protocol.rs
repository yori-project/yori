//! UI hit targets, feedback messages, and bridge RPC effects/notices for the local sandbox.

use super::{
    NetworkMode, SandboxCloned, SandboxConfigPatch, SandboxMount, SandboxOperation, SandboxProgress, SandboxState,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Structured view of configured vs live VM project mounts for UI rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountDisplay {
    /// Configured mounts paired with `true` when not yet active in the running VM.
    pub configured: Vec<(SandboxMount, bool)>,
    /// Mounts removed from config that remain read-write in the running VM until restart.
    pub removed_still_active: Vec<SandboxMount>,
    /// True when the VM may be running but the supervisor could not report live mounts.
    pub unknown_live: bool,
}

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

/// Progress fraction in `0.0..=1.0` when `total_bytes` is known and non-zero.
pub fn progress_fraction(progress: &SandboxProgress) -> Option<f32> {
    let (done, total) = (progress.downloaded_bytes?, progress.total_bytes.filter(|&t| t > 0)?);
    Some((done as f64 / total as f64).clamp(0.0, 1.0) as f32)
}

/// Confirmed sandbox target captured when opening the mount folder picker so
/// an intervening reset, replacement, or reconnect rejects stale selections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxMountTarget {
    /// Active `WatchSandbox` connection epoch when the picker opened.
    pub epoch: u64,
    /// Confirmed sandbox generation when the picker opened (`0` if none yet).
    pub generation: u64,
}

/// Confirmed sandbox target captured when opening the clone folder picker so
/// an intervening reset or reconnect cannot redirect the clone to another VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxCloneTarget {
    /// Active `WatchSandbox` connection epoch when the picker opened.
    pub epoch: u64,
    /// Confirmed sandbox generation when the picker opened.
    pub generation: u64,
    /// Confirmed guest public key when the picker opened.
    pub verified_key: String,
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
    /// Open the OS folder picker to mount a host project folder read-write,
    /// bound to the watch epoch and generation shown when drawn.
    PickMount(SandboxMountTarget),
    /// Open the OS folder picker to clone a host project folder into the VM,
    /// bound to the watch epoch, generation, and verified key shown when drawn.
    PickClone(SandboxCloneTarget),
    /// Dismiss the displayed non-problem feedback banner if it still matches
    /// the revision and feedback drawn on the button, surfacing any deferred refusal or clone.
    DismissFeedback(u64, SandboxFeedback),
    /// Dismiss the secondary action-failure/clone banner beneath an active
    /// daemon problem if it still matches the drawn revision and secondary feedback.
    DismissSecondaryFeedback(u64, SandboxFeedback),
}

/// Provenance of the currently displayed feedback banner so dismissing it never
/// drops an unrelated deferred failure that happens to carry identical text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FeedbackOrigin {
    /// Displayed directly without mirroring a deferred slot.
    #[default]
    Direct,
    /// Mirrors `pending_discarded_feedback` across disconnect.
    MirrorsDiscarded,
    /// Mirrors `pending_clone_feedback` across disconnect.
    MirrorsClone,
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
    /// Daemon connection dropped after a clone request was dispatched; outcome unknown.
    CloneOutcomeUnknown,
    /// Sandbox was busy or disconnected while the OS mount folder picker was open.
    MountTargetChanged,
    /// A queued sandbox request was discarded before dispatch due to a connection change.
    RequestDiscarded,
    /// Daemon connection dropped after a sandbox mutation was dispatched; outcome unknown.
    RequestOutcomeUnknown,
    /// Selected host folder path could not be represented as UTF-8.
    InvalidFolderPath,
    /// Sandbox action attempted while not connected to this machine's daemon.
    NotConnected,
    /// Daemon lifecycle operation failed without a specific diagnostic string.
    OperationFailed,
    /// Operation failed with an underlying daemon diagnostic message.
    Error(String),
}

impl SandboxFeedback {
    /// True when this feedback was produced by a daemon lifecycle operation outcome.
    pub fn is_operation_result(&self) -> bool {
        matches!(self, Self::Running | Self::Stopped | Self::DiskReset | Self::ImageRepaired)
    }

    /// True when this feedback represents an error or daemon problem.
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error(_) | Self::OperationFailed)
    }

    /// True when this feedback is an error or an uncertain-outcome disconnect
    /// warning that routine watch snapshots must not overwrite automatically.
    pub fn is_warning_or_error(&self) -> bool {
        self.is_error() || matches!(self, Self::RequestOutcomeUnknown | Self::CloneOutcomeUnknown)
    }

    /// True when an active error, clone outcome, or disconnect warning should not
    /// be overwritten by a routine `Mounted` confirmation.
    pub fn blocks_mount_confirmation(&self) -> bool {
        self.is_warning_or_error() || matches!(self, Self::Cloned { .. })
    }

    /// True when this feedback is a client-side picker, discard, or connection refusal notice.
    pub fn is_client_notice(&self) -> bool {
        matches!(
            self,
            Self::CloneTargetChanged
                | Self::MountTargetChanged
                | Self::RequestDiscarded
                | Self::InvalidFolderPath
                | Self::NotConnected
        )
    }

    /// True when this feedback is an actionable notice (error, disconnect warning,
    /// clone confirmation, or picker/discard refusal) that routine watch updates
    /// must not replace until dismissed.
    pub fn is_persistent_notice(&self) -> bool {
        self.blocks_mount_confirmation() || self.is_client_notice()
    }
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

impl SandboxEffect {
    /// True for lifecycle mutations that optimistically change VM phase (`Start`/`Stop`/`Restart`/`Reset`/`Repair`).
    pub fn is_lifecycle(&self) -> bool {
        matches!(self, Self::Action(_) | Self::ResetDisk { .. })
    }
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
    /// A mutating RPC failed specifically because the daemon connection dropped mid-call,
    /// optionally carrying outcome-unknown feedback to preserve across reconnect.
    RpcDisconnected(Option<SandboxFeedback>),
    /// A project clone RPC disconnected mid-call, carrying its originating `(generation, verified_key)`.
    CloneDisconnected(Option<u64>, Option<String>),
    /// A non-operation RPC (`PatchConfig`, `AddMount`, `RemoveMount`, `Action`) failed.
    Failed(String),
    /// Result of cloning a host project folder, paired with its originating `(generation, verified_key)`.
    Cloned(Result<SandboxCloned, String>, Option<u64>, Option<String>),
}

/// Specific config/mount mutation scope used to supersede matching retried refusals
/// without discarding unrelated deferred RPC errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigMutationScope {
    /// Bitmask of fields patched in `SandboxConfigPatch`.
    Patch(u8),
    /// Adding a specific host folder mount.
    AddMount(PathBuf),
    /// Removing a specific mount by guest name.
    RemoveMount(String),
}

impl ConfigMutationScope {
    /// True when `other` retries the same mount or overlaps any patched config field.
    pub fn overlaps(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Patch(a), Self::Patch(b)) => (a & b) != 0,
            (Self::AddMount(a), Self::AddMount(b)) => a == b,
            (Self::RemoveMount(a), Self::RemoveMount(b)) => a == b,
            _ => false,
        }
    }
}

/// Kind of queued sandbox RPC for watch buffering, clone superseding, and refusal scoping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingRpcKind {
    /// Non-lifecycle config or mount edit that does not supersede a clone.
    Config(ConfigMutationScope),
    /// Project clone RPC that supersedes earlier clone outcomes.
    Clone,
    /// Lifecycle transition (start, stop, restart, reset, repair) that supersedes clones and live routing.
    Lifecycle,
}

impl PendingRpcKind {
    /// Config mutation scope for non-lifecycle config/mount RPCs, if any.
    pub fn config_scope(&self) -> Option<&ConfigMutationScope> {
        match self {
            Self::Config(scope) => Some(scope),
            Self::Clone | Self::Lifecycle => None,
        }
    }

    /// Derive the RPC kind and field-level mutation scope for `effect`.
    pub fn for_effect(effect: &SandboxEffect) -> Self {
        if effect.is_lifecycle() {
            return Self::Lifecycle;
        }
        match effect {
            SandboxEffect::CloneProject { .. } => Self::Clone,
            SandboxEffect::PatchConfig(patch) => Self::Config(ConfigMutationScope::Patch(patch_field_mask(patch))),
            SandboxEffect::AddMount { host_path, .. } => Self::Config(ConfigMutationScope::AddMount(host_path.clone())),
            SandboxEffect::RemoveMount { guest_name, .. } => {
                Self::Config(ConfigMutationScope::RemoveMount(guest_name.clone()))
            }
            _ => Self::Config(ConfigMutationScope::Patch(u8::MAX)),
        }
    }
}

/// Encode which fields of `patch` are set into an 8-bit mask.
pub fn patch_field_mask(p: &SandboxConfigPatch) -> u8 {
    let flags = [
        p.enabled.is_some(),
        p.name.is_some(),
        p.network.is_some(),
        p.resource_mode.is_some(),
        p.cpus.is_some(),
        p.memory_mib.is_some(),
        p.disk_gib.is_some(),
        p.rosetta.is_some(),
    ];
    flags.iter().enumerate().fold(0u8, |mask, (i, &set)| mask | ((set as u8) << i))
}
