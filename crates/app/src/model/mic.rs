//! Pure microphone pass-through model (M10i T10i.5): all 10 explicit UI
//! states, pause/unavailable reasons, capture-thread commands, and
//! per-machine capability tracking. No OS audio or winit code lives here.

use super::layout::PaneId;
use super::machines::MachineId;
use crate::language::messages::mic as msg;
use crate::language::{Said, Theirs};
use std::time::{Duration, Instant};

/// Maximum time the app keeps `reconnecting` while a `yori-mic/1` stream
/// redials on a session whose main connection still answers (M10i Q3/Q5).
pub const RECONNECT_GRACE: Duration = Duration::from_secs(5);

/// What microphone UI element was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicHit {
    /// Top-bar global microphone toggle pill.
    TopPill,
    /// Pane-bar microphone button on a specific pane.
    Pane(PaneId),
    /// Settings → Microphone opt-in local level meter test toggle.
    SettingsTest,
}

/// Bridge effects for microphone pass-through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicEffect {
    /// Start passing microphone audio into `pane`'s attached terminal on `machine`.
    Start {
        /// The pane.
        pane: PaneId,
        /// Its machine.
        machine: MachineId,
    },
    /// Stop passing microphone audio into `pane`'s attached terminal immediately.
    Stop {
        /// The pane.
        pane: PaneId,
    },
    /// Close all idle `yori-mic/1` transports across machines (mic toggled OFF).
    CloseAll,
}

/// Information returned by a daemon on `MicStart` success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicStartedInfo {
    /// Whether the remote Linux host has the ALSA PulseAudio plugin installed.
    pub alsa_pulse_plugin: bool,
    /// Whether another person has Editor access on the remote machine.
    pub shared_machine_editors: bool,
}

/// Why the global live microphone is currently paused on the focused pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseReason {
    /// Focused pane is not a terminal (viewer, Changes, Settings, etc.).
    NonTerminal,
    /// Focused terminal runs on this local machine (uses host mic directly).
    LocalTerminal,
    /// Focused remote terminal is driven by another person (never silently steals).
    Watching {
        /// Name of the current driver, if any.
        driver: Option<String>,
    },
    /// You have Viewer role in this shared session.
    ViewerRole,
    /// Terminal was started before microphone pass-through support (`!mic_ready`).
    TerminalNotReady,
    /// Remote daemon does not advertise the `"mic"` capability.
    UnsupportedMachine,
    /// Remote machine is not answering or offline.
    Disconnected,
}

impl PauseReason {
    /// Machine-readable reason name for automation JSON.
    pub fn as_str(&self) -> &'static str {
        match self {
            PauseReason::NonTerminal => "non_terminal",
            PauseReason::LocalTerminal => "local_terminal",
            PauseReason::Watching { .. } => "watching",
            PauseReason::ViewerRole => "viewer_role",
            PauseReason::TerminalNotReady => "terminal_not_ready",
            PauseReason::UnsupportedMachine => "unsupported_machine",
            PauseReason::Disconnected => "disconnected",
        }
    }

    /// Human-readable label shown in the top-bar pill while paused.
    pub fn label(&self) -> Said {
        match self {
            PauseReason::NonTerminal => msg::paused_other().into(),
            PauseReason::LocalTerminal => msg::paused_local().into(),
            PauseReason::Watching { driver: Some(name) } => msg::paused_watching(Theirs::name(name)).into(),
            PauseReason::Watching { driver: None } => msg::paused_watching_none().into(),
            PauseReason::ViewerRole => msg::paused_viewer().into(),
            PauseReason::TerminalNotReady => msg::paused_not_ready().into(),
            PauseReason::UnsupportedMachine => msg::paused_unsupported().into(),
            PauseReason::Disconnected => msg::paused_disconnected().into(),
        }
    }
}

/// Why microphone pass-through is unavailable on a remote terminal pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnavailableReason {
    /// Remote daemon does not advertise `"mic"`.
    OlderDaemon,
    /// Remote terminal was started with `mic_ready == false`.
    OlderTerminal,
}

/// Explicit UI state of the microphone (all 10 states of M10i Q3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicState {
    /// Off; OS microphone closed.
    Off,
    /// Opening OS capture / waiting for `MicStarted`.
    Starting,
    /// Actively streaming live audio to the target terminal.
    Live,
    /// Redialing `yori-mic/1` (up to [`RECONNECT_GRACE`]) while session answers.
    Reconnecting,
    /// Global mic is ON, paused because the focused pane is ineligible.
    Paused(PauseReason),
    /// Live on this terminal from your own other window/device (D26).
    LiveElsewhere,
    /// Another shared-session member is passing their mic to this terminal.
    OtherLive {
        /// Collaborator's display name.
        name: String,
        /// Member colour index.
        colour: usize,
    },
    /// A program inside the terminal has an open recording stream while mic is off.
    ListeningMuted,
    /// OS microphone permission denied or revoked.
    PermissionNeeded,
    /// Non-permission capture or stream failure.
    Failed(String),
    /// Remote daemon or terminal cannot accept microphone pass-through.
    Unavailable(UnavailableReason),
}

impl MicState {
    /// Stable state identifier for automation JSON (`state["mic"]["state"]` and
    /// `panes[].bar.mic.state`).
    pub fn as_str(&self) -> &'static str {
        match self {
            MicState::Off => "off",
            MicState::Starting => "starting",
            MicState::Live => "live",
            MicState::Reconnecting => "reconnecting",
            MicState::Paused(_) => "paused",
            other => other.status_str(),
        }
    }

    fn status_str(&self) -> &'static str {
        match self {
            MicState::LiveElsewhere => "live_elsewhere",
            MicState::OtherLive { .. } => "other_live",
            MicState::ListeningMuted => "listening_muted",
            MicState::PermissionNeeded => "permission_needed",
            MicState::Failed(_) => "failed",
            MicState::Unavailable(_) => "unavailable",
            _ => "off",
        }
    }

    /// Whether this state represents an actively open hot microphone on this
    /// window (never dropped from narrow pane bars).
    pub fn is_hot(&self) -> bool {
        matches!(self, MicState::Live | MicState::Starting | MicState::Reconnecting)
    }
}

/// Internal lifecycle phase while the global microphone toggle is ON.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MicPhase {
    /// Global mic is OFF.
    #[default]
    Off,
    /// `MicStart` in flight for `pane` on `machine`.
    Starting {
        /// Target pane.
        pane: PaneId,
        /// Target machine.
        machine: MachineId,
    },
    /// Actively streaming audio to `pane` on `machine`.
    Live {
        /// Target pane.
        pane: PaneId,
        /// Target machine.
        machine: MachineId,
        /// Whether remote host has the ALSA PulseAudio plugin.
        alsa_pulse_plugin: bool,
        /// Whether remote machine has shared editors.
        shared_machine_editors: bool,
    },
    /// Reconnecting `yori-mic/1` for `pane` on `machine` within [`RECONNECT_GRACE`].
    Reconnecting {
        /// Target pane.
        pane: PaneId,
        /// Target machine.
        machine: MachineId,
        /// When reconnecting began.
        since: Instant,
    },
    /// Global mic is ON, paused because the focused pane is ineligible.
    Paused(PauseReason),
}

impl MicPhase {
    /// The pane currently targeted by an active stream (`Starting`, `Live`, or
    /// `Reconnecting`), if any.
    pub fn active_pane(&self) -> Option<PaneId> {
        match self {
            MicPhase::Starting { pane, .. } | MicPhase::Live { pane, .. } | MicPhase::Reconnecting { pane, .. } => {
                Some(*pane)
            }
            MicPhase::Off | MicPhase::Paused(_) => None,
        }
    }

    /// The machine currently targeted by an active stream, if any.
    pub fn active_machine(&self) -> Option<&MachineId> {
        match self {
            MicPhase::Starting { machine, .. }
            | MicPhase::Live { machine, .. }
            | MicPhase::Reconnecting { machine, .. } => Some(machine),
            MicPhase::Off | MicPhase::Paused(_) => None,
        }
    }
}

/// Error remembered by the model after capture or permission failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicError {
    /// OS denied or revoked microphone permission.
    PermissionNeeded,
    /// Pinned input device was unplugged or missing.
    DeviceLost(String),
    /// General capture or stream failure.
    Failed(String),
}

/// Instructions emitted by the pure model for the UI layer's capture worker
/// (mirrors [`super::workspace::Say`] for Echo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicCommand {
    /// Open OS microphone capture in streaming mode on `device` (`None` = default).
    OpenStream {
        /// Persisted `mic_device` identifier, or `None` for system default.
        device: Option<String>,
    },
    /// Open OS microphone capture in local-only Settings test meter mode.
    OpenTestMeter {
        /// Persisted `mic_device` identifier, or `None` for system default.
        device: Option<String>,
    },
    /// Close OS microphone capture completely.
    CloseCapture,
}

/// Pure microphone state held inside [`super::workspace::Workspace`].
#[derive(Debug, Default)]
pub struct MicModel {
    /// Whether the user's global live microphone toggle is ON.
    pub toggled_on: bool,
    /// Current stream phase.
    pub phase: MicPhase,
    /// Latest throttled RMS input level (`0.0..=1.0`); zero while off.
    pub level: f32,
    /// Last error (cleared when toggling ON again or when permission is granted).
    pub error: Option<MicError>,
    /// Whether the Settings → Microphone opt-in test meter is active.
    pub testing_meter: bool,
    /// Selected `mic_device` setting (`None` = system default).
    pub device: Option<String>,
    /// Discovered OS input devices as `(id, display_name)`.
    pub devices: Vec<(String, String)>,
    /// Pending commands for the UI capture thread.
    pending_capture: Vec<MicCommand>,
    /// Number of terminal focus switches while live (for tests and telemetry).
    pub switched_count: u64,
    /// Whether capture is currently requested open in stream mode.
    pub(crate) capture_open: bool,
    /// Pane explicitly paused by daemon `MicStopped` (RoleChanged/ControlMoved/
    /// TerminalEnded) so `mic_reconcile` does not re-start before listing/status catches up.
    pub(crate) blocked_pane: Option<(PaneId, PauseReason)>,
}

impl MicModel {
    /// Take pending commands for the UI capture thread.
    pub fn take_capture_commands(&mut self) -> Vec<MicCommand> {
        std::mem::take(&mut self.pending_capture)
    }

    /// Queue a capture command, coalescing redundant opens/closes.
    pub(crate) fn push_capture(&mut self, cmd: MicCommand) {
        match &cmd {
            MicCommand::OpenStream { .. } => self.capture_open = true,
            MicCommand::CloseCapture => {
                self.capture_open = false;
                self.level = 0.0;
            }
            MicCommand::OpenTestMeter { .. } => {}
        }
        self.pending_capture.push(cmd);
    }

    /// Whether the microphone is currently actively streaming (`Live`).
    pub fn is_live(&self) -> bool {
        matches!(self.phase, MicPhase::Live { .. })
    }

    /// Whether the microphone is actively hot (`Starting`, `Live`, or `Reconnecting`).
    pub fn is_hot(&self) -> bool {
        matches!(self.phase, MicPhase::Starting { .. } | MicPhase::Live { .. } | MicPhase::Reconnecting { .. })
    }

    /// Whether any remote streaming or local test meter requires level updates.
    pub fn needs_level(&self) -> bool {
        self.testing_meter || matches!(self.phase, MicPhase::Live { .. } | MicPhase::Starting { .. })
    }

    /// Available devices as `(id, name)` pairs for Settings dropdown.
    pub fn devices(&self) -> &[(String, String)] {
        &self.devices
    }

    /// Update the discovered input device list.
    pub fn set_devices(&mut self, devices: Vec<(String, String)>) {
        self.devices = devices;
    }

    /// Informational privacy/ALSA hints for the active live stream.
    pub fn active_hints(&self) -> (bool, bool) {
        match self.phase {
            MicPhase::Live { alsa_pulse_plugin, shared_machine_editors, .. } => {
                (!alsa_pulse_plugin, shared_machine_editors)
            }
            _ => (false, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mic_state_names_and_hot_flags_match_gate() {
        assert_eq!(MicState::Off.as_str(), "off");
        assert!(!MicState::Off.is_hot());
        assert_eq!(MicState::Live.as_str(), "live");
        assert!(MicState::Live.is_hot());
        assert!(MicState::Starting.is_hot());
        assert!(MicState::Reconnecting.is_hot());
        assert!(!MicState::Paused(PauseReason::NonTerminal).is_hot());
        assert_eq!(MicState::ListeningMuted.as_str(), "listening_muted");
        assert_eq!(MicState::LiveElsewhere.as_str(), "live_elsewhere");
        assert_eq!(MicState::PermissionNeeded.as_str(), "permission_needed");
    }
}
