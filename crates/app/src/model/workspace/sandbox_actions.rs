//! User-triggered sandbox control actions from Settings → Machines.

use super::super::machines::MachineId;
use super::super::sandbox::{
    HostVisibility, ProgressStage, SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxHit, SandboxModel,
    SandboxOperation, SandboxPhase,
};
pub use super::super::sandbox::{SandboxCloneTarget, SandboxMountTarget};
use super::machine_settings::Section;
use super::{Effect, Workspace};
use std::path::PathBuf;

impl Workspace {
    /// True when Settings → Machines is open and needs an active spinner tick.
    pub fn sandbox_spins(&self) -> bool {
        self.sandbox.supported
            && self.sandbox.snapshot_received
            && self.sandbox.is_working()
            && self.settings_section == Section::Machines
            && self.settings_tab.is_some()
    }

    /// True when `machine` is a sandbox VM for OSC 52 clipboard protection
    /// (checks cached `verified_id`, live `sandbox_id`, and `Machine::is_sandbox`).
    pub fn is_sandbox_machine(&self, machine: &MachineId) -> bool {
        self.sandbox.verified_id.as_ref().is_some_and(|id| id == machine)
            || self.machines.sandbox_id.as_ref().is_some_and(|id| id == machine)
            || self.machines.get(machine).is_some_and(|m| m.is_sandbox)
    }

    /// Handle a click on a control in the Settings → Machines sandbox card.
    pub fn press_sandbox(&mut self, hit: SandboxHit) {
        if !self.sandbox.supported {
            return;
        }
        if hit == SandboxHit::CancelReset {
            self.clear_reset_confirmation();
            return;
        }
        if let SandboxHit::Visibility(vis) = hit {
            self.clear_reset_confirmation();
            self.set_sandbox_visibility(vis);
            return;
        }
        if !self.sandbox.snapshot_received || self.sandbox.busy {
            return;
        }
        self.dispatch_sandbox_action(hit);
    }

    fn dispatch_sandbox_action(&mut self, hit: SandboxHit) {
        match hit {
            SandboxHit::Start => self.start_sandbox(),
            SandboxHit::Stop => self.stop_sandbox(),
            SandboxHit::Restart => self.restart_sandbox(),
            SandboxHit::AskReset => {
                self.sandbox.confirm_reset = true;
                self.sandbox.confirm_reset_generation = self.sandbox.generation;
            }
            SandboxHit::ConfirmReset => self.confirm_sandbox_reset(),
            SandboxHit::RepairImage => self.repair_sandbox_image(),
            SandboxHit::PickMount | SandboxHit::PickClone => {}
            other => self.apply_sandbox_option(other),
        }
    }

    fn apply_sandbox_option(&mut self, hit: SandboxHit) {
        self.clear_reset_confirmation();
        match hit {
            SandboxHit::Visibility(vis) => self.set_sandbox_visibility(vis),
            SandboxHit::Network(net) if self.sandbox.config.network != net => {
                self.sandbox.config.network = net;
                self.queue_sandbox_effect(SandboxEffect::PatchConfig(SandboxConfigPatch {
                    network: Some(net),
                    ..Default::default()
                }));
            }
            SandboxHit::SetRosetta(enabled) if self.sandbox.config.rosetta != enabled => {
                self.sandbox.config.rosetta = enabled;
                self.queue_sandbox_effect(SandboxEffect::PatchConfig(SandboxConfigPatch {
                    rosetta: Some(enabled),
                    ..Default::default()
                }));
            }
            SandboxHit::RemoveMount { guest_name, host_path }
                if self
                    .sandbox
                    .config
                    .mounts
                    .iter()
                    .any(|m| m.guest_name == guest_name && m.host_path == host_path) =>
            {
                self.queue_sandbox_effect(SandboxEffect::RemoveMount { guest_name, expected_host_path: host_path });
            }
            _ => {}
        }
    }

    /// Capture the active watch connection epoch and sandbox generation before
    /// opening the OS folder picker for adding a read-write mount.
    pub fn sandbox_mount_target(&self) -> Option<SandboxMountTarget> {
        (self.sandbox.snapshot_received && !self.sandbox.busy && self.sandbox.connection_epoch > 0).then_some(
            SandboxMountTarget {
                epoch: self.sandbox.connection_epoch,
                generation: self.sandbox.generation.unwrap_or(0),
            },
        )
    }

    /// Mount a host project folder read-write into `/workspace/<name>`,
    /// rejecting the selection if the sandbox disconnected, became busy, was
    /// replaced, or reconnected while the picker was open.
    pub fn submit_sandbox_mount_for(&mut self, path: PathBuf, target: SandboxMountTarget) {
        if path.as_os_str().is_empty() {
            return;
        }
        if self.sandbox_mount_target() != Some(target) {
            self.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
            return;
        }
        self.sandbox.confirm_reset = false;
        self.queue_sandbox_effect(SandboxEffect::AddMount {
            host_path: path,
            expected_generation: Some(target.generation),
        });
    }

    /// Mount a host project folder read-write into `/workspace/<name>`.
    pub fn submit_sandbox_mount(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() {
            return;
        }
        if !self.sandbox.snapshot_received || self.sandbox.busy {
            self.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
            return;
        }
        let expected_generation = Some(self.sandbox.generation.unwrap_or(0));
        self.sandbox.confirm_reset = false;
        self.queue_sandbox_effect(SandboxEffect::AddMount { host_path: path, expected_generation });
    }

    /// Capture the currently verified running sandbox target before opening the
    /// OS folder picker for cloning, requiring an authoritative generation and
    /// verified public key so the daemon can enforce identity binding.
    pub fn sandbox_clone_target(&self) -> Option<SandboxCloneTarget> {
        if !self.sandbox.snapshot_received
            || self.sandbox.busy
            || self.sandbox.phase != SandboxPhase::Running
            || self.sandbox.live_verified_id.is_none()
        {
            return None;
        }
        let generation = self.sandbox.generation?;
        let verified_key = self
            .sandbox
            .last_authoritative
            .as_ref()
            .map(|s| s.verified_public_key.clone())
            .filter(|k| !k.is_empty())?;
        Some(SandboxCloneTarget { epoch: self.sandbox.connection_epoch, generation, verified_key })
    }

    /// Clone a host project folder into `/home/yori/projects/`, rejecting the
    /// request if the sandbox identity or watch epoch changed while the folder
    /// picker was open.
    pub fn submit_sandbox_clone_for(&mut self, path: PathBuf, target: SandboxCloneTarget) {
        if path.as_os_str().is_empty() {
            return;
        }
        if self.sandbox_clone_target().as_ref() != Some(&target) {
            self.sandbox.record_client_notice(SandboxFeedback::CloneTargetChanged);
            return;
        }
        self.queue_sandbox_clone(path, Some(target.generation), Some(target.verified_key));
    }

    /// Clone a host project folder into `/home/yori/projects/` using the current snapshot target.
    pub fn submit_sandbox_clone(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() {
            return;
        }
        let Some(target) = self.sandbox_clone_target() else { return };
        self.queue_sandbox_clone(path, Some(target.generation), Some(target.verified_key));
    }

    pub(super) fn clear_stale_phase_feedback(&mut self) {
        let stale = match &self.sandbox.feedback {
            Some(SandboxFeedback::Running) => self.sandbox.phase != SandboxPhase::Running,
            Some(SandboxFeedback::Stopped) => self.sandbox.phase != SandboxPhase::Off,
            Some(SandboxFeedback::Mounted { guest_name }) => {
                let want_host = self.sandbox.feedback_target.as_ref().and_then(|(_, h)| h.as_deref());
                let still_mounted = self
                    .sandbox
                    .config
                    .mounts
                    .iter()
                    .any(|m| m.guest_name == *guest_name && want_host.is_none_or(|h| m.host_path == h));
                !still_mounted
                    || self.sandbox.feedback_target.as_ref().is_some_and(|(g, _)| *g != self.sandbox.generation)
            }
            Some(SandboxFeedback::Cloned { .. }) => {
                self.sandbox.phase != SandboxPhase::Running
                    || self
                        .sandbox
                        .feedback_target
                        .as_ref()
                        .is_some_and(|(g, k)| !self.clone_target_matches(*g, k.as_deref()))
            }
            _ => false,
        };
        if stale {
            self.sandbox.set_feedback(None, None);
        }
    }

    pub(super) fn clone_target_matches(
        &self,
        expected_generation: Option<u64>,
        expected_verified_key: Option<&str>,
    ) -> bool {
        self.sandbox.clone_target_matches(expected_generation, expected_verified_key)
    }

    fn queue_sandbox_clone(
        &mut self,
        host_path: PathBuf,
        expected_generation: Option<u64>,
        expected_verified_key: Option<String>,
    ) {
        self.sandbox.confirm_reset = false;
        self.sandbox.progress =
            Some(SandboxModel::indeterminate(ProgressStage::Cloning, "Cloning project into sandbox…"));
        self.queue_sandbox_effect(SandboxEffect::CloneProject {
            host_path,
            expected_generation,
            expected_verified_key,
        });
    }

    fn start_sandbox(&mut self) {
        if self.sandbox.is_stoppable() || self.sandbox.phase == SandboxPhase::Unknown {
            return;
        }
        self.sandbox.confirm_reset = false;
        let label = if self.sandbox.phase == SandboxPhase::ImageMissing {
            "Preparing first-time sandbox setup…"
        } else {
            "Starting sandbox…"
        };
        self.sandbox.phase = SandboxPhase::Starting;
        self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Booting, label));
        self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::Start));
    }

    fn stop_sandbox(&mut self) {
        if !self.sandbox.is_stoppable() {
            return;
        }
        self.sandbox.confirm_reset = false;
        self.sandbox.config.enabled = false;
        self.sandbox.phase = SandboxPhase::Stopping;
        self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Stopping, "Stopping sandbox…"));
        self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::Stop));
    }

    fn restart_sandbox(&mut self) {
        if !self.sandbox.is_running() || !self.sandbox.restart_needed {
            return;
        }
        self.sandbox.confirm_reset = false;
        self.sandbox.phase = SandboxPhase::Starting;
        self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Booting, "Restarting sandbox…"));
        self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::Restart));
    }

    fn confirm_sandbox_reset(&mut self) {
        if !self.sandbox.confirm_reset || self.sandbox.confirm_reset_generation != self.sandbox.generation {
            self.clear_reset_confirmation();
            return;
        }
        let expected_generation = Some(self.sandbox.confirm_reset_generation.unwrap_or(0));
        self.clear_reset_confirmation();
        self.sandbox.config.enabled = false;
        self.sandbox.phase = SandboxPhase::Stopping;
        self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Resetting, "Resetting sandbox disk…"));
        self.queue_sandbox_effect(SandboxEffect::ResetDisk { expected_generation });
    }

    fn clear_reset_confirmation(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.confirm_reset_generation = None;
    }

    fn repair_sandbox_image(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.phase = SandboxPhase::Starting;
        self.sandbox.progress =
            Some(SandboxModel::indeterminate(ProgressStage::Checking, "Checking signed sandbox image…"));
        self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::RepairImage));
    }

    fn set_sandbox_visibility(&mut self, vis: HostVisibility) {
        if self.sandbox.visibility == vis && self.sandbox.visibility_explicit {
            return;
        }
        (self.sandbox.visibility, self.sandbox.visibility_explicit, self.layout_changed) = (vis, true, true);
        self.sync_sandbox_machine_state();
        self.try_open_deferred_default_shell();
    }

    fn queue_sandbox_effect(&mut self, effect: SandboxEffect) {
        if effect.is_lifecycle() {
            self.sandbox.deferred_operation_error = None;
        }
        if !self.sandbox.feedback_from_problem {
            self.sandbox.set_feedback(None, None);
        }
        self.sandbox.pending_rpc_lifecycle.push_back(effect.is_lifecycle());
        (self.sandbox.pending_rpcs, self.sandbox.busy, self.sandbox.pending_discarded_feedback) =
            (self.sandbox.pending_rpcs + 1, true, None);
        self.sync_sandbox_machine_state();
        self.effects.push(Effect::Sandbox { epoch: self.sandbox.connection_epoch, effect });
    }

    pub(super) fn sync_sandbox_machine_state(&mut self) {
        let (hide, block_launch, id) = (
            self.sandbox.hides_local(),
            super::start::sandbox_routing_pending(&self.sandbox),
            self.sandbox.machine_id(),
        );
        if (self.machines.sandbox_hides_local, self.machines.sandbox_blocks_local_launch) == (hide, block_launch)
            && self.machines.sandbox_id == id
        {
            return;
        }
        (self.machines.sandbox_hides_local, self.machines.sandbox_blocks_local_launch) = (hide, block_launch);
        self.machines.set_sandbox_id(id);
        self.windows.values_mut().for_each(|w| {
            w.new_tab_menu = None;
            w.quick_more = None;
            w.quick_group = None;
        });
        self.refresh_jump();
        self.keep_machines();
        self.enforce_sandbox_clipboard_guard();
    }

    pub(super) fn on_sandbox_discarded(&mut self, feedback: SandboxFeedback) {
        let was_current = self.finish_pending_rpc();
        if was_current && self.sandbox.pending_rpcs == 0 {
            if let Some(ws) = self.sandbox.pending_watch_state.take() {
                self.apply_daemon_sandbox_state(ws);
            } else {
                self.restore_authoritative_sandbox_state();
            }
        }
        if !self.sandbox.watch_stopped {
            if self.sandbox.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
                (self.sandbox.pending_discarded_feedback, self.sandbox.pending_discarded_target) =
                    (Some(feedback), None);
            } else {
                if !self.sandbox.snapshot_received || feedback == SandboxFeedback::CloneOutcomeUnknown {
                    (self.sandbox.pending_discarded_feedback, self.sandbox.pending_discarded_target) =
                        (Some(feedback.clone()), None);
                }
                self.sandbox.set_feedback(Some(feedback), None);
            }
        }
        if was_current {
            self.sync_sandbox_machine_state();
            self.try_open_deferred_default_shell();
        }
    }

    pub(super) fn on_sandbox_rpc_disconnected(&mut self, feedback: Option<SandboxFeedback>) {
        let was_current = self.finish_pending_rpc();
        if was_current {
            self.on_sandbox_unavailable(None, false);
        }
        self.sandbox.record_disconnected_feedback(feedback, was_current);
    }

    pub(super) fn enforce_sandbox_clipboard_guard(&mut self) {
        let mut setups = std::collections::BTreeMap::new();
        for pane in self.panes.values() {
            setups.entry(pane.machine.clone()).or_insert_with(|| self.screen_setup_for(&pane.machine));
        }
        for p in self.panes.values_mut() {
            if let Some(s) = setups.get(&p.machine) {
                p.set_setup(s);
            }
        }
    }
}
#[cfg(test)]
#[path = "sandbox_discard_tests.rs"]
mod discard_tests;
#[cfg(test)]
#[path = "sandbox_action_tests.rs"]
mod tests;
