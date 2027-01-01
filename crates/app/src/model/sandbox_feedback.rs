//! Sandbox operation-outcome, problem, and deferred/stale feedback reconciliation.

use super::{OperationOutcome, SandboxCloned, SandboxFeedback, SandboxModel, SandboxOperation};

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
        let is_lifecycle = effect.is_lifecycle();
        if is_lifecycle {
            self.deferred_operation_error = None;
        }
        let supersedes_clone = is_lifecycle || matches!(effect, super::SandboxEffect::CloneProject { .. });
        let is_clone_notice = self.pending_discarded_target.is_some()
            || matches!(
                self.pending_discarded_feedback,
                Some(SandboxFeedback::CloneOutcomeUnknown | SandboxFeedback::Cloned { .. })
            );
        if supersedes_clone || !is_clone_notice {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (None, None);
        }
        if !self.feedback_from_problem {
            self.set_feedback(None, None);
        }
        self.pending_rpc_lifecycle.push_back(is_lifecycle);
        (self.pending_rpcs, self.busy) = (self.pending_rpcs + 1, true);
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
                        self.set_feedback(Some(Self::rpc_error_feedback(err)), None);
                    }
                } else {
                    let active_diag =
                        preserve_buffered_error || self.feedback_from_problem || self.feedback_op_id.is_some();
                    let bound = target.0.is_some().then_some(target);
                    self.record_live_rpc_failure_for_target(err, active_diag, bound);
                }
            }
        }
    }

    /// Show or defer a matching live clone success behind any active diagnostic.
    pub fn record_live_clone_success(&mut self, guest_path: String, target: (Option<u64>, Option<String>)) {
        let fb = SandboxFeedback::Cloned { guest_path };
        if self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(fb), Some(target));
        } else {
            if matches!(
                self.pending_discarded_feedback,
                Some(SandboxFeedback::CloneOutcomeUnknown | SandboxFeedback::Cloned { .. })
            ) {
                (self.pending_discarded_feedback, self.pending_discarded_target) = (None, None);
            }
            self.set_feedback(Some(fb), Some(target));
        }
    }

    /// Record a live RPC failure, preserving an independent buffered lifecycle
    /// failure or daemon problem surfaced while reconciling watch state.
    pub fn record_live_rpc_failure(&mut self, err: String, preserve_buffered_error: bool) {
        self.record_live_rpc_failure_for_target(err, preserve_buffered_error, None);
    }

    fn record_live_rpc_failure_for_target(
        &mut self,
        err: String,
        preserve_buffered_error: bool,
        target: Option<(Option<u64>, Option<String>)>,
    ) {
        let fb = Self::rpc_error_feedback(err);
        if preserve_buffered_error && self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(fb), target);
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
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(feedback), None);
        } else {
            self.set_feedback(Some(feedback), None);
        }
    }

    /// Preserve optional outcome-unknown feedback from a disconnected RPC without
    /// overwriting active errors or dropping it before reconnect completes.
    pub fn record_disconnected_feedback(&mut self, feedback: Option<SandboxFeedback>, was_current: bool) {
        let Some(fb) = feedback.filter(|_| !self.watch_stopped) else {
            return;
        };
        if was_current || !self.snapshot_received || self.feedback.as_ref().is_some_and(SandboxFeedback::is_error) {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(fb), None);
        } else {
            self.set_feedback(Some(fb), None);
        }
    }

    /// Retain a concrete refusal from a pre-interruption RPC without applying stale state.
    pub fn record_stale_rpc_failure(&mut self, err: String) {
        if self.watch_stopped || self.pending_rpcs > 0 || self.should_drop_stale_error() {
            return;
        }
        let fb = Self::rpc_error_feedback(err);
        let has_error = self.feedback.as_ref().is_some_and(SandboxFeedback::is_error);
        if !self.snapshot_received || has_error {
            (self.pending_discarded_feedback, self.pending_discarded_target) = (Some(fb.clone()), None);
        }
        if !has_error {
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
        if action.defer || !self.snapshot_received || has_error {
            self.pending_discarded_feedback = Some(action.feedback.clone());
            self.pending_discarded_target = action.target.clone();
        }
        if !has_error {
            self.set_feedback(Some(action.feedback), action.target);
        }
    }

    /// Pop deferred discarded/clone feedback, verifying targeted clone outcomes
    /// still match the live sandbox generation and key before displaying.
    pub fn apply_deferred_feedback(&mut self) {
        let Some(fb) = self.pending_discarded_feedback.take() else {
            return;
        };
        let target = self.pending_discarded_target.take();
        let target_required = matches!(fb, SandboxFeedback::Cloned { .. }) || target.is_some();
        if target_required && !target.as_ref().is_some_and(|(g, k)| self.clone_target_matches(*g, k.as_deref())) {
            return;
        }
        self.set_feedback(Some(fb), target);
    }

    fn classify_stale_clone(
        &self,
        result: Result<SandboxCloned, String>,
        target: (Option<u64>, Option<String>),
        target_matches: bool,
    ) -> Option<StaleCloneAction> {
        match result {
            Ok(_) if self.pending_rpcs > 0 => None,
            Ok(out) if self.snapshot_received && target_matches => Some(StaleCloneAction {
                feedback: SandboxFeedback::Cloned { guest_path: out.guest_path },
                target: Some(target),
                defer: false,
            }),
            Ok(_) => {
                Some(StaleCloneAction { feedback: SandboxFeedback::CloneOutcomeUnknown, target: None, defer: true })
            }
            Err(_) if self.pending_rpcs > 0 || self.should_drop_stale_error() => None,
            Err(err) => Some(StaleCloneAction {
                feedback: Self::rpc_error_feedback(err),
                target: target.0.is_some().then_some(target),
                defer: false,
            }),
        }
    }
}

struct StaleCloneAction {
    feedback: SandboxFeedback,
    target: Option<(Option<u64>, Option<String>)>,
    defer: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_clone_failure_preserves_replacement_vm_diagnostics_and_superseded_ok_never_resurfaces() {
        let mut sb = SandboxModel::default();
        sb.snapshot_received = true;
        sb.generation = Some(2);
        let repl_err = SandboxFeedback::Error("replacement VM boot failed".into());
        sb.set_feedback(Some(repl_err.clone()), None);
        // Live clone refusal from replaced gen 1 must not erase gen 2's diagnostic.
        sb.record_live_clone_outcome(Err("gen 1 refused".into()), (Some(1), Some("k1".into())), false, false);
        assert_eq!(sb.feedback, Some(repl_err.clone()));

        // Same-target live clone refusal must defer behind an active daemon diagnostic,
        // stay bound to its originating target, and be dropped if the VM is replaced.
        sb.feedback_from_problem = true;
        sb.record_live_clone_outcome(Err("clone denied".into()), (Some(2), Some("k2".into())), true, true);
        assert_eq!(sb.feedback, Some(repl_err));
        assert_eq!(sb.pending_discarded_feedback, Some(SandboxFeedback::Error("clone denied".into())));
        assert_eq!(sb.pending_discarded_target, Some((Some(2), Some("k2".into()))));
        // Unrelated config/mount edit preserves deferred clone feedback; replacement VM drops it on apply.
        sb.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
            guest_name: "broken".into(),
            expected_host_path: String::new(),
        });
        assert_eq!(sb.pending_discarded_feedback, Some(SandboxFeedback::Error("clone denied".into())));
        (sb.pending_rpcs, sb.busy, sb.generation, sb.feedback_from_problem) = (0, false, Some(3), false);
        sb.set_feedback(Some(SandboxFeedback::Running), None);
        sb.apply_deferred_feedback();
        assert_eq!(sb.feedback, Some(SandboxFeedback::Running), "stale deferred clone error must not overwrite gen 3");

        // Stale clone A success after reconnect while clone B is pending must not defer CloneOutcomeUnknown.
        sb.set_feedback(None, None);
        sb.pending_rpcs = 1;
        let ok_a = Ok(SandboxCloned { guest_path: "/home/yori/projects/a".into(), method: "git".into() });
        sb.record_stale_clone_outcome(ok_a, (Some(1), Some("k1".into())), false);
        assert_eq!(sb.pending_discarded_feedback, None);

        // Even if a prior CloneOutcomeUnknown was already deferred before retry B, B's live success clears it.
        sb.pending_rpcs = 0;
        sb.pending_discarded_feedback = Some(SandboxFeedback::CloneOutcomeUnknown);
        sb.record_live_clone_outcome(
            Ok(SandboxCloned { guest_path: "/home/yori/projects/b".into(), method: "git".into() }),
            (Some(2), Some("k2".into())),
            true,
            false,
        );
        assert_eq!(sb.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/b".into() }));
        assert_eq!(sb.pending_discarded_feedback, None);
    }

    #[test]
    fn remote_sandbox_flag_does_not_jump_ahead_of_ordered_servers() {
        let mut machines = crate::model::machines::Machines::new("mac".into());
        let srv_id = crate::model::machines::MachineId::new("1111111111111111");
        let remote_sb_id = crate::model::machines::MachineId::new("2222222222222222");
        machines.order = vec![srv_id.clone()];
        machines.set_dialed(vec![
            yori_client::Machine {
                name: "prod".into(),
                fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
                addresses: vec!["10.0.0.2:4710".into()],
                gives: yori_client::Gives::Owner,
                ssh: None,
                last_seen: None,
                let_in: Vec::new(),
                relay: None,
                is_sandbox: false,
            },
            yori_client::Machine {
                name: "remote-sandbox".into(),
                fingerprint: yori_client::Fingerprint::parse("2222222222222222").unwrap(),
                addresses: vec!["10.0.0.3:4710".into()],
                gives: yori_client::Gives::Owner,
                ssh: None,
                last_seen: None,
                let_in: Vec::new(),
                relay: None,
                is_sandbox: true,
            },
        ]);
        machines.remote_only = true;
        assert!(machines.get(&remote_sb_id).unwrap().is_sandbox);
        assert_eq!(machines.starred().id, srv_id, "remote sandbox must not jump ahead of ordered servers");
    }
}
