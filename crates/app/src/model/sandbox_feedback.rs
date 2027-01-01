//! Sandbox operation-outcome, problem, and deferred/stale feedback reconciliation.

use super::{
    CloneTargetState, ConfigMutationScope, OperationOutcome, PendingRpcKind, SandboxCloned, SandboxFeedback,
    SandboxModel, SandboxOperation,
};

impl SandboxModel {
    /// Replace displayed feedback from a non-problem source (operation, RPC, or user action).
    pub fn set_feedback(&mut self, feedback: Option<SandboxFeedback>, target: Option<(Option<u64>, Option<String>)>) {
        (self.feedback, self.feedback_target, self.feedback_from_problem, self.feedback_op_id) =
            (feedback, target, false, None);
    }

    /// Preserve the currently displayed failed operation error behind a temporary
    /// problem or transient disconnect so recovery can restore it if still current.
    pub fn stash_active_operation_error(&mut self) {
        if let (Some(op_id), Some(prev)) = (self.feedback_op_id, self.feedback.clone())
            && prev.is_error()
        {
            self.deferred_operation_error = Some((op_id, prev));
        }
    }

    /// Display a daemon problem or transient watch error, preserving any
    /// independent operation failure behind it until the problem clears.
    pub fn set_problem_feedback(&mut self, problem: String) {
        self.stash_active_operation_error();
        self.feedback = Some(SandboxFeedback::Error(problem.clone()));
        (self.feedback_target, self.last_problem, self.feedback_from_problem, self.feedback_op_id) =
            (None, Some(problem), true, None);
    }

    /// Restore an independent operation failure that was hidden behind a now-cleared problem.
    pub fn restore_deferred_operation_error(&mut self) -> bool {
        let Some((op_id, fb)) = self.deferred_operation_error.take() else {
            return false;
        };
        if op_id != self.seen_operation_id {
            return false;
        }
        self.set_feedback(Some(fb), None);
        self.feedback_op_id = Some(op_id);
        true
    }

    /// Record an unseen daemon operation outcome into structured feedback.
    /// Returns `true` when an unseen operation outcome was applied.
    pub fn apply_operation_outcome(&mut self, outcome: OperationOutcome) -> bool {
        if outcome.id <= self.seen_operation_id {
            return false;
        }
        (self.seen_operation_id, self.last_seen_operation, self.deferred_operation_error) =
            (outcome.id, Some(outcome.clone()), None);
        if !outcome.ok {
            let fb = match outcome.error.filter(|e| !e.trim().is_empty()) {
                Some(err) => SandboxFeedback::Error(err),
                None => SandboxFeedback::OperationFailed,
            };
            self.set_feedback(Some(fb), None);
            self.feedback_op_id = Some(outcome.id);
            return true;
        }
        let fb = match outcome.kind {
            SandboxOperation::Start | SandboxOperation::Restart => Some(SandboxFeedback::Running),
            SandboxOperation::Stop => Some(SandboxFeedback::Stopped),
            SandboxOperation::ResetDisk => Some(SandboxFeedback::DiskReset),
            SandboxOperation::RepairImage => Some(SandboxFeedback::ImageRepaired),
            SandboxOperation::Unknown => None,
        };
        self.set_feedback(fb, None);
        true
    }

    /// Update pending-RPC counters and clear only feedback superseded by `effect`.
    /// Unrelated config/mount edits preserve deferred clone outcomes so fixing a
    /// broken mount does not swallow a pending clone notice behind that problem.
    pub fn prepare_queued_effect(&mut self, effect: &super::SandboxEffect) {
        let kind = PendingRpcKind::for_effect(effect);
        if matches!(kind, PendingRpcKind::Lifecycle) {
            self.deferred_operation_error = None;
        }
        if !self.preserves_deferred_refusal(&kind) {
            (self.pending_discarded_feedback, self.pending_discarded_scope) = (None, None);
        }
        if !matches!(kind, PendingRpcKind::Config(_)) {
            (self.pending_clone_feedback, self.pending_clone_target) = (None, None);
        }
        if !self.feedback_from_problem {
            self.set_feedback(None, None);
        }
        self.pending_rpc_kinds.push_back(kind);
        (self.pending_rpcs, self.busy) = (self.pending_rpcs + 1, true);
    }

    fn preserves_deferred_refusal(&self, kind: &PendingRpcKind) -> bool {
        let Some(scope) = kind.config_scope() else { return false };
        let overlaps = self.pending_discarded_scope.as_ref().is_some_and(|prev| prev.overlaps(scope));
        self.feedback_from_problem
            && self.pending_discarded_feedback.as_ref().is_some_and(SandboxFeedback::is_error)
            && !overlaps
    }

    /// True when `ws` carries a daemon problem or an unseen failed operation.
    pub fn snapshot_has_new_error(&self, ws: &super::SandboxState) -> bool {
        !ws.problems.is_empty() || ws.last_operation.as_ref().is_some_and(|op| op.id > self.seen_operation_id && !op.ok)
    }

    /// Apply a live (current-connection) clone outcome, preserving replacement VM
    /// diagnostics and any active daemon problem or failed operation.
    pub fn record_live_clone_outcome(
        &mut self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
        preserve_buffered_error: bool,
    ) {
        if self.pending_rpcs > 0 {
            return;
        }
        match result {
            Ok(out) if target_matches => self.record_live_clone_success(out.guest_path, target),
            Ok(_) => {}
            Err(err) => {
                let target_changed = target.0.is_some() && !target_matches;
                if target_changed {
                    if self.feedback.is_none() {
                        self.set_feedback(Some(SandboxFeedback::CloneTargetChanged), None);
                    }
                } else {
                    let active_diag =
                        preserve_buffered_error || self.feedback_from_problem || self.feedback_op_id.is_some();
                    let bound = target.0.is_some().then_some(target);
                    self.record_live_clone_failure(err, active_diag, bound);
                }
            }
        }
    }

    /// Show or defer a matching live clone success behind any active diagnostic.
    pub fn record_live_clone_success(&mut self, guest_path: String, target: (Option<u64>, Option<String>)) {
        let fb = SandboxFeedback::Cloned { guest_path };
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_clone_feedback, self.pending_clone_target) = (Some(fb), Some(target));
        } else {
            (self.pending_clone_feedback, self.pending_clone_target) = (None, None);
            self.set_feedback(Some(fb), Some(target));
        }
    }

    fn record_live_clone_failure(
        &mut self,
        err: String,
        preserve_active_diag: bool,
        target: Option<(Option<u64>, Option<String>)>,
    ) {
        let fb = Self::rpc_error_feedback(err);
        if preserve_active_diag && self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_clone_feedback, self.pending_clone_target) = (Some(fb), target);
        } else {
            self.set_feedback(Some(fb), target);
        }
    }

    /// Record an unrelated live RPC failure, preserving any active daemon problem
    /// or failed lifecycle operation without clobbering deferred clone outcomes.
    pub fn record_live_rpc_failure(
        &mut self,
        err: String,
        preserve_buffered_error: bool,
        scope: Option<ConfigMutationScope>,
    ) {
        let fb = Self::rpc_error_feedback(err);
        let active_diag = preserve_buffered_error || self.feedback_from_problem || self.feedback_op_id.is_some();
        if active_diag && self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_discarded_feedback, self.pending_discarded_scope) = (Some(fb), scope);
        } else {
            self.set_feedback(Some(fb), None);
        }
    }

    /// Map an RPC error string into structured feedback, using a localized fallback if blank.
    pub fn rpc_error_feedback(err: String) -> SandboxFeedback {
        if err.trim().is_empty() { SandboxFeedback::OperationFailed } else { SandboxFeedback::Error(err) }
    }

    /// Record a non-fatal client notice (such as a stale folder picker target)
    /// without overwriting an active daemon problem or failed operation error.
    pub fn record_client_notice(&mut self, feedback: SandboxFeedback) {
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            self.pending_discarded_feedback = Some(feedback);
        } else {
            self.set_feedback(Some(feedback), None);
        }
    }

    /// Record feedback for a discarded RPC, suppressing superseded stale clone
    /// warnings and preserving active errors or in-flight requests.
    pub fn record_discarded_feedback(&mut self, feedback: SandboxFeedback, was_current: bool) {
        if self.watch_stopped
            || (!was_current && is_clone_feedback(&feedback) && self.has_pending_clone_superseding_rpc())
        {
            return;
        }
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) || self.pending_rpcs > 0 {
            self.store_deferred_notice(feedback);
            return;
        }
        if !self.snapshot_received || feedback == SandboxFeedback::CloneOutcomeUnknown {
            self.store_deferred_notice(feedback.clone());
        }
        self.set_feedback(Some(feedback), None);
    }

    /// Preserve optional outcome-unknown feedback from a disconnected RPC without
    /// overwriting active errors or dropping it before reconnect completes.
    pub fn record_disconnected_feedback(&mut self, feedback: Option<SandboxFeedback>, was_current: bool) {
        let Some(fb) = feedback.filter(|_| !self.watch_stopped) else {
            return;
        };
        if !was_current && is_clone_feedback(&fb) && self.has_pending_clone_superseding_rpc() {
            return;
        }
        if was_current
            || !self.snapshot_received
            || self.pending_rpcs > 0
            || self.feedback.as_ref().is_some_and(SandboxFeedback::is_error)
        {
            self.store_deferred_notice(fb);
        } else {
            self.set_feedback(Some(fb), None);
        }
    }

    /// Preserve a target-bound `CloneOutcomeUnknown` warning from a disconnected
    /// clone RPC, suppressing it once the sandbox is confirmed replaced or superseded.
    pub fn record_disconnected_clone(&mut self, target: (Option<u64>, Option<String>), was_current: bool) {
        if self.watch_stopped || (!was_current && self.has_pending_clone_superseding_rpc()) {
            return;
        }
        let target_status = self.check_clone_target_state(target.0, target.1.as_deref());
        if self.snapshot_received && target_status == CloneTargetState::Replaced {
            return;
        }
        let bound = target.0.is_some().then_some(target);
        let fb = SandboxFeedback::CloneOutcomeUnknown;
        (self.pending_clone_feedback, self.pending_clone_target) = (Some(fb.clone()), bound.clone());
        if !self.should_defer_clone_notice(was_current, target_status) {
            self.set_feedback(Some(fb), bound);
        }
    }

    fn should_defer_clone_notice(&self, was_current: bool, target_status: CloneTargetState) -> bool {
        was_current
            || !self.snapshot_received
            || self.pending_rpcs > 0
            || target_status == CloneTargetState::Unverified
            || self.feedback.as_ref().is_some_and(SandboxFeedback::is_error)
    }

    /// Store a deferred notice in the clone slot when it is a clone outcome,
    /// otherwise in the general deferred slot so unrelated notices never clobber clones.
    pub fn store_deferred_notice(&mut self, feedback: SandboxFeedback) {
        if is_clone_feedback(&feedback) {
            (self.pending_clone_feedback, self.pending_clone_target) = (Some(feedback), None);
        } else {
            (self.pending_discarded_feedback, self.pending_discarded_scope) = (Some(feedback), None);
        }
    }

    /// Retain a concrete refusal from a pre-interruption RPC without applying stale state,
    /// preserving its originating config/mount scope so a later retry can supersede it.
    pub fn record_stale_rpc_failure(&mut self, err: String, scope: Option<ConfigMutationScope>) {
        if self.watch_stopped || self.has_pending_lifecycle_rpc() || self.should_drop_stale_error() {
            return;
        }
        let fb = Self::rpc_error_feedback(err);
        let has_error = self.feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        if !self.snapshot_received || has_error || self.pending_rpcs > 0 {
            (self.pending_discarded_feedback, self.pending_discarded_scope) = (Some(fb.clone()), scope);
        }
        if !has_error && self.pending_rpcs == 0 {
            self.set_feedback(Some(fb), None);
        }
    }

    fn should_drop_stale_error(&self) -> bool {
        self.snapshot_received && self.feedback.as_ref().is_some_and(|fb| !fb.is_error())
    }

    /// Preserve a clone outcome that settled after a watch interruption instead of dropping it.
    pub fn record_stale_clone_outcome(
        &mut self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) {
        if self.watch_stopped {
            return;
        }
        let has_error = self.feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        let Some(action) = self.classify_stale_clone(result, target, target_matches) else {
            return;
        };
        let defer_only = has_error || self.pending_rpcs > 0 || (!self.snapshot_received && action.target.is_some());
        if action.defer || defer_only || !self.snapshot_received {
            self.pending_clone_feedback = Some(action.feedback.clone());
            self.pending_clone_target = action.target.clone();
        }
        if !defer_only {
            self.set_feedback(Some(action.feedback), action.target);
        }
    }

    /// Pop deferred discarded/clone feedback, verifying targeted clone outcomes
    /// still match the live sandbox generation and key before displaying.
    pub fn apply_deferred_feedback(&mut self) {
        let valid_clone = self.take_valid_deferred_clone();
        if let Some(fb) = self.pending_discarded_feedback.take() {
            self.pending_discarded_scope = None;
            self.set_feedback(Some(fb), None);
            if let Some((clone_fb, clone_target)) = valid_clone {
                (self.pending_clone_feedback, self.pending_clone_target) = (Some(clone_fb), clone_target);
            }
            return;
        }
        if let Some((clone_fb, clone_target)) = valid_clone {
            self.set_feedback(Some(clone_fb), clone_target);
        }
    }

    fn take_valid_deferred_clone(&mut self) -> Option<(SandboxFeedback, Option<(Option<u64>, Option<String>)>)> {
        let fb = self.pending_clone_feedback.take()?;
        let target = self.pending_clone_target.take();
        let target_required = matches!(fb, SandboxFeedback::Cloned { .. }) || target.is_some();
        if !target_required {
            return Some((fb, target));
        }
        let status = target
            .as_ref()
            .map_or(CloneTargetState::Replaced, |(g, k)| self.check_clone_target_state(*g, k.as_deref()));
        match status {
            CloneTargetState::Matched => Some((fb, target)),
            CloneTargetState::Unverified => {
                (self.pending_clone_feedback, self.pending_clone_target) = (Some(fb), target);
                None
            }
            CloneTargetState::Replaced => None,
        }
    }

    fn should_drop_stale_clone_error(&self, target: &(Option<u64>, Option<String>), target_matches: bool) -> bool {
        self.has_pending_clone_superseding_rpc()
            || self.should_drop_stale_error()
            || (self.snapshot_received && target.0.is_some() && !target_matches)
    }

    fn classify_stale_clone(
        &self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) -> Option<StaleCloneAction> {
        let bound = target.0.is_some().then_some(target.clone());
        match result {
            Ok(_) if self.has_pending_clone_superseding_rpc() => None,
            Ok(out) if self.snapshot_received && target_matches => Some(StaleCloneAction {
                feedback: SandboxFeedback::Cloned { guest_path: out.guest_path },
                target: Some(target),
                defer: false,
            }),
            Ok(_) if self.snapshot_received && bound.is_some() => None,
            Ok(_) => {
                Some(StaleCloneAction { feedback: SandboxFeedback::CloneOutcomeUnknown, target: bound, defer: true })
            }
            Err(_) if self.should_drop_stale_clone_error(&target, target_matches) => None,
            Err(err) => Some(StaleCloneAction { feedback: Self::rpc_error_feedback(err), target: bound, defer: false }),
        }
    }
}

fn is_clone_feedback(fb: &SandboxFeedback) -> bool {
    matches!(
        fb,
        SandboxFeedback::CloneOutcomeUnknown | SandboxFeedback::Cloned { .. } | SandboxFeedback::CloneTargetChanged
    )
}

struct StaleCloneAction {
    feedback: SandboxFeedback,
    target: Option<(Option<u64>, Option<String>)>,
    defer: bool,
}

#[cfg(test)]
#[path = "sandbox_feedback_tests.rs"]
mod tests;
