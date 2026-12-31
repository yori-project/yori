//! Workspace state transitions for the daemon-owned local sandbox machine
//! (Phase 1).

use super::super::machines::MachineId;
use super::super::sandbox::{
    HostVisibility, OperationOutcome, ProgressStage, SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxHit,
    SandboxModel, SandboxNotice, SandboxOperation, SandboxPhase, SandboxState,
};
use super::machine_settings::Section;
use super::{Effect, Workspace};
use std::path::PathBuf;

impl Workspace {
    /// True when Settings → Machines is open and the sandbox section needs an
    /// active spinner / indeterminate bar tick.
    pub fn sandbox_spins(&self) -> bool {
        if !self.sandbox.supported || !self.sandbox.is_working() {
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
            self.sandbox.confirm_reset = false;
            return;
        }
        if let SandboxHit::Visibility(vis) = hit {
            self.sandbox.confirm_reset = false;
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
            SandboxHit::StartOrStop => self.toggle_sandbox_running(),
            SandboxHit::Restart => self.restart_sandbox(),
            SandboxHit::AskReset => self.sandbox.confirm_reset = true,
            SandboxHit::ConfirmReset => self.confirm_sandbox_reset(),
            SandboxHit::RepairImage => self.repair_sandbox_image(),
            SandboxHit::PickMount | SandboxHit::PickClone => {}
            other => self.apply_sandbox_option(other),
        }
    }

    fn apply_sandbox_option(&mut self, hit: SandboxHit) {
        self.sandbox.confirm_reset = false;
        match hit {
            SandboxHit::Visibility(vis) => self.set_sandbox_visibility(vis),
            SandboxHit::Network(net) if self.sandbox.config.network != net => {
                self.sandbox.config.network = net;
                self.queue_sandbox_effect(SandboxEffect::PatchConfig(SandboxConfigPatch {
                    network: Some(net),
                    ..Default::default()
                }));
            }
            SandboxHit::ToggleRosetta => {
                let next = !self.sandbox.config.rosetta;
                self.sandbox.config.rosetta = next;
                self.queue_sandbox_effect(SandboxEffect::PatchConfig(SandboxConfigPatch {
                    rosetta: Some(next),
                    ..Default::default()
                }));
            }
            SandboxHit::RemoveMount(guest_name) => {
                self.queue_sandbox_effect(SandboxEffect::RemoveMount { guest_name });
            }
            _ => {}
        }
    }

    /// Mount a host project folder read-write into `/workspace/<name>`.
    pub fn submit_sandbox_mount(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() || !self.sandbox.snapshot_received || self.sandbox.busy {
            return;
        }
        self.sandbox.confirm_reset = false;
        self.sandbox.feedback = None;
        self.queue_sandbox_effect(SandboxEffect::AddMount { host_path: path });
    }

    /// Clone a host project folder into `/home/yori/projects/`.
    pub fn submit_sandbox_clone(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() || !self.sandbox.snapshot_received || self.sandbox.busy {
            return;
        }
        self.sandbox.confirm_reset = false;
        self.sandbox.feedback = None;
        self.sandbox.progress =
            Some(SandboxModel::indeterminate(ProgressStage::Cloning, "Cloning project into sandbox…"));
        self.queue_sandbox_effect(SandboxEffect::CloneProject { host_path: path });
    }

    /// Apply a notice from the bridge's daemon sandbox stream or RPC reply.
    pub fn on_sandbox(&mut self, notice: SandboxNotice) {
        match notice {
            SandboxNotice::State(state) => self.apply_daemon_sandbox_state(*state),
            SandboxNotice::Settled(state) => self.on_sandbox_settled(state),
            SandboxNotice::Mounted(state) => self.on_sandbox_mounted(*state),
            SandboxNotice::Unsupported(why) => self.on_sandbox_unsupported(why),
            SandboxNotice::Unavailable(why) => self.on_sandbox_unavailable(why),
            SandboxNotice::Failed(err) => self.on_sandbox_failed(err),
            SandboxNotice::Cloned(result) => self.on_sandbox_cloned(result),
        }
    }

    fn on_sandbox_mounted(&mut self, state: SandboxState) {
        let prev_names: std::collections::BTreeSet<String> =
            self.sandbox.config.mounts.iter().map(|m| m.guest_name.clone()).collect();
        let added =
            state.config.mounts.iter().find(|m| !prev_names.contains(&m.guest_name)).map(|m| m.guest_name.clone());
        self.on_sandbox_settled(Some(Box::new(state)));
        if let Some(guest_name) = added {
            self.sandbox.feedback = Some(SandboxFeedback::Mounted { guest_name });
        }
    }

    fn on_sandbox_unavailable(&mut self, why: String) {
        let was_loaded = self.sandbox.initial_loaded;
        if !self.sandbox.snapshot_received && !why.is_empty() {
            self.sandbox.phase = SandboxPhase::Error;
            self.sandbox.detail = why.clone();
            self.sandbox.feedback = Some(SandboxFeedback::Error(why.clone()));
            self.sandbox.last_problem = Some(why);
        }
        self.sandbox.initial_loaded = true;
        self.sync_sandbox_machine_state();
        if !was_loaded {
            self.restore_if_ready();
        } else if self.sandbox.deferred_default_shell {
            self.sandbox.deferred_default_shell = false;
            if !self.machines.remote_only && self.layout.tabs().iter().all(|t| self.is_own_tab(t.focus)) {
                let _ = self.new_session(super::super::run::Run::Shell);
            }
        }
    }

    fn on_sandbox_settled(&mut self, state: Option<Box<SandboxState>>) {
        self.sandbox.pending_rpcs = self.sandbox.pending_rpcs.saturating_sub(1);
        if self.sandbox.pending_rpcs > 0 {
            return;
        }
        let buffered = self.sandbox.pending_watch_state.take();
        if let Some(reply) = state {
            let newest = match buffered {
                Some(ws) if ws.state_rev > reply.state_rev => ws,
                _ => *reply,
            };
            self.apply_daemon_sandbox_state(newest);
            return;
        }
        if let Some(ws) = buffered
            && (ws.busy || ws.last_operation.as_ref().is_some_and(|o| o.id > self.sandbox.seen_operation_id))
        {
            self.apply_daemon_sandbox_state(ws);
        }
    }

    fn on_sandbox_unsupported(&mut self, why: String) {
        self.sandbox.supported = false;
        self.sandbox.snapshot_received = false;
        self.sandbox.pending_rpcs = 0;
        self.sandbox.pending_watch_state = None;
        self.sandbox.phase = SandboxPhase::Unsupported;
        self.sandbox.detail = why;
        self.sandbox.busy = false;
        self.sandbox.progress = None;
        self.sandbox.initial_loaded = true;
        self.sync_sandbox_machine_state();
        self.restore_if_ready();
    }

    fn on_sandbox_failed(&mut self, err: String) {
        self.sandbox.pending_rpcs = self.sandbox.pending_rpcs.saturating_sub(1);
        if self.sandbox.pending_rpcs == 0 {
            self.sandbox.pending_watch_state = None;
            self.restore_authoritative_sandbox_state();
        }
        self.sandbox.feedback = Some(SandboxFeedback::Error(err));
        self.sync_sandbox_machine_state();
    }

    fn on_sandbox_cloned(&mut self, result: Result<super::super::sandbox::SandboxCloned, String>) {
        self.sandbox.pending_rpcs = self.sandbox.pending_rpcs.saturating_sub(1);
        if self.sandbox.pending_rpcs == 0 {
            if let Some(ws) = self.sandbox.pending_watch_state.take() {
                self.apply_daemon_sandbox_state(ws);
            } else {
                self.sandbox.busy = false;
                self.sandbox.progress = None;
            }
        }
        self.sandbox.feedback = Some(match result {
            Ok(out) => SandboxFeedback::Cloned { guest_path: out.guest_path },
            Err(err) => SandboxFeedback::Error(err),
        });
    }

    fn restore_authoritative_sandbox_state(&mut self) {
        if let Some(auth) = self.sandbox.last_authoritative.clone() {
            self.apply_sandbox_snapshot_fields(&auth);
        } else {
            self.sandbox.busy = false;
            self.sandbox.progress = None;
        }
    }

    fn apply_daemon_sandbox_state(&mut self, state: SandboxState) {
        if state.state_rev > 0 && state.state_rev < self.sandbox.last_state_rev {
            return;
        }
        let was_loaded = self.sandbox.initial_loaded;
        self.sandbox.last_state_rev = self.sandbox.last_state_rev.max(state.state_rev);
        self.sandbox.snapshot_received = true;
        self.sandbox.last_authoritative = Some(state.clone());
        self.sandbox.initial_loaded = true;
        // While local mutations are still unacknowledged in the FIFO bridge
        // worker, buffer authoritative snapshots so earlier watch traffic
        // cannot overwrite pending optimistic edits or re-enable controls.
        if self.sandbox.pending_rpcs > 0 {
            self.sandbox.pending_watch_state = Some(state);
            if !was_loaded {
                self.restore_if_ready();
            }
            return;
        }
        self.apply_sandbox_snapshot_fields(&state);
        self.apply_sandbox_feedback(state.last_operation, state.problems);
        self.sync_sandbox_machine_state();
        if !was_loaded {
            self.restore_if_ready();
        } else if self.sandbox.deferred_default_shell {
            self.sandbox.deferred_default_shell = false;
            if !self.machines.remote_only && self.layout.tabs().iter().all(|t| self.is_own_tab(t.focus)) {
                let _ = self.new_session(super::super::run::Run::Shell);
            }
        }
    }

    fn apply_sandbox_snapshot_fields(&mut self, state: &SandboxState) {
        self.sandbox.recipe = state.recipe;
        self.sandbox.supported = state.supported;
        self.sandbox.config = state.config.clone();
        self.sandbox.phase = state.phase;
        self.sandbox.detail =
            if state.detail.is_empty() { state.unsupported_reason.clone() } else { state.detail.clone() };
        self.sandbox.restart_needed = state.restart_needed;
        self.sandbox.busy = state.busy;
        self.sandbox.progress = state.progress.clone();
        self.sandbox.effective_cpus = state.effective_cpus;
        self.sandbox.effective_memory_mib = state.effective_memory_mib;
        self.sandbox.target_memory_mib = state.target_memory_mib;

        let prev_id = self.sandbox.verified_id.clone();
        if !state.verified_fingerprint.is_empty() {
            self.sandbox.verified_id = Some(MachineId::new(state.verified_fingerprint.clone()));
        } else if state.phase == SandboxPhase::Off && state.generation.is_none() {
            self.sandbox.verified_id = None;
        }
        if prev_id != self.sandbox.verified_id {
            self.layout_changed = true;
        }
    }

    fn apply_sandbox_feedback(&mut self, outcome: Option<OperationOutcome>, problems: Vec<String>) {
        if let Some(outcome) = outcome {
            self.sandbox.apply_operation_outcome(outcome);
        }
        let prev_problem = self.sandbox.last_problem.clone();
        let showing_prev_problem = prev_problem
            .as_ref()
            .is_some_and(|p| self.sandbox.feedback.as_ref() == Some(&SandboxFeedback::Error(p.clone())));
        match problems.into_iter().next() {
            Some(first_problem) => {
                if showing_prev_problem || !matches!(self.sandbox.feedback, Some(SandboxFeedback::Error(_))) {
                    self.sandbox.feedback = Some(SandboxFeedback::Error(first_problem.clone()));
                    self.sandbox.last_problem = Some(first_problem);
                }
            }
            None => {
                if showing_prev_problem {
                    self.sandbox.feedback = None;
                }
                self.sandbox.last_problem = None;
            }
        }
    }

    fn toggle_sandbox_running(&mut self) {
        self.sandbox.confirm_reset = false;
        if self.sandbox.is_stoppable() {
            self.sandbox.config.enabled = false;
            self.sandbox.phase = SandboxPhase::Stopping;
            self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Stopping, "Stopping sandbox…"));
            self.sync_sandbox_machine_state();
            self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::Stop));
        } else {
            let label = if self.sandbox.phase == SandboxPhase::ImageMissing {
                "Preparing first-time sandbox setup…"
            } else {
                "Starting sandbox…"
            };
            self.sandbox.phase = SandboxPhase::Starting;
            self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Booting, label));
            self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::Start));
        }
    }

    fn restart_sandbox(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.phase = SandboxPhase::Starting;
        self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Booting, "Restarting sandbox…"));
        self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::Restart));
    }

    fn confirm_sandbox_reset(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.config.enabled = false;
        self.sandbox.phase = SandboxPhase::Stopping;
        self.sandbox.progress = Some(SandboxModel::indeterminate(ProgressStage::Resetting, "Resetting sandbox disk…"));
        self.sync_sandbox_machine_state();
        self.queue_sandbox_effect(SandboxEffect::Action(SandboxOperation::ResetDisk));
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
    }

    fn queue_sandbox_effect(&mut self, effect: SandboxEffect) {
        self.sandbox.pending_rpcs += 1;
        self.sandbox.busy = true;
        self.effects.push(Effect::Sandbox(effect));
    }

    pub(super) fn sync_sandbox_machine_state(&mut self) {
        let hide = self.sandbox.hides_local();
        let id = self.sandbox.machine_id();
        let changed = self.machines.sandbox_hides_local != hide || self.machines.sandbox_id != id;
        self.machines.sandbox_hides_local = hide;
        self.machines.set_sandbox_id(id);
        if changed {
            self.keep_machines();
        }
        self.enforce_sandbox_clipboard_guard();
    }

    pub(super) fn enforce_sandbox_clipboard_guard(&mut self) {
        let mut setups = std::collections::BTreeMap::new();
        for pane in self.panes.values() {
            setups.entry(pane.machine.clone()).or_insert_with(|| self.screen_setup_for(&pane.machine));
        }
        for pane in self.panes.values_mut() {
            if let Some(setup) = setups.get(&pane.machine) {
                pane.set_setup(setup);
            }
        }
    }
}

#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
