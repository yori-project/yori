//! Workspace state transitions for the daemon-owned local sandbox machine
//! (Phase 1).

use super::super::machines::MachineId;
use super::super::sandbox::{OperationOutcome, SandboxFeedback, SandboxNotice, SandboxPhase, SandboxState};
use super::Workspace;
use std::path::PathBuf;

impl Workspace {
    /// Apply a notice from the bridge's daemon sandbox stream or RPC reply.
    pub fn on_sandbox(&mut self, notice: SandboxNotice) {
        match notice {
            SandboxNotice::State(state) => self.apply_daemon_sandbox_state(*state),
            SandboxNotice::Settled(state) => _ = self.on_sandbox_settled(state),
            SandboxNotice::Accepted(op_id) => self.on_sandbox_accepted(op_id),
            SandboxNotice::Mounted { state, host_path } => self.on_sandbox_mounted(*state, host_path),
            SandboxNotice::Failed(err) => self.on_sandbox_failed(err),
            SandboxNotice::Cloned(result) => self.on_sandbox_cloned(result),
            other => self.on_sandbox_connection_notice(other),
        }
    }

    fn on_sandbox_connection_notice(&mut self, notice: SandboxNotice) {
        match notice {
            SandboxNotice::Connected(epoch) => self.on_sandbox_connected(epoch),
            SandboxNotice::Unsupported(why) => self.on_sandbox_unsupported(why),
            SandboxNotice::Disconnected => self.on_sandbox_unavailable(None, false),
            SandboxNotice::Unavailable(why) => self.on_sandbox_unavailable(Some(why), false),
            SandboxNotice::WatchStopped(why) => self.on_sandbox_unavailable(why, true),
            _ => {}
        }
    }

    fn on_sandbox_connected(&mut self, epoch: u64) {
        self.sandbox.connection_epoch = epoch;
        if epoch == 0 {
            self.sandbox.watch_stopped = false;
            self.sandbox.snapshot_received = false;
            if self.sandbox.restore_supported {
                self.sandbox.supported = true;
                self.sandbox.restore_supported = false;
            }
            self.sync_sandbox_machine_state();
        }
    }

    fn on_sandbox_mounted(&mut self, state: SandboxState, host_path: PathBuf) {
        if !self.on_sandbox_settled(Some(Box::new(state))) {
            return;
        }
        if self.sandbox.pending_rpcs == 0
            && !matches!(self.sandbox.feedback, Some(SandboxFeedback::Error(_)))
            && let Some(guest_name) = find_mount_for_path(&self.sandbox.config.mounts, &host_path)
        {
            self.sandbox.feedback = Some(SandboxFeedback::Mounted { guest_name });
        }
    }

    fn on_sandbox_unavailable(&mut self, why: Option<String>, terminal: bool) {
        let was_loaded = self.sandbox.initial_loaded;
        self.reset_sandbox_connection_state();
        if !terminal && self.sandbox.last_authoritative.is_some() {
            // Roll back interrupted optimistic Start/Stop/Reset fields, while
            // clearing live routing identity until the next connection verifies it.
            self.restore_authoritative_sandbox_state();
            self.sandbox.busy = false;
            self.sandbox.progress = None;
        }
        self.sandbox.live_verified_id = None;
        if terminal {
            self.sandbox.watch_stopped = true;
            self.sandbox.last_authoritative = None;
            self.sandbox.active_operation = None;
            self.sandbox.phase = SandboxPhase::Error;
        } else if self.sandbox.last_authoritative.is_none() {
            self.sandbox.phase = SandboxPhase::Error;
        }
        self.apply_unavailable_feedback(why, terminal);
        self.sandbox.initial_loaded = true;
        self.sync_sandbox_machine_state();
        if !was_loaded {
            self.restore_if_ready();
        }
        if terminal {
            self.try_open_deferred_default_shell();
        }
    }

    fn reset_sandbox_connection_state(&mut self) {
        self.sandbox.connection_epoch = 0;
        self.sandbox.snapshot_received = false;
        self.sandbox.last_state_rev = 0;
        self.sandbox.seen_operation_id = 0;
        self.sandbox.confirm_reset = false;
        self.sandbox.confirm_reset_generation = None;
        self.sandbox.pending_watch_state = None;
        self.sandbox.pending_operation_id = None;
        self.sandbox.stale_pending_rpcs += self.sandbox.pending_rpcs;
        self.sandbox.pending_rpcs = 0;
        self.sandbox.busy = false;
        self.sandbox.progress = None;
    }

    fn apply_unavailable_feedback(&mut self, why: Option<String>, terminal: bool) {
        match why.filter(|s| !s.is_empty()) {
            Some(msg) => {
                self.sandbox.detail = msg.clone();
                self.sandbox.feedback = Some(SandboxFeedback::Error(msg.clone()));
                self.sandbox.last_problem = Some(msg);
            }
            None => {
                self.sandbox.detail.clear();
                self.sandbox.last_problem = None;
                self.sandbox.feedback =
                    Some(if terminal { SandboxFeedback::WatchStopped } else { SandboxFeedback::Reconnecting });
            }
        }
    }

    fn on_sandbox_accepted(&mut self, op_id: u64) {
        if !self.finish_pending_rpc() {
            return;
        }
        self.sandbox.pending_operation_id = Some(op_id);
        if self.sandbox.pending_rpcs > 0 {
            return;
        }
        if let Some(ws) = self.sandbox.pending_watch_state.take()
            && state_acknowledges_operation(&ws, op_id)
        {
            self.sandbox.pending_operation_id = None;
            self.apply_daemon_sandbox_state(ws);
        }
    }

    fn on_sandbox_settled(&mut self, state: Option<Box<SandboxState>>) -> bool {
        if !self.finish_pending_rpc() {
            return false;
        }
        if self.sandbox.pending_rpcs > 0 {
            return true;
        }
        let buffered = self.sandbox.pending_watch_state.take();
        if let Some(reply) = state {
            let newest = match buffered {
                Some(ws) if ws.state_rev > reply.state_rev => ws,
                _ => *reply,
            };
            self.apply_daemon_sandbox_state(newest);
            return true;
        }
        if let Some(ws) = buffered
            && (ws.busy || ws.last_operation.as_ref().is_some_and(|o| o.id > self.sandbox.seen_operation_id))
        {
            self.apply_daemon_sandbox_state(ws);
        }
        true
    }

    fn on_sandbox_unsupported(&mut self, why: String) {
        self.sandbox.restore_supported |= self.sandbox.supported;
        self.sandbox.supported = false;
        self.sandbox.watch_stopped = true;
        self.sandbox.last_authoritative = None;
        self.sandbox.active_operation = None;
        self.sandbox.live_verified_id = None;
        self.reset_sandbox_connection_state();
        self.sandbox.phase = SandboxPhase::Unsupported;
        self.sandbox.detail = why;
        self.sandbox.initial_loaded = true;
        self.sync_sandbox_machine_state();
        self.restore_if_ready();
        self.try_open_deferred_default_shell();
    }

    fn on_sandbox_failed(&mut self, err: String) {
        if !self.finish_pending_rpc() {
            return;
        }
        if self.sandbox.pending_rpcs == 0 {
            self.sandbox.pending_watch_state = None;
            self.restore_authoritative_sandbox_state();
        }
        self.sandbox.feedback =
            Some(if err.is_empty() { SandboxFeedback::Reconnecting } else { SandboxFeedback::Error(err) });
        self.sync_sandbox_machine_state();
        self.try_open_deferred_default_shell();
    }

    fn on_sandbox_cloned(&mut self, result: Result<super::super::sandbox::SandboxCloned, String>) {
        if !self.finish_pending_rpc() {
            return;
        }
        if self.sandbox.pending_rpcs == 0 {
            if let Some(ws) = self.sandbox.pending_watch_state.take() {
                self.apply_daemon_sandbox_state(ws);
            } else {
                self.sandbox.busy = false;
                self.sandbox.progress = None;
            }
        }
        match result {
            Ok(out) => {
                if self.sandbox.pending_rpcs == 0 && !matches!(self.sandbox.feedback, Some(SandboxFeedback::Error(_))) {
                    self.sandbox.feedback = Some(SandboxFeedback::Cloned { guest_path: out.guest_path });
                }
            }
            Err(err) => self.sandbox.feedback = Some(SandboxFeedback::Error(err)),
        }
        if self.sandbox.pending_rpcs == 0 {
            self.sync_sandbox_machine_state();
            self.try_open_deferred_default_shell();
        }
    }

    fn finish_pending_rpc(&mut self) -> bool {
        if self.sandbox.stale_pending_rpcs > 0 {
            self.sandbox.stale_pending_rpcs -= 1;
            return false;
        }
        self.sandbox.pending_rpcs = self.sandbox.pending_rpcs.saturating_sub(1);
        true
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
        let first_on_connection = !self.sandbox.snapshot_received;
        let was_loaded = self.sandbox.initial_loaded;
        self.sandbox.last_state_rev = self.sandbox.last_state_rev.max(state.state_rev);
        if first_on_connection {
            self.reconcile_reconnected_operation_baseline(&state);
        }
        self.sandbox.snapshot_received = true;
        self.sandbox.watch_stopped = false;
        self.sandbox.last_authoritative = Some(state.clone());
        self.sandbox.initial_loaded = true;
        // Buffer snapshots while local mutations are still in flight, but
        // immediately drop stale live routing if the daemon invalidated or
        // rotated the running sandbox identity.
        if self.sandbox.pending_rpcs > 0 {
            self.suspend_stale_live_routing(&state);
            self.sandbox.pending_watch_state = Some(state);
            if !was_loaded {
                self.restore_if_ready();
            }
            return;
        }
        if let Some(op_id) = self.sandbox.pending_operation_id {
            if state_acknowledges_operation(&state, op_id) {
                self.sandbox.pending_operation_id = None;
            } else {
                self.suspend_stale_live_routing(&state);
                return;
            }
        }
        self.apply_sandbox_snapshot_fields(&state);
        self.apply_sandbox_feedback(state.last_operation, state.problems);
        self.sync_sandbox_machine_state();
        if !was_loaded {
            self.restore_if_ready();
        }
        self.try_open_deferred_default_shell();
    }

    fn suspend_stale_live_routing(&mut self, incoming: &SandboxState) {
        let same_live = incoming.phase == SandboxPhase::Running
            && self.sandbox.live_verified_id.as_ref().is_some_and(|id| id.as_str() == incoming.verified_fingerprint);
        if self.sandbox.live_verified_id.is_some() && !same_live {
            self.sandbox.live_verified_id = None;
            self.sync_sandbox_machine_state();
        }
    }

    fn reconcile_reconnected_operation_baseline(&mut self, state: &SandboxState) {
        if matches!(self.sandbox.feedback, Some(SandboxFeedback::Reconnecting | SandboxFeedback::WatchStopped)) {
            self.sandbox.feedback = None;
        }
        match (&state.last_operation, &self.sandbox.last_seen_operation) {
            (Some(incoming), Some(prev)) if incoming == prev => {
                self.sandbox.seen_operation_id = incoming.id;
            }
            (None, Some(_)) => {
                self.sandbox.last_seen_operation = None;
                self.sandbox.feedback = None;
            }
            _ => {}
        }
    }

    /// Retry opening the deferred startup shell once the sandbox snapshot or
    /// machine reach resolves. Keeps pending while `SandboxOnly` hides the
    /// local host and the sandbox is not yet listed or still connecting.
    pub(super) fn try_open_deferred_default_shell(&mut self) {
        if !self.restored || !self.sandbox.deferred_default_shell || self.machines.remote_only {
            return;
        }
        if !self.layout.tabs().iter().all(|t| self.is_own_tab(t.focus)) {
            self.sandbox.deferred_default_shell = false;
            return;
        }
        if self.should_defer_default_shell() {
            return;
        }
        if self.new_session(super::super::run::Run::Shell).is_ok() {
            self.sandbox.deferred_default_shell = false;
        }
    }

    fn apply_sandbox_snapshot_fields(&mut self, state: &SandboxState) {
        if self.sandbox.generation != state.generation || state.busy {
            self.sandbox.confirm_reset = false;
            self.sandbox.confirm_reset_generation = None;
        }
        self.sandbox.generation = state.generation;
        self.sandbox.active_operation = state.active_operation.as_ref().map(|a| a.kind);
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
        let prev_auth = self.sandbox.id_authoritative;
        if !state.verified_fingerprint.is_empty() {
            let id = MachineId::new(state.verified_fingerprint.clone());
            self.sandbox.live_verified_id = Some(id.clone());
            self.sandbox.verified_id = Some(id);
            self.sandbox.id_authoritative = true;
        } else {
            self.sandbox.live_verified_id = None;
            if state.phase == SandboxPhase::Off && state.generation.is_none() {
                self.sandbox.verified_id = None;
                self.sandbox.id_authoritative = true;
            }
        }
        if prev_id != self.sandbox.verified_id || prev_auth != self.sandbox.id_authoritative {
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
                let changed = prev_problem.as_deref() != Some(first_problem.as_str());
                if changed || showing_prev_problem || !matches!(self.sandbox.feedback, Some(SandboxFeedback::Error(_)))
                {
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
}

fn state_acknowledges_operation(state: &SandboxState, op_id: u64) -> bool {
    state.active_operation.as_ref().is_some_and(|a| a.id >= op_id)
        || state.last_operation.as_ref().is_some_and(|o| o.id >= op_id)
}

fn find_mount_for_path(mounts: &[super::super::sandbox::SandboxMount], requested: &std::path::Path) -> Option<String> {
    mounts.iter().find(|m| std::path::Path::new(&m.host_path) == requested).map(|m| m.guest_name.clone())
}

#[cfg(test)]
#[path = "sandbox_startup_tests.rs"]
mod startup_tests;
#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
