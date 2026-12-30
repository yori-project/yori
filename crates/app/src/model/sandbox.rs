//! Model state, effects, notices, and UI hit targets for the local sandbox
//! machine (M10j). Pure decision logic with no UI toolkit references.

use crate::model::machines::MachineId;
use std::path::PathBuf;
use yori_sandbox::{
    CloneOutcome, HostVisibility, NetworkMode, RecipeKind, SandboxConfig, SandboxPaths, SandboxPhase, SandboxProgress,
    SandboxStatus, host_recipe, load_persisted_identity,
};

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
    /// Operation failed with an underlying diagnostic message.
    Error(String),
}

/// Bridge effects emitted by the workspace for sandbox lifecycle operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxEffect {
    /// Load `sandbox.toml` and inspect live supervisor/image status.
    Refresh,
    /// Persist `sandbox.toml` without changing running state.
    SaveConfig(SandboxConfig),
    /// Persist config and start (or reconnect to) the sandbox VM.
    Start(SandboxConfig),
    /// Persist config and gracefully stop the sandbox VM.
    Stop(SandboxConfig),
    /// Stop the VM, then start again with the latest config.
    Restart(SandboxConfig),
    /// Stop the VM and wipe its mutable disk back to a fresh base clone.
    ResetDisk,
    /// Re-download and verify the signed base image without touching `disk.img`.
    RepairImage,
    /// Validate, add an RW mount to `sandbox.toml`, and report status.
    AddMount {
        /// Current sandbox configuration to update.
        config: SandboxConfig,
        /// Host project folder path to mount read-write.
        host_path: PathBuf,
    },
    /// Clone a host project folder into `/home/yori/projects/<name>`.
    CloneProject {
        /// Host project folder path to clone into the isolated VM disk.
        host_path: PathBuf,
    },
}

/// Results sent from the bridge back to the workspace.
#[derive(Debug, Clone)]
pub enum SandboxNotice {
    /// Initial load / refresh of `sandbox.toml` and live VM status.
    Loaded {
        /// Loaded sandbox configuration.
        config: SandboxConfig,
        /// Live supervisor/base-image status.
        status: SandboxStatus,
        /// Host-verified fingerprint of the paired sandbox machine, if known.
        verified_id: Option<MachineId>,
        /// Non-fatal parse diagnostics from `sandbox.toml`.
        problems: Vec<String>,
    },
    /// Status transition (starting, running with endpoint, stopped, error).
    Status {
        /// Updated persisted config when lifecycle transitions change `enabled`.
        config: Option<SandboxConfig>,
        /// Updated live sandbox status.
        status: SandboxStatus,
        /// Host-verified fingerprint of the paired sandbox machine, if known.
        verified_id: Option<MachineId>,
        /// Optional structured feedback.
        feedback: Option<SandboxFeedback>,
    },
    /// Updated config saved (e.g., after validating and adding an RW mount).
    ConfigUpdated {
        /// Persisted sandbox configuration.
        config: SandboxConfig,
        /// Current supervisor status (including `restart_needed`).
        status: SandboxStatus,
        /// Optional structured feedback.
        feedback: Option<SandboxFeedback>,
    },
    /// Result of cloning a host project folder into the VM's isolated disk.
    Cloned(Result<CloneOutcome, String>),
    /// Live progress update streamed during long-running sandbox operations.
    Progress(SandboxProgress),
}

/// Live sandbox state held by [`crate::model::workspace::Workspace`].
#[derive(Debug, Clone)]
pub struct SandboxModel {
    /// Platform VM recipe for this host OS.
    pub recipe: RecipeKind,
    /// Whether this host recipe is implemented and runnable.
    pub supported: bool,
    /// Current persisted/edited sandbox configuration.
    pub config: SandboxConfig,
    /// Live VM supervisor and base-image status.
    pub status: SandboxStatus,
    /// Host-verified [`MachineId`] of the local sandbox VM (never trusted
    /// solely from guest assertions).
    pub verified_id: Option<MachineId>,
    /// True while a start, stop, reset, mount, or clone operation is running.
    pub busy: bool,
    /// True while the inline destructive disk-reset confirmation is open.
    pub confirm_reset: bool,
    /// Latest structured feedback shown at the foot of the sandbox card.
    pub feedback: Option<SandboxFeedback>,
    /// Live progress while starting, downloading, verifying, stopping, or resetting.
    pub progress: Option<SandboxProgress>,
    /// True once the initial live supervisor status has been checked (or when
    /// `SandboxOnly` is not saved at startup so initial restore needs no wait).
    pub initial_loaded: bool,
}

impl Default for SandboxModel {
    fn default() -> Self {
        let recipe = host_recipe();
        let supported = matches!(recipe, RecipeKind::MacOsVirtualization);
        Self {
            recipe,
            supported,
            config: SandboxConfig::default(),
            status: if supported { SandboxStatus::off() } else { SandboxStatus::unsupported(recipe.label()) },
            verified_id: None,
            busy: false,
            confirm_reset: false,
            feedback: None,
            progress: None,
            initial_loaded: true,
        }
    }
}

impl SandboxModel {
    /// Load persisted `sandbox.toml` and host-verified sandbox identity
    /// synchronously at startup so `SandboxOnly` visibility and OSC 52
    /// guardrails apply BEFORE restoring sessions or starting terminals.
    pub fn load_initial() -> Self {
        let mut model = Self::default();
        if !model.supported {
            return model;
        }
        let app = crate::paths::Paths::from_env();
        let paths = SandboxPaths {
            yori_home: app.yori_home,
            app_home: app.app_home,
            config_home: app.config,
            user_home: app.home,
        };
        let (config, problems) = SandboxConfig::load(&paths.config_file());
        model.config = config;
        if let Some(first) = problems.first() {
            model.feedback = Some(SandboxFeedback::Error(first.clone()));
        }
        if let Some(id) = load_persisted_identity(&paths) {
            model.verified_id = Some(MachineId::new(id.fingerprint));
        }
        model.initial_loaded = !(model.config.enabled && model.config.visibility == HostVisibility::SandboxOnly);
        model
    }

    /// Host-verified [`MachineId`] of the sandbox machine, if known.
    pub fn machine_id(&self) -> Option<MachineId> {
        self.verified_id.clone()
    }

    /// True when the sandbox is running, verified, and configured to hide
    /// `This Mac`. Keeping `This Mac` visible when the VM is off prevents a
    /// crash or reboot from leaving the user with no usable local target.
    pub fn hides_local(&self) -> bool {
        self.supported
            && self.config.enabled
            && self.config.visibility == HostVisibility::SandboxOnly
            && self.is_running()
            && self.verified_id.is_some()
    }

    /// True when the inline Trust protection section inside `This machine`
    /// should expand to reveal sandbox configuration and project folder tools.
    pub fn is_expanded(&self) -> bool {
        self.config.enabled
            || self.busy
            || self.confirm_reset
            || self.feedback.is_some()
            || matches!(
                self.status.phase,
                SandboxPhase::Starting | SandboxPhase::Running | SandboxPhase::Stopping | SandboxPhase::Error
            )
    }

    /// True when the sandbox VM is currently running.
    pub fn is_running(&self) -> bool {
        self.status.phase == SandboxPhase::Running
    }

    /// True when a supervisor VM is running or starting and can be stopped.
    pub fn is_stoppable(&self) -> bool {
        matches!(self.status.phase, SandboxPhase::Running | SandboxPhase::Starting)
    }

    /// True while a lifecycle operation or download is actively in progress.
    pub fn is_working(&self) -> bool {
        self.busy || matches!(self.status.phase, SandboxPhase::Starting | SandboxPhase::Stopping)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_sandbox::{NetworkMode, SandboxEndpoint};

    #[test]
    fn hides_local_only_when_supported_enabled_running_verified_and_sandbox_only() {
        let mut m = SandboxModel { supported: true, ..SandboxModel::default() };
        assert!(!m.hides_local());
        assert!(!m.is_expanded());
        m.config.enabled = true;
        assert!(m.is_expanded());
        assert!(!m.hides_local());
        m.config.visibility = HostVisibility::SandboxOnly;
        // Off VM does not strand the user with This Mac hidden.
        assert!(!m.hides_local());
        let ep = SandboxEndpoint {
            public_key: "a".repeat(52),
            fingerprint: "2222222222222222".into(),
            udp_addr: "127.0.0.1:41234".into(),
            network: NetworkMode::Internet,
            pid: 42,
        };
        m.status = SandboxStatus::running(ep, false);
        m.verified_id = Some(MachineId::new("2222222222222222"));
        assert!(m.hides_local());
        m.config.enabled = false;
        assert!(!m.hides_local());
    }
}
