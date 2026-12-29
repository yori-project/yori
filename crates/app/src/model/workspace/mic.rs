//! Global focus-following microphone orchestration in [`Workspace`] (M10i T10i.5).
//!
//! Turning the microphone ON opens capture once and automatically follows the
//! currently focused eligible remote terminal pane across panes, tabs, windows,
//! and machines; focusing an ineligible pane pauses cleanly; losing OS app focus
//! keeps streaming; Echo is suppressed while live; sleep/lock/disconnect/quit
//! auto-off completely.

#[cfg(test)]
mod tests;
mod view;

use super::super::layout::PaneId;
use super::super::machines::{MachineId, Reach};
use super::super::mic::{MicCommand, MicEffect, MicError, MicPhase, MicStartedInfo, PauseReason, RECONNECT_GRACE};
use super::super::pane::{Pane, Status};
use super::{Effect, Workspace};
use crate::language::messages::mic as msg;
use crate::language::{Said, Theirs};
use std::time::Instant;
use yori_proto::mic::MicStopReason;

/// Outcome of checking whether a pane can currently receive live microphone audio.
enum Eligibility {
    Ready { pane: PaneId, machine: MachineId },
    Paused(PauseReason),
}

impl Workspace {
    /// Human-initiated global microphone toggle (`mic.toggle` / `⌘⇧M` / top-bar pill).
    pub fn mic_toggle(&mut self) -> Result<(), Said> {
        if self.mic.toggled_on {
            self.mic_turn_off(None);
            return Ok(());
        }
        self.mic.error = None;
        self.mic.blocked_pane = None;
        if self.mic.testing_meter {
            self.mic.testing_meter = false;
            self.mic.push_capture(MicCommand::CloseCapture);
        }
        self.mic.toggled_on = true;
        self.mic_reconcile();
        Ok(())
    }

    /// Click on a specific pane's mic button: focuses that pane, takes over if
    /// live elsewhere (D26), turns off if already live on it, or turns global mic ON.
    pub fn mic_toggle_pane(&mut self, pane: PaneId) -> Result<(), Said> {
        self.focus(pane);
        if self.mic.toggled_on && self.mic.phase.active_pane().is_some_and(|active| self.panes.are_one(active, pane)) {
            self.mic_turn_off(None);
            return Ok(());
        }
        self.mic.error = None;
        self.mic.blocked_pane = None;
        if self.mic.testing_meter {
            self.mic.testing_meter = false;
            self.mic.push_capture(MicCommand::CloseCapture);
        }
        self.mic.toggled_on = true;
        self.mic_reconcile();
        Ok(())
    }

    /// Toggle the opt-in Settings → Microphone local level meter test (opens OS
    /// mic locally without streaming to any machine).
    pub fn mic_toggle_test_meter(&mut self) {
        if self.mic.toggled_on {
            return;
        }
        self.mic.testing_meter = !self.mic.testing_meter;
        if self.mic.testing_meter {
            self.mic.error = None;
            self.mic.push_capture(MicCommand::OpenTestMeter { device: self.mic.device.clone() });
        } else {
            self.mic.push_capture(MicCommand::CloseCapture);
        }
    }

    /// Hard auto-off (system sleep/lock, app quit, machine disconnect, pinned
    /// device lost, permission revoked, reconnect timeout). Closes the OS
    /// microphone completely and never silently resumes (M10i Q5).
    pub fn mic_turn_off(&mut self, notice: Option<Said>) {
        if let Some(old_pane) = self.mic.phase.active_pane() {
            self.effects.push(Effect::Mic(MicEffect::Stop { pane: old_pane }));
        }
        if self.mic.toggled_on || self.mic.capture_open || self.mic.testing_meter {
            self.effects.push(Effect::Mic(MicEffect::CloseAll));
            self.mic.push_capture(MicCommand::CloseCapture);
        }
        self.mic.toggled_on = false;
        self.mic.testing_meter = false;
        self.mic.blocked_pane = None;
        self.mic.phase = MicPhase::Off;
        self.mic.level = 0.0;
        if let Some(text) = notice {
            self.win_mut().message = Some(text);
        }
    }

    /// Reconcile the global live microphone against whichever pane currently
    /// has focus in the active window (called on focus, tab, pane, presence,
    /// and machine state changes).
    pub fn mic_reconcile(&mut self) {
        if self.mic.testing_meter && self.keyboard_pane() != self.settings_tab {
            self.mic.testing_meter = false;
            self.mic.push_capture(MicCommand::CloseCapture);
        }
        if !self.mic.toggled_on {
            return;
        }
        if let Some((blocked, _)) = &self.mic.blocked_pane
            && self.keyboard_pane() != Some(*blocked)
        {
            self.mic.blocked_pane = None;
        }
        match self.focused_mic_eligibility() {
            Eligibility::Ready { pane, machine } => self.mic_route_to(pane, machine),
            Eligibility::Paused(reason) => self.mic_pause_or_disconnect(reason),
        }
    }

    fn mic_route_to(&mut self, pane: PaneId, machine: MachineId) {
        if self.mic.phase.active_pane() == Some(pane) {
            return;
        }
        if let Some(old_pane) = self.mic.phase.active_pane() {
            self.effects.push(Effect::Mic(MicEffect::Stop { pane: old_pane }));
            self.mic.switched_count += 1;
        }
        // Suppress Echo whenever the mic goes live (M10i Q5).
        self.stop_echo();
        if !self.mic.capture_open {
            self.mic.push_capture(MicCommand::OpenStream { device: self.mic.device.clone() });
        }
        self.mic.phase = MicPhase::Starting { pane, machine: machine.clone() };
        self.effects.push(Effect::Mic(MicEffect::Start { pane, machine }));
    }

    fn mic_pause_or_disconnect(&mut self, reason: PauseReason) {
        if reason == PauseReason::Disconnected && self.mic.phase.active_pane().is_some() {
            self.mic_turn_off(Some(msg::paused_disconnected().into()));
            return;
        }
        if let Some(old_pane) = self.mic.phase.active_pane() {
            self.effects.push(Effect::Mic(MicEffect::Stop { pane: old_pane }));
        }
        self.mic.phase = MicPhase::Paused(reason);
    }

    fn focused_mic_eligibility(&self) -> Eligibility {
        let Some(pane_id) = self.keyboard_pane() else {
            return Eligibility::Paused(PauseReason::NonTerminal);
        };
        if let Some((blocked, reason)) = &self.mic.blocked_pane
            && *blocked == pane_id
        {
            return Eligibility::Paused(reason.clone());
        }
        if self.is_non_terminal_pane(pane_id) {
            return Eligibility::Paused(PauseReason::NonTerminal);
        }
        let Some(pane) = self.panes.get(&pane_id) else {
            return Eligibility::Paused(PauseReason::NonTerminal);
        };
        self.pane_mic_eligibility(pane)
    }

    fn is_non_terminal_pane(&self, pane_id: PaneId) -> bool {
        self.settings_tab == Some(pane_id)
            || self.viewers.contains_key(&pane_id)
            || self.changes.contains_key(&pane_id)
            || self.history.contains_key(&pane_id)
            || self.worktrees.views.contains_key(&pane_id)
            || self.agents_view.pane == Some(pane_id)
    }

    fn pane_mic_eligibility(&self, pane: &Pane) -> Eligibility {
        if &pane.machine == self.machines.local_id() {
            return Eligibility::Paused(PauseReason::LocalTerminal);
        }
        let Some(machine) = self.machines.get(&pane.machine) else {
            return Eligibility::Paused(PauseReason::Disconnected);
        };
        if !matches!(machine.reach, Reach::Online { .. }) || pane.status != Status::Live {
            return Eligibility::Paused(PauseReason::Disconnected);
        }
        if !machine.mic_supported {
            return Eligibility::Paused(PauseReason::UnsupportedMachine);
        }
        self.terminal_mic_eligibility(pane)
    }

    fn terminal_mic_eligibility(&self, pane: &Pane) -> Eligibility {
        let Some(tid) = &pane.terminal else {
            return Eligibility::Paused(PauseReason::NonTerminal);
        };
        if !self.listed(&pane.machine, tid).is_some_and(|t| t.mic_ready) {
            return Eligibility::Paused(PauseReason::TerminalNotReady);
        }
        if self.role_in_pane(pane) == Some(yori_client::Role::Viewer) {
            return Eligibility::Paused(PauseReason::ViewerRole);
        }
        if let Some(driver) = &pane.presence.driver
            && !driver.is_you
        {
            return Eligibility::Paused(PauseReason::Watching { driver: Some(driver.name.clone()) });
        }
        Eligibility::Ready { pane: pane.id, machine: pane.machine.clone() }
    }

    /// Daemon answered `MicStart` for `pane`.
    pub fn on_mic_started(&mut self, pane: PaneId, result: Result<MicStartedInfo, Said>) {
        if !self.mic.toggled_on || self.mic.phase.active_pane() != Some(pane) {
            if result.is_ok() {
                self.effects.push(Effect::Mic(MicEffect::Stop { pane }));
            }
            return;
        }
        let Some(machine) = self.mic.phase.active_machine().cloned() else { return };
        match result {
            Ok(info) => {
                self.stop_echo();
                self.mic.phase = MicPhase::Live {
                    pane,
                    machine,
                    alsa_pulse_plugin: info.alsa_pulse_plugin,
                    shared_machine_editors: info.shared_machine_editors,
                };
            }
            Err(why) => {
                let text = self.languages.show(&why).text().to_string();
                self.mic.error = Some(MicError::Failed(text));
                self.mic_turn_off(Some(why));
            }
        }
    }

    /// Daemon sent `Event::MicStopped(reason)` for `pane`.
    pub fn on_mic_stopped(&mut self, pane: PaneId, reason: MicStopReason) {
        if self.mic.phase.active_pane() != Some(pane) {
            return;
        }
        match reason {
            MicStopReason::StreamLost => self.mic_stream_lost(pane),
            MicStopReason::ControlMoved => {
                self.effects.push(Effect::Mic(MicEffect::Stop { pane }));
                let reason = PauseReason::Watching { driver: None };
                self.mic.blocked_pane = Some((pane, reason.clone()));
                self.mic.phase = MicPhase::Paused(reason);
                self.win_mut().message = Some(msg::stopped_control().into());
            }
            MicStopReason::RoleChanged => {
                self.effects.push(Effect::Mic(MicEffect::Stop { pane }));
                let reason = PauseReason::ViewerRole;
                self.mic.blocked_pane = Some((pane, reason.clone()));
                self.mic.phase = MicPhase::Paused(reason);
                self.win_mut().message = Some(msg::stopped_role().into());
            }
            MicStopReason::TakenOver => self.mic_turn_off(Some(msg::stopped_taken_over().into())),
            MicStopReason::TerminalEnded => {
                self.effects.push(Effect::Mic(MicEffect::Stop { pane }));
                let reason = PauseReason::NonTerminal;
                self.mic.blocked_pane = Some((pane, reason.clone()));
                self.mic.phase = MicPhase::Paused(reason);
            }
            MicStopReason::HelperUnavailable => {
                self.mic.error = Some(MicError::Failed("remote audio helper unavailable".into()));
                self.mic_turn_off(Some(msg::stopped_helper().into()));
            }
        }
    }

    fn mic_stream_lost(&mut self, pane: PaneId) {
        let machine = self.mic.phase.active_machine().cloned();
        let still_online = machine
            .as_ref()
            .and_then(|m| self.machines.get(m))
            .is_some_and(|m| matches!(m.reach, Reach::Online { .. }));
        if self.mic.toggled_on
            && still_online
            && let Some(machine) = machine
        {
            self.mic.phase = MicPhase::Reconnecting { pane, machine: machine.clone(), since: Instant::now() };
            self.effects.push(Effect::Mic(MicEffect::Start { pane, machine }));
        } else {
            self.mic_turn_off(Some(msg::stopped_stream().into()));
        }
    }

    /// Handle an event from the local OS capture worker thread.
    pub fn on_mic_capture_event(&mut self, event: crate::ui::mic::CaptureEvent) {
        use crate::ui::mic::CaptureEvent;
        match event {
            CaptureEvent::Level(rms) if self.mic.needs_level() => self.mic.level = rms,
            CaptureEvent::Level(_) => {}
            CaptureEvent::PermissionDenied => {
                self.mic.error = Some(MicError::PermissionNeeded);
                self.mic_turn_off(Some(msg::permission_needed().into()));
            }
            CaptureEvent::DeviceLost(dev) => {
                self.mic.error = Some(MicError::DeviceLost(dev.clone()));
                self.mic_turn_off(Some(msg::device_lost(Theirs::name(dev)).into()));
            }
            CaptureEvent::Failed(why) => {
                self.mic.error = Some(MicError::Failed(why.clone()));
                self.mic_turn_off(Some(msg::failed(Theirs::error(why)).into()));
            }
        }
    }

    /// Update whether `machine` advertises the `"mic"` capability.
    pub fn on_mic_supported(&mut self, machine: MachineId, supported: bool) {
        if let Some(m) = self.machines.get_mut(&machine) {
            m.mic_supported = supported;
        }
        self.mic_reconcile();
    }

    /// Timer check for the 5 s `reconnecting` grace window (returns `None` when
    /// idle so zero timers run while mic is off or live).
    pub fn mic_turn(&mut self, now: Instant) -> Option<Instant> {
        let MicPhase::Reconnecting { since, .. } = self.mic.phase else {
            return None;
        };
        let deadline = since + RECONNECT_GRACE;
        if now >= deadline {
            self.mic_turn_off(Some(msg::stopped_stream().into()));
            return None;
        }
        Some(deadline)
    }
}
