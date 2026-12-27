//! Read-only microphone views for the UI and automation JSON (`show_mic_pill`,
//! `mic_global_state`, `mic_pane_state`, `mic_target_label`, `mic_json`).

use super::super::super::mic::{MicError, MicPhase, MicState, UnavailableReason};
use super::super::super::pane::Pane;
use super::super::Workspace;
use serde_json::{Value, json};

impl Workspace {
    /// Whether the top-bar global mic pill should be visible (any remote machine
    /// supports `"mic"`, or mic is currently active/errored).
    pub fn show_mic_pill(&self) -> bool {
        self.mic.toggled_on
            || self.mic.error.is_some()
            || self.machines.list.iter().any(|m| &m.id != self.machines.local_id() && m.mic_supported)
    }

    /// Current global state shown by the top-bar mic pill.
    pub fn mic_global_state(&self) -> MicState {
        if let Some(err) = &self.mic.error
            && !self.mic.toggled_on
        {
            return match err {
                MicError::PermissionNeeded => MicState::PermissionNeeded,
                MicError::DeviceLost(d) => MicState::Failed(format!("{d} disconnected")),
                MicError::Failed(why) => MicState::Failed(why.clone()),
            };
        }
        match &self.mic.phase {
            MicPhase::Off => self.idle_focused_mic_state(),
            MicPhase::Starting { .. } => MicState::Starting,
            MicPhase::Live { .. } => MicState::Live,
            MicPhase::Reconnecting { .. } => MicState::Reconnecting,
            MicPhase::Paused(reason) => MicState::Paused(reason.clone()),
        }
    }

    fn idle_focused_mic_state(&self) -> MicState {
        let Some(pane) = self.layout.focused().and_then(|id| self.panes.get(&id)) else {
            return MicState::Off;
        };
        match self.mic_pane_state(pane) {
            Some(s @ (MicState::LiveElsewhere | MicState::OtherLive { .. } | MicState::ListeningMuted)) => s,
            _ => MicState::Off,
        }
    }

    /// Per-pane mic button state for `pane` (`None` for local terminals or
    /// machines that do not support `"mic"`).
    pub fn mic_pane_state(&self, pane: &Pane) -> Option<MicState> {
        if &pane.machine == self.machines.local_id() {
            return None;
        }
        if !self.machines.get(&pane.machine)?.mic_supported {
            return None;
        }
        if let Some(active) = self.active_pane_mic_state(pane.id) {
            return Some(active);
        }
        if let Some(other) = remote_holder_state(pane) {
            return Some(other);
        }
        let listed = pane.terminal.as_ref().and_then(|t| self.listed(&pane.machine, t));
        if listed.is_some_and(|t| !t.mic_ready) {
            return Some(MicState::Unavailable(UnavailableReason::OlderTerminal));
        }
        if pane.presence.mic_recording {
            return Some(MicState::ListeningMuted);
        }
        Some(MicState::Off)
    }

    fn active_pane_mic_state(&self, pane_id: super::super::super::layout::PaneId) -> Option<MicState> {
        if self.mic.phase.active_pane() != Some(pane_id) {
            return None;
        }
        Some(match &self.mic.phase {
            MicPhase::Starting { .. } => MicState::Starting,
            MicPhase::Live { .. } => MicState::Live,
            MicPhase::Reconnecting { .. } => MicState::Reconnecting,
            _ => MicState::Off,
        })
    }

    /// Display name of the currently active mic target terminal (e.g. `"studio · dev"`).
    pub fn mic_target_label(&self) -> Option<String> {
        let pane_id = self.mic.phase.active_pane()?;
        let pane = self.panes.get(&pane_id)?;
        let machine = self.machines.get(&pane.machine).map(|m| m.name.as_str()).unwrap_or("");
        let term = pane.name.as_deref().or(pane.title.as_deref()).unwrap_or("terminal");
        if machine.is_empty() { Some(term.to_string()) } else { Some(format!("{machine} · {term}")) }
    }

    /// Automation JSON snapshot for `state["mic"]` (M10i T10i.6).
    pub fn mic_json(&self) -> Value {
        let state = self.mic_global_state();
        let pause_reason = match &state {
            MicState::Paused(r) => Some(r.as_str()),
            _ => None,
        };
        let (alsa_missing, shared_editors) = self.mic.active_hints();
        json!({
            "visible": self.show_mic_pill(),
            "toggled_on": self.mic.toggled_on,
            "state": state.as_str(),
            "pause_reason": pause_reason,
            "pane": self.mic.phase.active_pane().map(|p| p.to_string()),
            "machine": self.mic.phase.active_machine().map(|m| m.as_str()),
            "target": self.mic_target_label(),
            "level": self.mic.level,
            "device": self.mic.device.as_deref().unwrap_or("system"),
            "testing_meter": self.mic.testing_meter,
            "switched_count": self.mic.switched_count,
            "alsa_plugin_missing": alsa_missing,
            "shared_machine_editors": shared_editors,
        })
    }
}

fn remote_holder_state(pane: &Pane) -> Option<MicState> {
    let holder = pane.presence.mic_by.as_ref()?;
    if holder.is_you && !holder.this_connection {
        return Some(MicState::LiveElsewhere);
    }
    if !holder.is_you {
        let people: Vec<_> =
            pane.presence.watchers.iter().filter_map(|m| m.fingerprint.map(|fp| (fp, m.name.clone()))).collect();
        let colour = holder.fingerprint.map(|fp| crate::model::presence::colour_of(&fp, &people)).unwrap_or(0);
        return Some(MicState::OtherLive { name: holder.name.clone(), colour });
    }
    None
}
