//! Disconnected, stale, and deferred sandbox feedback reconciliation across watch reconnects.

use super::super::{CloneTargetState, ConfigMutationScope, SandboxCloned, SandboxFeedback, SandboxModel};

impl SandboxModel {
    fn is_sandbox_applicable(&self) -> bool {
        self.supported || self.restore_supported
    }
    fn is_blocked_for_notice(&self) -> bool {
        self.watch_stopped
            || !self.supported
            || self.pending_rpcs > 0
            || self.feedback.as_ref().is_some_and(SandboxFeedback::is_warning_or_error)
    }
    /// Record feedback for a discarded RPC, suppressing superseded clone warnings.
    pub fn record_discarded_feedback(&mut self, feedback: SandboxFeedback, was_current: bool) {
        if !self.is_sandbox_applicable()
            || (!was_current && is_clone_feedback(&feedback) && self.has_pending_clone_superseding_rpc())
        {
            return;
        }
        if self.is_blocked_for_notice() {
            self.store_deferred_notice(feedback);
            return;
        }
        let mirrored = (!self.snapshot_received || feedback == SandboxFeedback::CloneOutcomeUnknown)
            && self.store_deferred_notice(feedback.clone());
        let origin = mirrored_feedback_origin(&feedback, mirrored);
        if !mirrored && !matches!(feedback, SandboxFeedback::CloneOutcomeUnknown | SandboxFeedback::Cloned { .. }) {
            self.stash_displayed_clone_feedback();
        }
        self.set_feedback(Some(feedback), None);
        self.feedback_origin = origin;
    }

    /// Preserve outcome-unknown feedback from a disconnected RPC until reconnect.
    pub fn record_disconnected_feedback(&mut self, feedback: Option<SandboxFeedback>, was_current: bool) {
        let Some(fb) = feedback.filter(|_| self.is_sandbox_applicable()) else { return };
        let superseded = if matches!(fb, SandboxFeedback::CloneOutcomeUnknown) {
            self.has_pending_clone_rpc()
        } else {
            is_clone_feedback(&fb) && self.has_pending_clone_superseding_rpc()
        };
        if !was_current && superseded {
            return;
        }
        if self.should_defer_disconnected_notice(was_current) {
            self.store_deferred_notice(fb);
        } else {
            if !is_clone_feedback(&fb) {
                self.stash_displayed_clone_feedback();
            }
            self.set_feedback(Some(fb), None);
        }
    }
    /// Preserve a target-bound `CloneOutcomeUnknown` warning from a disconnected clone.
    pub fn record_disconnected_clone(&mut self, target: (Option<u64>, Option<String>), was_current: bool) {
        if !self.is_sandbox_applicable() || (!was_current && self.has_pending_clone_rpc()) {
            return;
        }
        let target_status = self.check_clone_target_state(target.0, target.1.as_deref());
        if self.snapshot_received && target_status == CloneTargetState::Replaced {
            return;
        }
        let bound = target.0.is_some().then_some(target);
        let fb = SandboxFeedback::CloneOutcomeUnknown;
        if self.should_defer_disconnected_notice(was_current) || target_status == CloneTargetState::Unverified {
            self.set_pending_clone(Some(fb), bound);
        } else {
            self.set_feedback(Some(fb), bound);
        }
    }

    fn should_defer_disconnected_notice(&self, was_current: bool) -> bool {
        was_current || !self.snapshot_received || self.is_blocked_for_notice()
    }

    /// Route a deferred notice to the clone, outcome-unknown, or general slot without
    /// erasing a concrete deferred RPC refusal or dispatched clone outcome.
    /// Returns `true` when `feedback` was retained in the deferred slot.
    pub fn store_deferred_notice(&mut self, feedback: SandboxFeedback) -> bool {
        if is_clone_feedback(&feedback) {
            if self.can_store_deferred_clone(&feedback) {
                self.set_pending_clone(Some(feedback), None);
                return true;
            }
            if !matches!(feedback, SandboxFeedback::CloneTargetChanged) {
                return false;
            }
        }
        if matches!(feedback, SandboxFeedback::RequestOutcomeUnknown) {
            self.pending_outcome_unknown = true;
            self.bump_secondary_rev();
            return false;
        }
        let existing_error = self.pending_discarded_feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        if feedback.is_error() || (!existing_error && self.pending_scoped_refusals.is_empty()) {
            self.pending_discarded_feedback = Some(feedback);
            self.bump_secondary_rev();
            return true;
        }
        false
    }

    fn can_store_deferred_clone(&self, incoming: &SandboxFeedback) -> bool {
        let Some(existing) = self.pending_clone_feedback.as_ref() else {
            return true;
        };
        if existing.is_error() {
            return incoming.is_error();
        }
        if matches!(incoming, SandboxFeedback::CloneTargetChanged) {
            return !matches!(existing, SandboxFeedback::Cloned { .. } | SandboxFeedback::CloneOutcomeUnknown);
        }
        true
    }

    /// Retain a pre-interruption RPC refusal unless a superseding mutation or
    /// matching retry is pending (never dropping config/mount refusals solely
    /// because an unrelated lifecycle operation succeeded).
    pub fn record_stale_rpc_failure(&mut self, err: String, scope: Option<ConfigMutationScope>) {
        if self.should_drop_stale_rpc_failure(scope.as_ref()) {
            return;
        }
        let fb = Self::rpc_error_feedback(err);
        let has_error = self.feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        if self.watch_stopped || !self.supported || !self.snapshot_received || has_error || self.pending_rpcs > 0 {
            self.store_deferred_rpc_failure(fb, scope);
        } else {
            self.stash_displayed_uncertain_outcomes();
            self.stash_displayed_clone_feedback();
            self.set_feedback(Some(fb), None);
            self.feedback_rpc_scope = Some(scope);
        }
    }

    fn should_drop_stale_rpc_failure(&self, scope: Option<&ConfigMutationScope>) -> bool {
        !self.is_sandbox_applicable()
            || self.has_pending_overlapping_config_rpc(scope)
            || (scope.is_none() && (self.has_pending_lifecycle_rpc() || self.has_lifecycle_outcome_feedback()))
    }
    fn has_pending_overlapping_config_rpc(&self, scope: Option<&ConfigMutationScope>) -> bool {
        scope
            .is_some_and(|inc| self.pending_rpc_kinds.iter().any(|k| k.config_scope().is_some_and(|p| p.overlaps(inc))))
    }
    fn has_lifecycle_outcome_feedback(&self) -> bool {
        self.snapshot_received && self.feedback.as_ref().is_some_and(SandboxFeedback::is_operation_result)
    }

    /// Preserve a clone outcome settled after a watch interruption until target identity is verified.
    pub fn record_stale_clone_outcome(
        &mut self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) {
        if !self.is_sandbox_applicable() {
            return;
        }
        let status = self.resolve_clone_target_status(&target, target_matches);
        let Some(action) = self.classify_stale_clone(result, target, status) else {
            return;
        };
        let defer_only = self.must_defer_stale_clone(status, action.target.is_some());
        if action.defer || defer_only || !self.snapshot_received {
            self.set_pending_clone(Some(action.feedback.clone()), action.target.clone());
        }
        if !defer_only {
            self.set_feedback(Some(action.feedback), action.target);
        }
    }

    pub(super) fn resolve_clone_target_status(
        &self,
        target: &(Option<u64>, Option<String>),
        matches: bool,
    ) -> CloneTargetState {
        if matches { CloneTargetState::Matched } else { self.check_clone_target_state(target.0, target.1.as_deref()) }
    }

    fn must_defer_stale_clone(&self, status: CloneTargetState, has_target: bool) -> bool {
        self.is_blocked_for_notice()
            || ((!self.snapshot_received || status == CloneTargetState::Unverified) && has_target)
    }

    /// Pop deferred feedback once targeted clone outcomes match the live VM.
    pub fn apply_deferred_feedback(&mut self) {
        let valid_clone = self.take_valid_deferred_clone();
        let next = if !self.pending_scoped_refusals.is_empty() {
            let (scope, fb) = self.pending_scoped_refusals.remove(0);
            Some((fb, Some(Some(scope))))
        } else if self.pending_discarded_feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            Some((self.pending_discarded_feedback.take().unwrap(), Some(None)))
        } else if std::mem::take(&mut self.pending_outcome_unknown) {
            Some((SandboxFeedback::RequestOutcomeUnknown, None))
        } else {
            self.pending_discarded_feedback.take().map(|fb| (fb, None))
        };
        if let Some((fb, rpc_scope)) = next {
            self.bump_secondary_rev();
            self.set_feedback(Some(fb), None);
            self.feedback_rpc_scope = rpc_scope;
            if let Some((clone_fb, clone_target)) = valid_clone {
                self.set_pending_clone(Some(clone_fb), clone_target);
            }
            return;
        }
        if let Some((clone_fb, clone_target)) = valid_clone {
            self.bump_secondary_rev();
            self.set_feedback(Some(clone_fb), clone_target);
        }
    }

    /// Reconcile a displayed target-bound clone outcome against the live VM identity.
    pub(crate) fn reconcile_displayed_clone_target(&mut self) -> bool {
        let is_clone_fb = matches!(
            self.feedback,
            Some(
                SandboxFeedback::Cloned { .. }
                    | SandboxFeedback::CloneOutcomeUnknown
                    | SandboxFeedback::Error(_)
                    | SandboxFeedback::OperationFailed
            )
        );
        if !is_clone_fb {
            return false;
        }
        let Some((g, k)) = self.feedback_target.clone() else {
            if matches!(self.feedback, Some(SandboxFeedback::Cloned { .. }))
                && self.phase != super::super::SandboxPhase::Running
            {
                self.set_feedback(None, None);
            }
            return true;
        };
        match self.check_clone_target_state(g, k.as_deref()) {
            CloneTargetState::Matched => {}
            CloneTargetState::Unverified => {
                let fb = self.feedback.take();
                self.set_feedback(None, None);
                if self.pending_clone_feedback.is_none() {
                    self.set_pending_clone(fb, Some((g, k)));
                }
            }
            CloneTargetState::Replaced => self.set_feedback(None, None),
        }
        true
    }

    /// Capture all deferred feedback slots before reconciling a buffered watch snapshot.
    pub(crate) fn take_held_deferred_feedback(&mut self) -> HeldDeferredFeedback {
        HeldDeferredFeedback {
            clone: (self.pending_clone_feedback.take(), self.pending_clone_target.take()),
            scoped: std::mem::take(&mut self.pending_scoped_refusals),
            unscoped: self.pending_discarded_feedback.take(),
            outcome_unknown: std::mem::take(&mut self.pending_outcome_unknown),
        }
    }

    /// Restore deferred clone, scoped, and unscoped refusals held across a buffered snapshot.
    pub(crate) fn restore_held_deferred_feedback(&mut self, held: HeldDeferredFeedback) {
        self.restore_held_deferred_clone(held.clone);
        self.pending_scoped_refusals.extend(held.scoped);
        if self.pending_discarded_feedback.is_none() {
            self.pending_discarded_feedback = held.unscoped;
        }
        self.pending_outcome_unknown |= held.outcome_unknown;
        self.bump_secondary_rev();
    }

    fn restore_held_deferred_clone(&mut self, held: (Option<SandboxFeedback>, Option<CloneVmTarget>)) {
        let (Some(fb), target) = held else { return };
        if self.pending_clone_feedback.is_some() {
            return;
        }
        let replaced = target
            .as_ref()
            .is_some_and(|(g, k)| self.check_clone_target_state(*g, k.as_deref()) == CloneTargetState::Replaced);
        if !replaced {
            (self.pending_clone_feedback, self.pending_clone_target) = (Some(fb), target);
        }
    }

    fn take_valid_deferred_clone(&mut self) -> Option<(SandboxFeedback, Option<CloneVmTarget>)> {
        let fb = self.pending_clone_feedback.take()?;
        let target = self.pending_clone_target.take();
        let target_required = matches!(fb, SandboxFeedback::Cloned { .. }) || target.is_some();
        if !target_required {
            return Some((fb, target));
        }
        if !self.snapshot_received {
            (self.pending_clone_feedback, self.pending_clone_target) = (Some(fb), target);
            return None;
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

    fn should_drop_stale_clone_error(&self, target: &CloneVmTarget, status: CloneTargetState) -> bool {
        self.has_pending_clone_superseding_rpc()
            || (self.snapshot_received && matches!(self.feedback, Some(SandboxFeedback::Cloned { .. })))
            || (self.snapshot_received && target.0.is_none() && self.has_lifecycle_outcome_feedback())
            || (self.snapshot_received && target.0.is_some() && status == CloneTargetState::Replaced)
    }

    fn classify_stale_clone(
        &self,
        result: Result<SandboxCloned, String>,
        target: CloneVmTarget,
        status: CloneTargetState,
    ) -> Option<StaleCloneAction> {
        let bound = target.0.is_some().then_some(target.clone());
        match result {
            Ok(out) => self.classify_stale_clone_ok(out, target, bound, status),
            Err(_) if self.should_drop_stale_clone_error(&target, status) => None,
            Err(err) => Some(StaleCloneAction {
                feedback: Self::rpc_error_feedback(err),
                target: bound,
                defer: status == CloneTargetState::Unverified,
            }),
        }
    }

    fn classify_stale_clone_ok(
        &self,
        out: SandboxCloned,
        target: CloneVmTarget,
        bound: Option<CloneVmTarget>,
        status: CloneTargetState,
    ) -> Option<StaleCloneAction> {
        if self.has_pending_clone_superseding_rpc() {
            return None;
        }
        if !self.snapshot_received {
            return Some(StaleCloneAction {
                feedback: if bound.is_some() {
                    SandboxFeedback::Cloned { guest_path: out.guest_path }
                } else {
                    SandboxFeedback::CloneOutcomeUnknown
                },
                target: bound,
                defer: true,
            });
        }
        match status {
            CloneTargetState::Matched => Some(StaleCloneAction {
                feedback: SandboxFeedback::Cloned { guest_path: out.guest_path },
                target: Some(target),
                defer: false,
            }),
            CloneTargetState::Unverified if bound.is_some() => Some(StaleCloneAction {
                feedback: SandboxFeedback::Cloned { guest_path: out.guest_path },
                target: bound,
                defer: true,
            }),
            CloneTargetState::Replaced if bound.is_some() => None,
            _ => Some(StaleCloneAction { feedback: SandboxFeedback::CloneOutcomeUnknown, target: bound, defer: true }),
        }
    }
}

fn is_clone_feedback(fb: &SandboxFeedback) -> bool {
    matches!(
        fb,
        SandboxFeedback::CloneOutcomeUnknown | SandboxFeedback::Cloned { .. } | SandboxFeedback::CloneTargetChanged
    )
}
fn mirrored_feedback_origin(fb: &SandboxFeedback, mirrored: bool) -> super::super::FeedbackOrigin {
    match (mirrored, is_clone_feedback(fb)) {
        (false, _) => super::super::FeedbackOrigin::Direct,
        (true, true) => super::super::FeedbackOrigin::MirrorsClone,
        (true, false) => super::super::FeedbackOrigin::MirrorsDiscarded,
    }
}
type CloneVmTarget = (Option<u64>, Option<String>);

/// Deferred feedback held across a buffered watch snapshot during `on_sandbox_failed`.
pub(crate) struct HeldDeferredFeedback {
    clone: (Option<SandboxFeedback>, Option<CloneVmTarget>),
    scoped: Vec<(ConfigMutationScope, SandboxFeedback)>,
    unscoped: Option<SandboxFeedback>,
    outcome_unknown: bool,
}

struct StaleCloneAction {
    feedback: SandboxFeedback,
    target: Option<CloneVmTarget>,
    defer: bool,
}
