//! UI hit targets, feedback messages, and bridge RPC effects/notices for the local sandbox.

use super::{NetworkMode, SandboxCloned, SandboxConfigPatch, SandboxOperation, SandboxProgress, SandboxState};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    /// Daemon connection dropped after a clone request was dispatched; outcome unknown.
    CloneOutcomeUnknown,
    /// Sandbox was busy or disconnected while the OS mount folder picker was open.
    MountTargetChanged,
    /// A queued sandbox request was discarded before dispatch due to a connection change.
    RequestDiscarded,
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
