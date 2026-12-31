//! User-triggered sandbox control actions from Settings → Machines.

use super::super::machines::MachineId;
use super::super::sandbox::{
    HostVisibility, ProgressStage, SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxHit, SandboxModel,
    SandboxOperation, SandboxPhase,
};
use super::machine_settings::Section;
use super::{Effect, Workspace};
use std::path::PathBuf;

/// Confirmed sandbox target captured when opening the clone folder picker so
/// an intervening reset or reconnect cannot redirect the clone to another VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxCloneTarget {
    /// Active `WatchSandbox` connection epoch when the picker opened.
    pub epoch: u64,
    /// Confirmed sandbox generation when the picker opened.
    pub generation: Option<u64>,
    /// Confirmed guest public key when the picker opened.
    pub verified_key: Option<String>,
}

impl Workspace {
    /// True when Settings → Machines is open and the sandbox section needs an
    /// active spinner / indeterminate bar tick.
    pub fn sandbox_spins(&self) -> bool {
        if !self.sandbox.supported || !self.sandbox.snapshot_received || !self.sandbox.is_working() {
            return false;
        }
        self.settings_section == Section::Machines && self.settings_tab.is_some()
    }

    /// True when `machine` is a daemon-hosted sandbox VM (checked both via the
    /// daemon's `Machine::is_sandbox` flag and the cached local `sandbox_id`
    /// fallback before `MachineList` arrives).
    pub fn is_sandbox_machine(&self, machine: &MachineId) -> bool {
        self.machines.sandbox_id.as_ref().is_some_and(|id| id == machine)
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
        self.sandbox.feedback = None;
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

    /// Mount a host project folder read-write into `/workspace/<name>`.
    pub fn submit_sandbox_mount(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() {
            return;
        }
        if !self.sandbox.snapshot_received || self.sandbox.busy {
            self.sandbox.feedback = Some(SandboxFeedback::MountTargetChanged);
            return;
        }
        self.sandbox.confirm_reset = false;
        self.sandbox.feedback = None;
        self.queue_sandbox_effect(SandboxEffect::AddMount { host_path: path });
    }

    /// Capture the currently verified running sandbox target before opening the
    /// OS folder picker for cloning.
    pub fn sandbox_clone_target(&self) -> Option<SandboxCloneTarget> {
        if !self.sandbox.snapshot_received
            || self.sandbox.busy
            || self.sandbox.phase != SandboxPhase::Running
            || self.sandbox.live_verified_id.is_none()
        {
            return None;
        }
        let verified_key =
            self.sandbox.last_authoritative.as_ref().map(|s| s.verified_public_key.clone()).filter(|k| !k.is_empty());
        Some(SandboxCloneTarget {
            epoch: self.sandbox.connection_epoch,
            generation: self.sandbox.generation,
            verified_key,
        })
    }

    /// Clone a host project folder into `/home/yori/projects/`, rejecting the
    /// request if the sandbox identity or watch epoch changed while the folder
    /// picker was open.
    pub fn submit_sandbox_clone_for(&mut self, path: PathBuf, target: SandboxCloneTarget) {
        if path.as_os_str().is_empty() {
            return;
        }
        if self.sandbox_clone_target().as_ref() != Some(&target) {
            self.sandbox.feedback = Some(SandboxFeedback::CloneTargetChanged);
            return;
        }
        self.queue_sandbox_clone(path, target.generation, target.verified_key);
    }

    /// Clone a host project folder into `/home/yori/projects/` using the current snapshot target.
    pub fn submit_sandbox_clone(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() || !self.sandbox.snapshot_received || self.sandbox.busy {
            return;
        }
        let verified_key =
            self.sandbox.last_authoritative.as_ref().map(|s| s.verified_public_key.clone()).filter(|k| !k.is_empty());
        self.queue_sandbox_clone(path, self.sandbox.generation, verified_key);
    }

    fn queue_sandbox_clone(
        &mut self,
        host_path: PathBuf,
        expected_generation: Option<u64>,
        expected_verified_key: Option<String>,
    ) {
        self.sandbox.confirm_reset = false;
        self.sandbox.feedback = None;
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
        if self.sandbox.visibility == vis {
            return;
        }
        self.sandbox.visibility = vis;
        self.sandbox.visibility_explicit = true;
        self.layout_changed = true;
        self.sync_sandbox_machine_state();
        self.try_open_deferred_default_shell();
    }

    fn queue_sandbox_effect(&mut self, effect: SandboxEffect) {
        self.sandbox.pending_rpcs += 1;
        self.sandbox.busy = true;
        self.sync_sandbox_machine_state();
        self.effects.push(Effect::Sandbox { epoch: self.sandbox.connection_epoch, effect });
    }

    pub(super) fn sync_sandbox_machine_state(&mut self) {
        let hide = self.sandbox.hides_local();
        let block_launch = super::start::sandbox_routing_pending(&self.sandbox);
        let id = self.sandbox.machine_id();
        if (self.machines.sandbox_hides_local, self.machines.sandbox_blocks_local_launch) == (hide, block_launch)
            && self.machines.sandbox_id == id
        {
            return;
        }
        self.machines.sandbox_hides_local = hide;
        self.machines.sandbox_blocks_local_launch = block_launch;
        self.machines.set_sandbox_id(id);
        self.windows.values_mut().for_each(|w| w.new_tab_menu = None);
        self.keep_machines();
        self.enforce_sandbox_clipboard_guard();
    }

    pub(super) fn enforce_sandbox_clipboard_guard(&mut self) {
        let mut setups = std::collections::BTreeMap::new();
        for pane in self.panes.values() {
            setups.entry(pane.machine.clone()).or_insert_with(|| self.screen_setup_for(&pane.machine));
        }
        self.panes.values_mut().for_each(|p| {
            if let Some(s) = setups.get(&p.machine) {
                p.set_setup(s);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sandbox::{SandboxNotice, SandboxState};

    #[test]
    fn reconnect_picker_clone_target_and_stale_phase_feedback_are_safe() {
        let mut w = super::super::sandbox::tests::test_workspace();
        let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
        w.sandbox.visibility = HostVisibility::SandboxOnly;
        w.on_sandbox(SandboxNotice::WatchStopped(Some("refused".into())));
        assert_eq!(w.machines.starred_now().unwrap().id, *w.machines.local_id());
        w.on_sandbox(SandboxNotice::Connected(0, 1));
        assert!(w.machines.starred_now().is_err());
        w.on_sandbox(SandboxNotice::Unsupported("older daemon".into()));
        assert!(!w.sandbox.supported);
        w.on_sandbox(SandboxNotice::Connected(0, 2));
        assert!(w.sandbox.supported && w.machines.starred_now().is_err());
        w.on_sandbox(SandboxNotice::Connected(2, 2));
        w.on_sandbox(SandboxNotice::State(Box::new(SandboxState {
            phase: SandboxPhase::Off,
            state_rev: 11,
            ..running("")
        })));
        w.press_sandbox(SandboxHit::Start);
        w.on_sandbox(SandboxNotice::Failed(String::new()));
        assert!(!w.sandbox.snapshot_received && w.machines.starred_now().is_err());
        assert!(!w.sandbox_spins());

        let mut r1 = running("1111111111111111");
        r1.state_rev = 20;
        w.on_sandbox(SandboxNotice::Connected(3, 3));
        w.on_sandbox(SandboxNotice::State(Box::new(r1)));
        let picked_target = w.sandbox_clone_target().expect("running sandbox has clone target");
        let mut r2 = running("2222222222222222");
        r2.generation = Some(2);
        r2.verified_public_key = "yori-key-gen2".into();
        r2.state_rev = 21;
        w.on_sandbox(SandboxNotice::State(Box::new(r2)));
        let before = w.effects.len();
        w.submit_sandbox_clone_for("/tmp/proj".into(), picked_target);
        assert_eq!(w.effects.len(), before);
        w.sandbox.feedback = Some(SandboxFeedback::Running);
        w.on_sandbox(SandboxNotice::State(Box::new(SandboxState {
            phase: SandboxPhase::SupervisorUnreachable,
            state_rev: 22,
            ..running("")
        })));
        assert_ne!(w.sandbox.feedback, Some(SandboxFeedback::Running));

        // Reconnect Serving arriving before SandboxNotice::Connected must restore SandboxOnly
        // blocking so deferred startup shells never race onto the host before fresh snapshot.
        w.on_local_connection(yori_client::Connection::Serving { nth: 3 });
        w.on_local_connection(yori_client::Connection::Lost);
        w.on_sandbox(SandboxNotice::Unsupported("older daemon".into()));
        w.sandbox.deferred_default_shell = true;
        w.on_local_connection(yori_client::Connection::Serving { nth: 4 });
        assert!(w.sandbox.supported && !w.sandbox.snapshot_received && w.machines.starred_now().is_err());

        // Serving(new) -> Settled(old) -> State(old) -> Disconnected must reject old daemon replies.
        w.on_sandbox(SandboxNotice::Connected(4, 4));
        let mut r4 = running("4444444444444444");
        r4.state_rev = 30;
        w.on_sandbox(SandboxNotice::State(Box::new(r4.clone())));
        let clone_target = w.sandbox_clone_target().expect("running sandbox target");
        w.press_sandbox(SandboxHit::Network(crate::model::sandbox::NetworkMode::Offline));
        assert_eq!(w.sandbox.pending_rpcs, 1);
        w.on_local_connection(yori_client::Connection::Serving { nth: 5 });
        assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
        let mut old_reply = r4.clone();
        old_reply.state_rev = 31;
        w.on_sandbox(SandboxNotice::Settled(Some(Box::new(old_reply.clone()))));
        w.on_sandbox(SandboxNotice::State(Box::new(old_reply)));
        assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
        w.on_sandbox(SandboxNotice::Disconnected);
        assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
        // Clone and mount submitted while disconnected/restarting must explain refusal instead of silently dropping.
        w.submit_sandbox_clone_for("/tmp/proj".into(), clone_target);
        assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneTargetChanged));
        w.submit_sandbox_mount("/tmp/proj".into());
        assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    }
}
