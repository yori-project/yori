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
        self.feedback_rev = self.feedback_rev.wrapping_add(1);
        (self.feedback, self.feedback_target, self.feedback_from_problem, self.feedback_origin) =
            (feedback, target, false, super::FeedbackOrigin::Direct);
        (self.feedback_op_id, self.feedback_rpc_scope) = (None, None);
    }
    pub(super) fn bump_secondary_rev(&mut self) {
        self.secondary_feedback_rev = self.secondary_feedback_rev.wrapping_add(1);
    }
    /// Stash a failed operation error behind a temporary problem or disconnect.
    pub fn stash_active_operation_error(&mut self) {
        if let (Some(op_id), Some(prev)) = (self.feedback_op_id, self.feedback.clone())
            && prev.is_error()
        {
            self.deferred_operation_error = Some((op_id, prev));
            self.bump_secondary_rev();
        }
    }
    /// Stash a displayed RPC refusal behind a temporary problem or disconnect.
    pub fn stash_displayed_rpc_failure(&mut self) {
        if let (Some(scope), Some(fb)) = (self.feedback_rpc_scope.take(), self.feedback.clone())
            && fb.is_error()
        {
            self.store_deferred_rpc_failure(fb, scope);
        }
    }
    /// Stash a displayed `RequestOutcomeUnknown` notice across transient problems or disconnects.
    pub fn stash_displayed_outcome_unknown(&mut self) {
        if matches!(self.feedback, Some(SandboxFeedback::RequestOutcomeUnknown)) {
            self.pending_outcome_unknown = true;
            self.bump_secondary_rev();
        }
    }
    /// Stash a displayed picker or discard notice across transient problems or disconnects.
    pub fn stash_displayed_client_notice(&mut self) {
        let notice =
            self.feedback.clone().filter(|f| f.is_client_notice() && !matches!(f, SandboxFeedback::NotConnected));
        if let Some(fb) = notice {
            self.store_deferred_notice(fb);
        }
    }
    /// Display a daemon problem while preserving any failed op, refusal, client notice, or clone outcome.
    pub fn set_problem_feedback(&mut self, problem: String) {
        self.stash_active_operation_error();
        self.stash_displayed_rpc_failure();
        self.stash_displayed_clone_feedback();
        self.stash_displayed_outcome_unknown();
        self.stash_displayed_client_notice();
        (self.feedback_rev, self.feedback) =
            (self.feedback_rev.wrapping_add(1), Some(SandboxFeedback::Error(problem.clone())));
        (self.feedback_target, self.last_problem, self.feedback_from_problem) = (None, Some(problem), true);
        (self.feedback_op_id, self.feedback_rpc_scope) = (None, None);
    }
    /// Stash a displayed target-bound clone outcome behind a temporary problem or disconnect.
    pub fn stash_displayed_clone_feedback(&mut self) {
        let (true, Some(fb)) = (self.pending_clone_feedback.is_none(), self.feedback.clone()) else { return };
        let is_clone = matches!(
            fb,
            SandboxFeedback::Cloned { .. }
                | SandboxFeedback::CloneOutcomeUnknown
                | SandboxFeedback::Error(_)
                | SandboxFeedback::OperationFailed
        );
        if is_clone && (self.feedback_target.is_some() || matches!(fb, SandboxFeedback::CloneOutcomeUnknown)) {
            self.set_pending_clone(Some(fb), self.feedback_target.clone());
        }
    }
    pub(super) fn set_pending_clone(
        &mut self,
        fb: Option<SandboxFeedback>,
        target: Option<(Option<u64>, Option<String>)>,
    ) {
        (self.pending_clone_feedback, self.pending_clone_target) = (fb, target);
        self.bump_secondary_rev();
    }
    /// Restore an independent operation failure that was hidden behind a now-cleared problem.
    pub fn restore_deferred_operation_error(&mut self) -> bool {
        if !self.snapshot_received {
            return false;
        }
        let Some((op_id, fb)) = self.deferred_operation_error.take() else { return false };
        self.bump_secondary_rev();
        if op_id != self.seen_operation_id {
            return false;
        }
        self.stash_displayed_uncertain_outcomes();
        self.stash_displayed_clone_feedback();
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
        self.bump_secondary_rev();
        let has_scoped_refusal = self.feedback_rpc_scope.as_ref().is_some_and(Option::is_some);
        if !outcome.ok {
            if has_scoped_refusal {
                self.stash_displayed_rpc_failure();
            }
            self.stash_displayed_client_notice();
            self.stash_displayed_uncertain_outcomes();
            let fb = outcome
                .error
                .filter(|e| !e.trim().is_empty())
                .map_or(SandboxFeedback::OperationFailed, SandboxFeedback::Error);
            self.set_feedback(Some(fb), None);
            self.feedback_op_id = Some(outcome.id);
            return true;
        }
        if outcome.kind == SandboxOperation::ResetDisk {
            self.set_pending_clone(None, None);
        }
        if !self.keep_visible_on_operation_success(outcome.kind, has_scoped_refusal) {
            self.set_feedback(operation_success_feedback(outcome.kind), None);
        }
        true
    }
    fn keep_visible_on_operation_success(&self, kind: SandboxOperation, has_scoped_refusal: bool) -> bool {
        has_scoped_refusal
            || (kind != SandboxOperation::ResetDisk
                && matches!(self.feedback, Some(SandboxFeedback::CloneOutcomeUnknown)))
            || self.feedback.as_ref().is_some_and(SandboxFeedback::is_client_notice)
            || matches!(self.feedback, Some(SandboxFeedback::RequestOutcomeUnknown))
    }

    /// Update pending-RPC counters, preserving independent deferred notices/refusals.
    pub fn prepare_queued_effect(&mut self, effect: &super::SandboxEffect) {
        let kind = PendingRpcKind::for_effect(effect);
        if matches!(kind, PendingRpcKind::Lifecycle) {
            self.deferred_operation_error = None;
        }
        self.stash_displayed_uncertain_outcomes();
        if matches!(kind, PendingRpcKind::Config(_) | PendingRpcKind::Clone) {
            self.stash_active_operation_error();
            self.stash_displayed_rpc_failure();
            if matches!(kind, PendingRpcKind::Config(_)) {
                self.stash_displayed_clone_feedback();
            }
        } else if self.feedback_rpc_scope.as_ref().is_some_and(Option::is_some) {
            self.stash_displayed_rpc_failure();
        }
        self.prune_deferred_refusals(&kind);
        if !self.feedback_from_problem {
            self.set_feedback(None, None);
        }
        self.pending_rpc_kinds.push_back(kind);
        (self.pending_rpcs, self.busy) = (self.pending_rpcs + 1, true);
    }

    fn prune_deferred_refusals(&mut self, kind: &PendingRpcKind) {
        if let PendingRpcKind::Config(scope) = kind {
            self.pending_scoped_refusals.retain(|(prev, _)| !prev.overlaps(scope));
        }
        if matches!(kind, PendingRpcKind::Lifecycle)
            || !self.pending_discarded_feedback.as_ref().is_some_and(SandboxFeedback::is_warning_or_error)
        {
            self.pending_discarded_feedback = None;
        }
        let drop_clone = matches!(kind, PendingRpcKind::Clone)
            || (matches!(kind, PendingRpcKind::Lifecycle)
                && !matches!(self.pending_clone_feedback, Some(SandboxFeedback::CloneOutcomeUnknown)));
        if drop_clone {
            self.set_pending_clone(None, None);
        }
        self.bump_secondary_rev();
    }

    /// True when `ws` carries a daemon problem or an unseen failed operation.
    pub fn snapshot_has_new_error(&self, ws: &super::SandboxState) -> bool {
        !ws.problems.is_empty() || ws.last_operation.as_ref().is_some_and(|op| op.id > self.seen_operation_id && !op.ok)
    }
    /// Whether the currently displayed feedback banner can be dismissed by the user.
    pub fn can_dismiss_feedback(&self) -> bool {
        self.feedback.as_ref().is_some_and(|fb| {
            !self.feedback_from_problem && !matches!(fb, SandboxFeedback::Reconnecting | SandboxFeedback::WatchStopped)
        })
    }
    /// Dismiss displayed non-problem feedback only if its revision and content match.
    pub fn dismiss_feedback_if(&mut self, rev: u64, expected: &SandboxFeedback) {
        if self.feedback_rev == rev && self.feedback.as_ref() == Some(expected) {
            self.dismiss_feedback();
        }
    }
    /// Dismiss displayed non-problem feedback and surface the next queued refusal or clone result.
    pub fn dismiss_feedback(&mut self) {
        if !self.can_dismiss_feedback() {
            return;
        }
        match self.feedback_origin {
            super::FeedbackOrigin::Direct => {}
            super::FeedbackOrigin::MirrorsDiscarded => {
                self.pending_discarded_feedback = None;
                self.bump_secondary_rev();
            }
            super::FeedbackOrigin::MirrorsClone => self.set_pending_clone(None, None),
        }
        self.set_feedback(None, None);
        if !self.restore_deferred_operation_error() {
            self.apply_deferred_feedback();
        }
    }

    /// Next queued action refusal or verified clone outcome waiting behind an active daemon problem.
    pub fn secondary_feedback(&self) -> Option<&SandboxFeedback> {
        if !self.feedback_from_problem {
            return None;
        }
        self.deferred_operation_error
            .as_ref()
            .map(|(_, fb)| fb)
            .or_else(|| self.pending_scoped_refusals.first().map(|(_, fb)| fb))
            .or(self.pending_discarded_feedback.as_ref())
            .or_else(|| self.pending_outcome_unknown.then_some(&SandboxFeedback::RequestOutcomeUnknown))
            .or_else(|| self.verified_pending_clone_feedback())
    }
    /// Dismiss the secondary feedback only if its revision and content match.
    pub fn dismiss_secondary_feedback_if(&mut self, rev: u64, expected: &SandboxFeedback) {
        if self.secondary_feedback_rev == rev && self.secondary_feedback() == Some(expected) {
            self.dismiss_secondary_feedback();
        }
    }
    /// Dismiss the currently displayed secondary action refusal or clone outcome
    /// without clearing the active daemon problem above it.
    pub fn dismiss_secondary_feedback(&mut self) {
        if !self.feedback_from_problem {
            return;
        }
        let changed = self.deferred_operation_error.take().is_some()
            || (!self.pending_scoped_refusals.is_empty() && {
                self.pending_scoped_refusals.remove(0);
                true
            })
            || self.pending_discarded_feedback.take().is_some()
            || std::mem::take(&mut self.pending_outcome_unknown)
            || (self.verified_pending_clone_feedback().is_some() && {
                (self.pending_clone_feedback, self.pending_clone_target) = (None, None);
                true
            });
        if changed {
            self.bump_secondary_rev();
        }
    }

    fn verified_pending_clone_feedback(&self) -> Option<&SandboxFeedback> {
        let fb = self.pending_clone_feedback.as_ref()?;
        let target_required = matches!(fb, SandboxFeedback::Cloned { .. }) || self.pending_clone_target.is_some();
        if !target_required {
            return Some(fb);
        }
        if !self.snapshot_received {
            return None;
        }
        let matched = self
            .pending_clone_target
            .as_ref()
            .is_some_and(|(g, k)| self.check_clone_target_state(*g, k.as_deref()) == CloneTargetState::Matched);
        matched.then_some(fb)
    }

    /// Apply a live clone outcome while preserving active diagnostics and deferring unverified targets.
    pub fn record_live_clone_outcome(
        &mut self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) {
        if self.pending_rpcs > 0 {
            return;
        }
        let status = self.resolve_clone_target_status(&target, target_matches);
        match result {
            Ok(out) if status == CloneTargetState::Matched => self.record_live_clone_success(out.guest_path, target),
            Ok(out) if status == CloneTargetState::Unverified && target.0.is_some() => {
                self.set_pending_clone(Some(SandboxFeedback::Cloned { guest_path: out.guest_path }), Some(target));
            }
            Ok(_) => {}
            Err(err) => self.record_live_clone_err(err, target, status),
        }
    }

    fn record_live_clone_err(&mut self, err: String, target: (Option<u64>, Option<String>), status: CloneTargetState) {
        if target.0.is_some() && status == CloneTargetState::Replaced {
            if self.feedback.is_none() {
                self.set_feedback(Some(SandboxFeedback::CloneTargetChanged), None);
            }
            return;
        }
        if target.0.is_some() && status == CloneTargetState::Unverified {
            self.set_pending_clone(Some(Self::rpc_error_feedback(err)), Some(target));
            return;
        }
        let bound = target.0.is_some().then_some(target);
        self.record_live_clone_failure(err, bound);
    }

    /// Show or defer a matching live clone success behind any active diagnostic.
    pub fn record_live_clone_success(&mut self, guest_path: String, target: (Option<u64>, Option<String>)) {
        let fb = SandboxFeedback::Cloned { guest_path };
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            self.set_pending_clone(Some(fb), Some(target));
        } else {
            self.stash_displayed_outcome_unknown();
            self.set_pending_clone(None, None);
            self.set_feedback(Some(fb), Some(target));
        }
    }
    fn record_live_clone_failure(&mut self, err: String, target: Option<(Option<u64>, Option<String>)>) {
        let fb = Self::rpc_error_feedback(err);
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            self.set_pending_clone(Some(fb), target);
        } else {
            self.stash_displayed_outcome_unknown();
            self.set_feedback(Some(fb), target);
        }
    }

    /// Record an unrelated live RPC failure without clobbering deferred clones or other scopes.
    pub fn record_live_rpc_failure(
        &mut self,
        err: String,
        preserve_buffered_error: bool,
        scope: Option<ConfigMutationScope>,
    ) {
        let fb = Self::rpc_error_feedback(err);
        let active_diag = preserve_buffered_error || self.feedback_from_problem || self.feedback_op_id.is_some();
        if active_diag && self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            self.store_deferred_rpc_failure(fb, scope);
        } else {
            self.stash_displayed_uncertain_outcomes();
            self.set_feedback(Some(fb), None);
            self.feedback_rpc_scope = Some(scope);
        }
    }
    pub(super) fn store_deferred_rpc_failure(&mut self, fb: SandboxFeedback, scope: Option<ConfigMutationScope>) {
        if let Some(scope) = scope {
            self.pending_scoped_refusals.retain(|(prev, _)| !prev.overlaps(&scope));
            self.pending_scoped_refusals.push((scope, fb));
        } else {
            self.pending_discarded_feedback = Some(fb);
        }
        self.bump_secondary_rev();
    }

    /// Map an RPC error string into structured feedback, using a localized fallback if blank.
    pub fn rpc_error_feedback(err: String) -> SandboxFeedback {
        if err.trim().is_empty() { SandboxFeedback::OperationFailed } else { SandboxFeedback::Error(err) }
    }
    /// Stash any displayed uncertain-outcome warning (`RequestOutcomeUnknown` or `CloneOutcomeUnknown`).
    pub(super) fn stash_displayed_uncertain_outcomes(&mut self) {
        self.stash_displayed_outcome_unknown();
        if matches!(self.feedback, Some(SandboxFeedback::CloneOutcomeUnknown)) {
            self.stash_displayed_clone_feedback();
        }
    }
    /// Record a non-fatal client notice without overwriting errors, uncertain outcomes, or clones.
    pub fn record_client_notice(&mut self, feedback: SandboxFeedback) {
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            self.store_deferred_notice(feedback);
            return;
        }
        self.stash_displayed_uncertain_outcomes();
        if !matches!(feedback, SandboxFeedback::CloneOutcomeUnknown | SandboxFeedback::Cloned { .. }) {
            self.stash_displayed_clone_feedback();
        }
        self.set_feedback(Some(feedback), None);
    }
}
fn operation_success_feedback(kind: SandboxOperation) -> Option<SandboxFeedback> {
    use SandboxOperation as Op;
    match kind {
        Op::Start | Op::Restart => Some(SandboxFeedback::Running),
        Op::Stop => Some(SandboxFeedback::Stopped),
        Op::ResetDisk => Some(SandboxFeedback::DiskReset),
        Op::RepairImage => Some(SandboxFeedback::ImageRepaired),
        Op::Unknown => None,
    }
}

#[cfg(test)]
#[path = "sandbox_feedback_tests.rs"]
mod tests;
