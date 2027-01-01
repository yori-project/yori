//! Workspace state transitions for the daemon-owned local sandbox machine.

#[cfg(test)]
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
            SandboxNotice::Discarded(feedback) => self.on_sandbox_discarded(feedback),
            SandboxNotice::RpcDisconnected(feedback) => self.on_sandbox_rpc_disconnected(feedback),
            SandboxNotice::CloneDisconnected(gen_id, key) => self.on_sandbox_clone_disconnected((gen_id, key)),
            SandboxNotice::Failed(err) => self.on_sandbox_failed(err),
            SandboxNotice::Cloned(result, gen_id, key) => self.on_sandbox_cloned(result, (gen_id, key)),
            other => self.on_sandbox_connection_notice(other),
        }
    }

    fn on_sandbox_connection_notice(&mut self, notice: SandboxNotice) {
        match notice {
            SandboxNotice::Connected(epoch, conn_nth) => self.on_sandbox_connected(epoch, conn_nth),
            SandboxNotice::Unsupported(why) => self.on_sandbox_unsupported(why),
            SandboxNotice::Disconnected => self.on_sandbox_unavailable(None, false),
            SandboxNotice::Unavailable(why) => self.on_sandbox_unavailable(Some(why), false),
            SandboxNotice::WatchStopped(why) => self.on_sandbox_unavailable(why, true),
            _ => {}
        }
    }

    /// Reset sandbox watch readiness and invalidate old-connection RPCs once for a newer daemon `nth`.
    pub(super) fn on_sandbox_connection_serving(&mut self, conn_nth: u64) {
        if conn_nth == 0 || self.sandbox.watch_conn_nth < conn_nth {
            self.sandbox.watch_conn_nth = self.sandbox.watch_conn_nth.max(conn_nth);
            (self.sandbox.watch_stopped, self.sandbox.live_verified_id) = (false, None);
            self.reset_sandbox_connection_state();
            self.sandbox.awaiting_connection_epoch = conn_nth > 0;
            if self.sandbox.restore_supported {
                (self.sandbox.supported, self.sandbox.restore_supported) = (true, false);
            }
            self.sync_sandbox_machine_state();
        }
    }

    fn on_sandbox_connected(&mut self, epoch: u64, conn_nth: u64) {
        if epoch == 0 {
            self.on_sandbox_connection_serving(conn_nth);
        } else if conn_nth == 0 || conn_nth >= self.sandbox.watch_conn_nth {
            (self.sandbox.connection_epoch, self.sandbox.watch_conn_nth, self.sandbox.awaiting_connection_epoch) =
                (epoch, self.sandbox.watch_conn_nth.max(conn_nth), false);
        }
    }

    fn on_sandbox_mounted(&mut self, state: SandboxState, host_path: PathBuf) {
        let reply_gen = state.generation;
        if !self.on_sandbox_settled(Some(Box::new(state))) {
            return;
        }
        if self.sandbox.pending_rpcs == 0
            && self.sandbox.generation == reply_gen
            && !self.sandbox.feedback.as_ref().is_some_and(|fb| {
                fb.is_error() || matches!(fb, SandboxFeedback::Cloned { .. } | SandboxFeedback::CloneOutcomeUnknown)
            })
            && let Some(m) = self.sandbox.config.mounts.iter().find(|m| std::path::Path::new(&m.host_path) == host_path)
        {
            let guest_name = m.guest_name.clone();
            let target = Some((self.sandbox.generation, Some(m.host_path.clone())));
            self.sandbox.set_feedback(Some(SandboxFeedback::Mounted { guest_name }), target);
        }
    }

    pub(super) fn on_sandbox_unavailable(&mut self, why: Option<String>, terminal: bool) {
        let was_loaded = self.sandbox.initial_loaded;
        self.reset_sandbox_connection_state();
        if !terminal && self.sandbox.last_authoritative.is_some() {
            self.restore_authoritative_sandbox_state();
            (self.sandbox.busy, self.sandbox.progress) = (false, None);
        }
        self.sandbox.live_verified_id = None;
        if terminal {
            let sb = &mut self.sandbox;
            (sb.watch_stopped, sb.last_authoritative, sb.active_operation, sb.phase) =
                (true, None, None, SandboxPhase::Error);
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
        let sb = &mut self.sandbox;
        (sb.connection_epoch, sb.snapshot_received, sb.last_state_rev, sb.seen_operation_id) = (0, false, 0, 0);
        (sb.confirm_reset, sb.confirm_reset_generation, sb.pending_watch_state, sb.pending_operation_id) =
            (false, None, None, None);
        sb.stale_pending_rpcs += sb.pending_rpcs;
        sb.pending_rpc_kinds.clear();
        (sb.pending_rpcs, sb.busy, sb.progress) = (0, false, None);
    }

    fn apply_unavailable_feedback(&mut self, why: Option<String>, terminal: bool) {
        match why.filter(|s| !s.is_empty()) {
            Some(msg) => {
                self.sandbox.detail = msg.clone();
                self.sandbox.set_problem_feedback(msg);
            }
            None => {
                if terminal {
                    self.sandbox.deferred_operation_error = None;
                } else {
                    self.sandbox.stash_active_operation_error();
                }
                (self.sandbox.detail, self.sandbox.last_problem) = (String::new(), None);
                let fb = if terminal { SandboxFeedback::WatchStopped } else { SandboxFeedback::Reconnecting };
                self.sandbox.set_feedback(Some(fb), None);
            }
        }
    }

    fn on_sandbox_accepted(&mut self, op_id: u64) {
        if self.finish_pending_rpc().is_none() {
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
        if self.finish_pending_rpc().is_none() {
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
        let sb = &mut self.sandbox;
        (sb.supported, sb.watch_stopped, sb.initial_loaded, sb.effective_network, sb.effective_mounts) =
            (false, true, true, None, None);
        (sb.last_authoritative, sb.active_operation, sb.live_verified_id) = (None, None, None);
        self.reset_sandbox_connection_state();
        (self.sandbox.phase, self.sandbox.detail) = (SandboxPhase::Unsupported, why);
        self.sync_sandbox_machine_state();
        self.restore_if_ready();
        self.try_open_deferred_default_shell();
    }

    fn on_sandbox_failed(&mut self, err: String) {
        let Some(kind) = self.finish_pending_rpc() else {
            return self.sandbox.record_stale_rpc_failure(err);
        };
        let mut preserve_buffered_error = false;
        if self.sandbox.pending_rpcs == 0 {
            if let Some(ws) = self.sandbox.pending_watch_state.take() {
                preserve_buffered_error = self.sandbox.snapshot_has_new_error(&ws);
                self.apply_daemon_sandbox_state(ws);
            } else {
                self.restore_authoritative_sandbox_state();
            }
        }
        self.sandbox.record_live_rpc_failure(err, preserve_buffered_error, kind.config_scope().cloned());
        self.sync_sandbox_machine_state();
        self.try_open_deferred_default_shell();
    }

    fn on_sandbox_cloned(
        &mut self,
        result: Result<super::super::sandbox::SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
    ) {
        if self.finish_pending_rpc().is_none() {
            let matches = self.clone_target_matches(target.0, target.1.as_deref());
            return self.sandbox.record_stale_clone_outcome(result, target, matches);
        }
        let mut preserve_buffered_error = false;
        if self.sandbox.pending_rpcs == 0 {
            if let Some(ws) = self.sandbox.pending_watch_state.take() {
                preserve_buffered_error = self.sandbox.snapshot_has_new_error(&ws);
                self.apply_daemon_sandbox_state(ws);
            } else {
                (self.sandbox.busy, self.sandbox.progress) = (false, None);
            }
        }
        let target_matches = self.clone_target_matches(target.0, target.1.as_deref());
        self.sandbox.record_live_clone_outcome(result, target, target_matches, preserve_buffered_error);
        if self.sandbox.pending_rpcs == 0 {
            self.sync_sandbox_machine_state();
            self.try_open_deferred_default_shell();
        }
    }

    pub(super) fn finish_pending_rpc(&mut self) -> Option<super::super::sandbox::PendingRpcKind> {
        if self.sandbox.stale_pending_rpcs > 0 {
            self.sandbox.stale_pending_rpcs -= 1;
            return None;
        }
        self.sandbox.pending_rpcs = self.sandbox.pending_rpcs.saturating_sub(1);
        Some(self.sandbox.pending_rpc_kinds.pop_front().unwrap_or(super::super::sandbox::PendingRpcKind::Config(
            super::super::sandbox::ConfigMutationScope::Config,
        )))
    }
    pub(super) fn restore_authoritative_sandbox_state(&mut self) {
        if let Some(auth) = self.sandbox.last_authoritative.clone() {
            self.apply_sandbox_snapshot_fields(&auth);
        } else {
            (self.sandbox.busy, self.sandbox.progress) = (false, None);
        }
    }

    pub(super) fn apply_daemon_sandbox_state(&mut self, state: SandboxState) {
        if self.sandbox.awaiting_connection_epoch
            || (state.state_rev > 0 && state.state_rev < self.sandbox.last_state_rev)
        {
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
        // Buffer snapshots while local mutations are in flight, refreshing live VM status for config RPCs.
        if self.sandbox.pending_rpcs > 0 {
            if self.sandbox.has_pending_lifecycle_rpc() || self.sandbox.pending_operation_id.is_some() {
                self.suspend_stale_live_routing(&state);
            } else {
                self.apply_live_sandbox_status(&state);
                self.sync_sandbox_machine_state();
            }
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
        self.sandbox.effective_network = incoming.effective_network;
        self.sandbox.effective_mounts = incoming.effective_mounts.clone();
        let same_live = incoming.phase == SandboxPhase::Running
            && self.sandbox.live_verified_id.as_ref().is_some_and(|id| id.as_str() == incoming.verified_fingerprint);
        if self.sandbox.live_verified_id.is_some() && !same_live {
            self.sandbox.live_verified_id = None;
            self.sync_sandbox_machine_state();
        }
    }

    fn reconcile_reconnected_operation_baseline(&mut self, state: &SandboxState) {
        if matches!(self.sandbox.feedback, Some(SandboxFeedback::Reconnecting | SandboxFeedback::WatchStopped)) {
            self.sandbox.set_feedback(None, None);
        }
        match (&state.last_operation, &self.sandbox.last_seen_operation) {
            (Some(incoming), Some(prev)) if incoming == prev => self.sandbox.seen_operation_id = incoming.id,
            (None, Some(_)) => {
                (self.sandbox.last_seen_operation, self.sandbox.deferred_operation_error) = (None, None);
                if self.sandbox.feedback.as_ref().is_some_and(SandboxFeedback::is_operation_result) {
                    self.sandbox.set_feedback(None, None);
                }
            }
            _ => {}
        }
    }

    /// Retry opening the deferred startup shell once sandbox and connection readiness settle.
    pub(super) fn try_open_deferred_default_shell(&mut self) {
        if !self.restored || !self.sandbox.deferred_default_shell || self.machines.remote_only {
            return;
        }
        if !self.layout.tabs().iter().all(|t| self.is_own_tab(t.focus)) {
            self.sandbox.deferred_default_shell = false;
            return;
        }
        if !self.should_defer_default_shell() && self.new_session(super::super::run::Run::Shell).is_ok() {
            self.sandbox.deferred_default_shell = false;
        }
    }

    fn apply_live_sandbox_status(&mut self, state: &SandboxState) {
        let sb = &mut self.sandbox;
        if sb.generation != state.generation || state.busy {
            (sb.confirm_reset, sb.confirm_reset_generation) = (false, None);
        }
        (sb.generation, sb.active_operation) = (state.generation, state.active_operation.as_ref().map(|a| a.kind));
        (sb.recipe, sb.supported, sb.phase, sb.restart_needed) =
            (state.recipe, state.supported, state.phase, state.restart_needed);
        sb.detail = if state.detail.is_empty() { state.unsupported_reason.clone() } else { state.detail.clone() };
        (sb.effective_cpus, sb.effective_memory_mib, sb.target_memory_mib, sb.effective_network) =
            (state.effective_cpus, state.effective_memory_mib, state.target_memory_mib, state.effective_network);
        sb.effective_mounts = state.effective_mounts.clone();
        if state.progress.is_some() || state.phase != SandboxPhase::Running {
            sb.progress = state.progress.clone();
        }
        let (id_changed, auth_changed) = self.sandbox.apply_verified_id(state);
        if id_changed {
            self.layout_changed = true;
            self.enforce_sandbox_clipboard_guard();
        } else {
            self.layout_changed |= auth_changed;
        }
    }

    fn apply_sandbox_snapshot_fields(&mut self, state: &SandboxState) {
        self.apply_live_sandbox_status(state);
        (self.sandbox.config, self.sandbox.busy, self.sandbox.progress) =
            (state.config.clone(), state.busy, state.progress.clone());
    }

    fn apply_sandbox_feedback(&mut self, outcome: Option<OperationOutcome>, problems: Vec<String>) {
        let applied_outcome = outcome.is_some_and(|o| self.sandbox.apply_operation_outcome(o));
        self.clear_stale_phase_feedback();
        let prev = self.sandbox.last_problem.clone();
        let showing_prev = !applied_outcome && self.sandbox.feedback_from_problem;
        if let Some(first) = problems.into_iter().next() {
            if prev.as_deref() != Some(first.as_str())
                || showing_prev
                || !self.sandbox.feedback.as_ref().is_some_and(SandboxFeedback::is_error)
            {
                self.sandbox.set_problem_feedback(first);
            }
            return;
        }
        if showing_prev {
            self.sandbox.set_feedback(None, None);
        }
        self.sandbox.last_problem = None;
        if !self.sandbox.feedback.as_ref().is_some_and(SandboxFeedback::is_error)
            && !self.sandbox.restore_deferred_operation_error()
        {
            self.sandbox.apply_deferred_feedback();
        }
    }
}
fn state_acknowledges_operation(s: &SandboxState, id: u64) -> bool {
    s.active_operation.as_ref().is_some_and(|a| a.id >= id) || s.last_operation.as_ref().is_some_and(|o| o.id >= id)
}
#[cfg(test)]
#[path = "sandbox_startup_tests.rs"]
mod startup_tests;
#[cfg(test)]
#[path = "sandbox_tests.rs"]
pub(super) mod tests;
