//! Sandbox operation-outcome, problem, and deferred/stale feedback reconciliation.

use super::{
    CloneTargetState, ConfigMutationScope, OperationOutcome, PendingRpcKind, SandboxCloned, SandboxFeedback,
    SandboxModel, SandboxOperation,
};

#[path = "sandbox_stale_feedback.rs"]
mod stale;

impl SandboxModel {
    /// Replace displayed feedback from a non-problem source (operation, RPC, or user action).
    pub fn set_feedback(&mut self, feedback: Option<SandboxFeedback>, target: Option<(Option<u64>, Option<String>)>) {
        (self.feedback, self.feedback_target, self.feedback_from_problem, self.feedback_op_id) =
            (feedback, target, false, None);
    }

    /// Stash a failed operation error behind a temporary problem or disconnect.
    pub fn stash_active_operation_error(&mut self) {
        if let (Some(op_id), Some(prev)) = (self.feedback_op_id, self.feedback.clone())
            && prev.is_error()
        {
            self.deferred_operation_error = Some((op_id, prev));
        }
    }

    /// Display a daemon problem or watch error while preserving any failed operation.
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

    /// Update pending-RPC counters, preserving deferred clone notices on config edits.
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
        if !self.pending_discarded_feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            return false;
        }
        match kind {
            PendingRpcKind::Lifecycle => false,
            PendingRpcKind::Clone => self.pending_discarded_scope.is_some(),
            PendingRpcKind::Config(scope) => {
                !self.pending_discarded_scope.as_ref().is_some_and(|prev| prev.overlaps(scope))
            }
        }
    }

    /// True when `ws` carries a daemon problem or an unseen failed operation.
    pub fn snapshot_has_new_error(&self, ws: &super::SandboxState) -> bool {
        !ws.problems.is_empty() || ws.last_operation.as_ref().is_some_and(|op| op.id > self.seen_operation_id && !op.ok)
    }

    /// Apply a live clone outcome while preserving active diagnostics and deferring unverified targets.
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
        let status = self.resolve_clone_target_status(&target, target_matches);
        match result {
            Ok(out) if status == CloneTargetState::Matched => self.record_live_clone_success(out.guest_path, target),
            Ok(out) if status == CloneTargetState::Unverified && target.0.is_some() => {
                (self.pending_clone_feedback, self.pending_clone_target) =
                    (Some(SandboxFeedback::Cloned { guest_path: out.guest_path }), Some(target));
            }
            Ok(_) => {}
            Err(err) => self.record_live_clone_err(err, target, status, preserve_buffered_error),
        }
    }

    fn record_live_clone_err(
        &mut self,
        err: String,
        target: (Option<u64>, Option<String>),
        status: CloneTargetState,
        preserve_buffered_error: bool,
    ) {
        if target.0.is_some() && status == CloneTargetState::Replaced {
            if self.feedback.is_none() {
                self.set_feedback(Some(SandboxFeedback::CloneTargetChanged), None);
            }
            return;
        }
        if target.0.is_some() && status == CloneTargetState::Unverified {
            (self.pending_clone_feedback, self.pending_clone_target) =
                (Some(Self::rpc_error_feedback(err)), Some(target));
            return;
        }
        let active_diag = preserve_buffered_error || self.feedback_from_problem || self.feedback_op_id.is_some();
        let bound = target.0.is_some().then_some(target);
        self.record_live_clone_failure(err, active_diag, bound);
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

    /// Record an unrelated live RPC failure without clobbering deferred clones.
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

    /// Record a non-fatal client notice without overwriting active or deferred errors.
    pub fn record_client_notice(&mut self, feedback: SandboxFeedback) {
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            self.store_deferred_notice(feedback);
        } else {
            self.set_feedback(Some(feedback), None);
        }
    }
}

#[cfg(test)]
#[path = "sandbox_feedback_tests.rs"]
mod tests;
