//! Unit tests for preserving discarded sandbox RPC feedback across reconnects
//! and active daemon/connection diagnostics.

use super::*;
use crate::model::sandbox::SandboxNotice;

fn running_gen1() -> crate::model::sandbox::SandboxState {
    let mut s = super::super::sandbox::tests::running_state("1111111111111111");
    (s.generation, s.state_rev) = (Some(1), 1);
    s
}

fn cloned_ok(guest_path: &str) -> Result<crate::model::sandbox::SandboxCloned, String> {
    Ok(crate::model::sandbox::SandboxCloned { guest_path: guest_path.into(), method: "git".into() })
}

#[test]
fn discarded_mount_before_reconnect_survives_cleared_operation_baseline() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running_gen1();
    gen1.last_operation =
        Some(crate::model::sandbox::OperationOutcome { id: 1, kind: SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(gen1)));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut fresh = running_gen1();
    fresh.last_operation = None;
    w.on_sandbox(SandboxNotice::State(Box::new(fresh)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::MountTargetChanged),
        "discarded mount feedback must survive a reconnect snapshot with last_operation: None"
    );

    // Explicit dismissal while disconnected consumes the deferred copy so it never replays.
    let target2 = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj2".into(), target2);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(crate::model::sandbox::SandboxHit::DismissFeedback(rev, SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.feedback, None);
    assert_eq!(w.sandbox.pending_discarded_feedback, None);
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    let mut after = running_gen1();
    after.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(after)));
    assert_eq!(w.sandbox.feedback, None);
}

#[test]
fn discarded_mount_surfaces_after_transient_unavailable_and_daemon_problems_clear() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_gen1())));

    // Transient watch Unavailable error while canonicalizing must not swallow Discarded feedback.
    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj2".into(), target);
    w.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("daemon restarting".into())));
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut recovered = running_gen1();
    recovered.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(recovered)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    // Discarded arriving AFTER reconnect while a daemon problem is shown surfaces once it clears.
    let target2 = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj3".into(), target2);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    let mut with_problem = running_gen1();
    with_problem.state_rev = 3;
    with_problem.problems = vec!["mount check failed".into()];
    w.on_sandbox(SandboxNotice::State(Box::new(with_problem)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount check failed".into())));
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    let mut cleared = running_gen1();
    cleared.state_rev = 4;
    w.on_sandbox(SandboxNotice::State(Box::new(cleared)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
}

#[test]
fn discarded_mount_after_reconnect_surfaces_target_changed_feedback() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let gen1 = running_gen1();
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    assert_eq!(w.sandbox.pending_rpcs, 1);

    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.stale_pending_rpcs, 1);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut gen1_after = gen1;
    gen1_after.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1_after)));
    assert_eq!(w.sandbox.feedback, None);

    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.stale_pending_rpcs, 0);
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::MountTargetChanged),
        "user must be told to retry when mount request was discarded before dispatch"
    );
}

#[test]
fn discarded_mount_does_not_overwrite_new_failed_lifecycle_operation_on_reconnect() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_gen1())));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));

    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut failed_op = running_gen1();
    failed_op.state_rev = 2;
    failed_op.last_operation = Some(crate::model::sandbox::OperationOutcome {
        id: 2,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("base image verification failed".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(failed_op)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::Error("base image verification failed".into())),
        "pending discarded feedback must NOT overwrite a newly failed lifecycle operation"
    );
    assert_eq!(w.sandbox.pending_discarded_feedback, Some(SandboxFeedback::MountTargetChanged));
}

#[test]
fn new_operation_failure_matching_cleared_problem_text_is_preserved_and_blank_error_localizes() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut with_problem = running_gen1();
    with_problem.problems = vec!["disk full".into()];
    w.on_sandbox(SandboxNotice::State(Box::new(with_problem)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("disk full".into())));

    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    let mut same_text_fail = running_gen1();
    same_text_fail.state_rev = 2;
    same_text_fail.last_operation = Some(crate::model::sandbox::OperationOutcome {
        id: 2,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("disk full".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(same_text_fail)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::Error("disk full".into())),
        "clearing previous problem must not erase a newly failed operation with identical text"
    );

    let mut no_text_fail = running_gen1();
    no_text_fail.state_rev = 3;
    no_text_fail.last_operation =
        Some(crate::model::sandbox::OperationOutcome { id: 3, kind: SandboxOperation::Stop, ok: false, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(no_text_fail)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::OperationFailed),
        "failed operation without diagnostic text must use localized fallback variant"
    );
}

#[test]
fn failed_rpc_reconciles_buffered_operation_outcome_and_tracks_effective_network_diff() {
    use crate::model::sandbox::NetworkMode;
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut initial = running_gen1();
    initial.effective_network = Some(NetworkMode::Full);
    initial.config.network = NetworkMode::Offline;
    w.on_sandbox(SandboxNotice::State(Box::new(initial.clone())));
    assert_eq!(w.sandbox.effective_network, Some(NetworkMode::Full));
    assert!(w.sandbox.has_effective_network_note(), "effective_network != config.network must show note");

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    let mut buffered = initial;
    buffered.state_rev = 2;
    buffered.effective_network = Some(NetworkMode::Offline);
    buffered.last_operation =
        Some(crate::model::sandbox::OperationOutcome { id: 2, kind: SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(buffered.clone())));
    w.on_sandbox(SandboxNotice::Failed("mount refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount refused".into())));
    assert_eq!(w.sandbox.seen_operation_id, 2);
    assert!(!w.sandbox.has_effective_network_note(), "matching effective_network must hide note");

    let mut repeat = buffered;
    repeat.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(repeat)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::Error("mount refused".into())),
        "subsequent watch repeating buffered operation must not overwrite newer RPC error"
    );
}

#[test]
fn discarded_current_rpc_reconciles_buffered_watch_problem_and_operation_outcome() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_gen1())));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    let mut buffered = running_gen1();
    buffered.state_rev = 2;
    buffered.problems = vec!["disk image corrupt".into()];
    buffered.last_operation = Some(crate::model::sandbox::OperationOutcome {
        id: 2,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("vm start failed".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(buffered)));
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::InvalidFolderPath));
    assert_eq!(w.sandbox.seen_operation_id, 2);
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::Error("disk image corrupt".into())),
        "discarding a current RPC must reconcile buffered watch problems/outcomes"
    );
    assert_eq!(w.sandbox.pending_discarded_feedback, Some(SandboxFeedback::InvalidFolderPath));
}

#[test]
fn clone_disconnect_preserves_unknown_outcome_and_pending_rpc_refreshes_effective_network() {
    use crate::model::sandbox::NetworkMode;
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running_gen1();
    gen1.effective_network = Some(NetworkMode::Offline);
    gen1.config.network = NetworkMode::Offline;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));

    let clone_target = w.sandbox_clone_target().unwrap();
    w.submit_sandbox_clone_for("/tmp/repo".into(), clone_target);
    assert_eq!(w.sandbox.pending_rpcs, 1);

    let mut replaced = gen1.clone();
    replaced.state_rev = 2;
    replaced.effective_network = Some(NetworkMode::Full);
    w.on_sandbox(SandboxNotice::State(Box::new(replaced)));
    assert_eq!(
        w.sandbox.effective_network,
        Some(NetworkMode::Full),
        "live effective_network must update immediately even while a clone RPC is pending"
    );
    assert!(w.sandbox.has_effective_network_note());

    // Dispatched clone returns CloneOutcomeUnknown before Disconnected arrives.
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::CloneOutcomeUnknown));
    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));

    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut after = gen1;
    after.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(after)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::CloneOutcomeUnknown),
        "unknown clone outcome must survive disconnect and reconnect"
    );
}

#[test]
fn supervisor_unreachable_keeps_sandbox_only_blocked_and_stale_clone_reply_preserves_outcome() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.sandbox.visibility = crate::model::sandbox::HostVisibility::SandboxOnly;
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut unreach = running_gen1();
    unreach.verified_fingerprint.clear();
    for (rev, phase) in [
        (1, SandboxPhase::SupervisorUnreachable),
        (2, SandboxPhase::IdentityMismatch),
        (3, SandboxPhase::RecoveryRequired),
        (4, SandboxPhase::Error),
    ] {
        (unreach.phase, unreach.state_rev, unreach.effective_network) = (phase, rev, None);
        w.on_sandbox(SandboxNotice::State(Box::new(unreach.clone())));
        assert!(w.machines.sandbox_blocks_local_launch, "{phase:?} must keep SandboxOnly off host");
        assert!(w.machines.starred_now().is_err(), "{phase:?} must not fall back to host");
        assert!(w.sandbox.has_effective_network_note(), "{phase:?} with unknown network must warn");
    }

    let mut gen1 = running_gen1();
    gen1.state_rev = 5;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));
    let target = w.sandbox_clone_target().unwrap();
    let want_key = target.verified_key.clone();
    w.submit_sandbox_clone_for("/tmp/repo".into(), target);
    w.on_sandbox(SandboxNotice::Unavailable("watch hiccup".into()));
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(crate::model::sandbox::SandboxCloned {
            guest_path: "/home/yori/projects/repo".into(),
            method: "git".into(),
        }),
        Some(1),
        Some(want_key),
    ));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    gen1.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));
}

#[test]
fn deferred_stale_clone_success_retains_target_and_is_suppressed_on_replacement_vm() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running_gen1();
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));
    let target = w.sandbox_clone_target().unwrap();
    let want_key = target.verified_key.clone();
    w.submit_sandbox_clone_for("/tmp/repo".into(), target);
    w.on_sandbox(SandboxNotice::Disconnected);

    w.on_sandbox(SandboxNotice::Connected(2, 2));
    (gen1.state_rev, gen1.problems) = (2, vec!["temporary disk warning".into()]);
    w.on_sandbox(SandboxNotice::State(Box::new(gen1)));
    w.on_sandbox(SandboxNotice::Cloned(cloned_ok("/home/yori/projects/repo"), Some(1), Some(want_key.clone())));
    assert_eq!(w.sandbox.pending_clone_target, Some((Some(1), Some(want_key))));

    let mut gen2 = running_gen1();
    (gen2.state_rev, gen2.generation, gen2.verified_public_key, gen2.verified_fingerprint) =
        (3, Some(2), "yori-key-2".into(), "2222222222222222".into());
    w.on_sandbox(SandboxNotice::State(Box::new(gen2)));
    assert_eq!(w.sandbox.feedback, None, "deferred Cloned from gen 1 must not display on replacement gen 2");
}

#[test]
fn live_clone_defers_behind_temporary_problem_and_stale_rpc_refusal_survives_watch_hiccup() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running_gen1();
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));
    let target = w.sandbox_clone_target().unwrap();
    let want_key = target.verified_key.clone();
    w.submit_sandbox_clone_for("/tmp/repo".into(), target);
    let mut with_problem = gen1.clone();
    (with_problem.state_rev, with_problem.problems) = (2, vec!["temporary warning".into()]);
    w.on_sandbox(SandboxNotice::State(Box::new(with_problem)));
    w.on_sandbox(SandboxNotice::Cloned(cloned_ok("/home/yori/projects/repo"), Some(1), Some(want_key)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("temporary warning".into())));
    let mut cleared = gen1.clone();
    cleared.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(cleared)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));

    let mt = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/secret".into(), mt);
    w.on_sandbox(SandboxNotice::Unavailable("watch hiccup".into()));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut recon_prob = gen1.clone();
    (recon_prob.state_rev, recon_prob.problems) = (4, vec!["temporary probe warning".into()]);
    w.on_sandbox(SandboxNotice::State(Box::new(recon_prob)));
    w.on_sandbox(SandboxNotice::Failed("mount path not permitted".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("temporary probe warning".into())));
    gen1.state_rev = 5;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount path not permitted".into())));
}
