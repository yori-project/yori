//! Unit tests for sandbox feedback reconciliation and clone-target binding.

use super::*;

#[test]
fn stale_clone_failure_preserves_replacement_vm_diagnostics_and_superseded_ok_never_resurfaces() {
    let mut sb = SandboxModel { snapshot_received: true, generation: Some(2), ..Default::default() };
    let repl_err = SandboxFeedback::Error("replacement VM boot failed".into());
    sb.set_feedback(Some(repl_err.clone()), None);
    // Live clone refusal from replaced gen 1 must not erase gen 2's diagnostic.
    sb.record_live_clone_outcome(Err("gen 1 refused".into()), (Some(1), Some("k1".into())), false);
    assert_eq!(sb.feedback, Some(repl_err.clone()));

    // Same-target live clone refusal must defer behind an active daemon diagnostic,
    // stay bound to its originating target, and be dropped if the VM is replaced.
    sb.feedback_from_problem = true;
    sb.record_live_clone_outcome(Err("clone denied".into()), (Some(2), Some("k2".into())), true);
    assert_eq!(sb.feedback, Some(repl_err));
    assert_eq!(sb.pending_clone_feedback, Some(SandboxFeedback::Error("clone denied".into())));
    assert_eq!(sb.pending_clone_target, Some((Some(2), Some("k2".into()))));
    // Unrelated config/mount edit preserves deferred clone feedback; replacement VM drops it on apply.
    sb.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "broken".into(),
        expected_host_path: String::new(),
    });
    assert_eq!(sb.pending_clone_feedback, Some(SandboxFeedback::Error("clone denied".into())));
    (sb.pending_rpcs, sb.busy, sb.generation, sb.feedback_from_problem) = (0, false, Some(3), false);
    sb.set_feedback(Some(SandboxFeedback::Running), None);
    sb.apply_deferred_feedback();
    assert_eq!(sb.feedback, Some(SandboxFeedback::Running), "stale deferred clone error must not overwrite gen 3");

    // Stale clone A success after reconnect while clone B is pending must not defer CloneOutcomeUnknown.
    sb.set_feedback(None, None);
    sb.pending_rpcs = 1;
    sb.pending_rpc_kinds.push_back(PendingRpcKind::Clone);
    let ok_a = Ok(SandboxCloned { guest_path: "/home/yori/projects/a".into(), method: "git".into() });
    sb.record_stale_clone_outcome(ok_a, (Some(1), Some("k1".into())), false);
    assert_eq!(sb.pending_clone_feedback, None);

    // Even if a prior CloneOutcomeUnknown was already deferred before retry B, B's live success clears it.
    sb.pending_rpcs = 0;
    sb.pending_rpc_kinds.clear();
    sb.pending_clone_feedback = Some(SandboxFeedback::CloneOutcomeUnknown);
    sb.record_live_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/b".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        true,
    );
    assert_eq!(sb.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/b".into() }));
    assert_eq!(sb.pending_clone_feedback, None);
}

#[test]
fn stale_clone_failure_while_reconnecting_waits_for_snapshot_and_drops_on_replacement_vm() {
    let mut sb = SandboxModel { supported: true, snapshot_received: false, ..Default::default() };
    sb.set_feedback(Some(SandboxFeedback::Reconnecting), None);
    // Targeted clone error arrives after Disconnected, before the replacement VM's first snapshot.
    sb.record_stale_clone_outcome(Err("old vm clone failed".into()), (Some(1), Some("k1".into())), false);
    assert_eq!(sb.feedback, Some(SandboxFeedback::Reconnecting), "must stay deferred until target can be verified");
    assert_eq!(sb.pending_clone_feedback, Some(SandboxFeedback::Error("old vm clone failed".into())));

    // Reconnecting to a healthy replacement VM (gen 2, k2) drops the stale gen-1 failure.
    sb.snapshot_received = true;
    sb.phase = super::super::SandboxPhase::Running;
    sb.generation = Some(2);
    sb.last_authoritative = Some(super::super::SandboxState {
        generation: Some(2),
        verified_public_key: "k2".into(),
        phase: super::super::SandboxPhase::Running,
        ..Default::default()
    });
    sb.set_feedback(None, None);
    sb.apply_deferred_feedback();
    assert_eq!(sb.feedback, None, "replacement VM must not display stale gen-1 clone failure");

    // Reconnecting to the SAME VM (gen 2, k2) DOES display its deferred failure.
    sb.snapshot_received = false;
    sb.set_feedback(Some(SandboxFeedback::Reconnecting), None);
    sb.record_stale_clone_outcome(Err("gen 2 clone failed".into()), (Some(2), Some("k2".into())), false);
    assert_eq!(sb.feedback, Some(SandboxFeedback::Reconnecting));
    sb.snapshot_received = true;
    sb.set_feedback(None, None);
    sb.apply_deferred_feedback();
    assert_eq!(sb.feedback, Some(SandboxFeedback::Error("gen 2 clone failed".into())));
}

#[test]
fn unrelated_rpc_failure_behind_problem_preserves_deferred_clone_outcome() {
    let mut sb = SandboxModel {
        snapshot_received: true,
        phase: super::super::SandboxPhase::Running,
        generation: Some(2),
        last_authoritative: Some(super::super::SandboxState {
            generation: Some(2),
            verified_public_key: "k2".into(),
            phase: super::super::SandboxPhase::Running,
            ..Default::default()
        }),
        ..Default::default()
    };
    sb.set_problem_feedback("mount path invalid".into());
    // Clone succeeds while mount problem is active -> deferred in clone slot.
    sb.record_live_clone_success("/home/yori/projects/app".into(), (Some(2), Some("k2".into())));
    // User tries to remove the broken mount and that RPC fails while a buffered problem stays active.
    sb.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "broken".into(),
        expected_host_path: String::new(),
    });
    (sb.pending_rpcs, sb.busy) = (0, false);
    sb.record_live_rpc_failure(
        "remove mount refused".into(),
        true,
        Some(ConfigMutationScope::RemoveMount("broken".into())),
    );
    assert_eq!(
        sb.pending_scoped_refusals,
        vec![(
            ConfigMutationScope::RemoveMount("broken".into()),
            SandboxFeedback::Error("remove mount refused".into())
        )]
    );
    assert_eq!(
        sb.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() }),
        "unrelated RPC refusal must not overwrite deferred clone success"
    );

    // When the daemon problem clears, the removal error surfaces while keeping the clone notice intact.
    sb.set_feedback(None, None);
    sb.apply_deferred_feedback();
    assert_eq!(sb.feedback, Some(SandboxFeedback::Error("remove mount refused".into())));
    assert_eq!(
        sb.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() })
    );

    // Retrying RemoveMount succeeds -> clears the removal error and reveals the deferred clone success.
    sb.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "broken".into(),
        expected_host_path: String::new(),
    });
    (sb.pending_rpcs, sb.busy) = (0, false);
    sb.pending_rpc_kinds.clear();
    sb.apply_deferred_feedback();
    assert_eq!(sb.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() }));
}

#[test]
fn rpc_refusal_preserves_active_problem_stale_clone_survives_config_edit_and_replaced_vm_hides_old_clone_err() {
    let mut sb = SandboxModel {
        supported: true,
        snapshot_received: true,
        phase: super::super::SandboxPhase::Running,
        generation: Some(2),
        last_authoritative: Some(super::super::SandboxState {
            generation: Some(2),
            verified_public_key: "k2".into(),
            phase: super::super::SandboxPhase::Running,
            ..Default::default()
        }),
        ..Default::default()
    };
    // 1. Active daemon problem is preserved when an RPC is refused without an intervening watch snapshot.
    sb.set_problem_feedback("mount missing".into());
    sb.record_live_rpc_failure("remove refused".into(), false, Some(ConfigMutationScope::RemoveMount("x".into())));
    assert_eq!(sb.feedback, Some(SandboxFeedback::Error("mount missing".into())));
    assert!(sb.feedback_from_problem);
    assert_eq!(
        sb.pending_scoped_refusals,
        vec![(ConfigMutationScope::RemoveMount("x".into()), SandboxFeedback::Error("remove refused".into()))]
    );

    // 2. Stale clone success/failure arriving while an unrelated config/mount edit is pending is deferred, not dropped.
    sb.set_feedback(None, None);
    sb.pending_scoped_refusals.clear();
    sb.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "old".into(),
        expected_host_path: String::new(),
    });
    let ok = Ok(SandboxCloned { guest_path: "/home/yori/projects/keep".into(), method: "git".into() });
    sb.record_stale_clone_outcome(ok, (Some(2), Some("k2".into())), true);
    assert_eq!(
        sb.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/keep".into() })
    );
    (sb.pending_rpcs, sb.busy) = (0, false);
    sb.pending_rpc_kinds.clear();
    sb.apply_deferred_feedback();
    assert_eq!(sb.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/keep".into() }));

    // 3. Live clone failure on a replaced VM reports CloneTargetChanged instead of old VM's raw error,
    // and same-target live clone failures retain target binding so replacement clears them.
    sb.set_feedback(None, None);
    sb.record_live_clone_outcome(Err("gen 1 failed".into()), (Some(1), Some("k1".into())), false);
    assert_eq!(sb.feedback, Some(SandboxFeedback::CloneTargetChanged));

    sb.set_feedback(None, None);
    sb.record_live_clone_outcome(Err("gen 2 failed".into()), (Some(2), Some("k2".into())), true);
    assert_eq!(sb.feedback, Some(SandboxFeedback::Error("gen 2 failed".into())));
    assert_eq!(sb.feedback_target, Some((Some(2), Some("k2".into()))));
}

fn running_state(
    rev: u64,
    gen_id: u64,
    key: &str,
    problems: Vec<String>,
    mounts: Vec<crate::model::sandbox::SandboxMount>,
) -> crate::model::sandbox::SandboxState {
    crate::model::sandbox::SandboxState {
        state_rev: rev,
        supported: true,
        phase: super::super::SandboxPhase::Running,
        generation: Some(gen_id),
        verified_public_key: key.into(),
        verified_fingerprint: "1111111111111111".into(),
        problems,
        config: crate::model::sandbox::SandboxConfig { mounts, ..Default::default() },
        ..Default::default()
    }
}

#[test]
fn add_mount_clearing_problem_preserves_restored_clone_notice_and_replacement_clears_targeted_clone_err() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(
        1,
        2,
        "k2",
        vec!["broken mount".into()],
        vec![],
    ))));
    w.sandbox.record_live_clone_success("/home/yori/projects/app".into(), (Some(2), Some("k2".into())));
    let m = crate::model::sandbox::SandboxMount { host_path: "/tmp/proj".into(), guest_name: "proj".into() };
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::AddMount {
        host_path: std::path::PathBuf::from("/tmp/proj"),
        expected_generation: Some(2),
    });
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Mounted {
        state: Box::new(running_state(2, 2, "k2", vec![], vec![m])),
        host_path: std::path::PathBuf::from("/tmp/proj"),
    });
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() }));

    w.sandbox
        .set_feedback(Some(SandboxFeedback::Error("gen 2 clone failed".into())), Some((Some(2), Some("k2".into()))));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(3, 3, "k3", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, None, "replacement VM must clear prior VM's targeted clone failure");
}

#[test]
fn stale_clone_mismatch_discards_success_and_deferred_refusal_survives_unrelated_config_edit() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(1, 3, "k3", vec![], vec![]))));

    // Stale disconnected CloneOutcomeUnknown is suppressed when a newer clone or lifecycle RPC is pending.
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(3),
        expected_verified_key: Some("k3".into()),
    });
    w.sandbox.record_disconnected_feedback(Some(SandboxFeedback::CloneOutcomeUnknown), false);
    assert_eq!(w.sandbox.feedback, None);
    assert_eq!(w.sandbox.pending_clone_feedback, None);

    // Verified target mismatch on stale clone Ok after reconnect discards old success.
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();
    w.sandbox.set_feedback(Some(SandboxFeedback::DiskReset), None);
    w.sandbox.record_stale_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/old".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        false,
    );
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::DiskReset));
    assert_eq!(w.sandbox.pending_clone_feedback, None);

    // Deferred RPC refusal behind an active daemon problem survives an unrelated mount/config edit,
    // but retrying the SAME mutation supersedes its obsolete refusal.
    w.sandbox.set_problem_feedback("missing mount".into());
    let net_scope =
        ConfigMutationScope::Patch(super::super::patch_field_mask(&crate::model::sandbox::SandboxConfigPatch {
            network: Some(super::super::NetworkMode::Offline),
            ..Default::default()
        }));
    w.sandbox.record_live_rpc_failure("network change refused".into(), false, Some(net_scope.clone()));
    // Unrelated Rosetta patch must NOT clear the deferred network refusal.
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::PatchConfig(
        crate::model::sandbox::SandboxConfigPatch { rosetta: Some(false), ..Default::default() },
    ));
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![(net_scope.clone(), SandboxFeedback::Error("network change refused".into()))]
    );
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "broken".into(),
        expected_host_path: String::new(),
    });
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![(net_scope, SandboxFeedback::Error("network change refused".into()))]
    );
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(2, 3, "k3", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network change refused".into())));
}

#[test]
fn same_mutation_retry_clears_refusal_stale_rpc_survives_config_edit_and_clone_disconnect_binds_vm() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(
        1,
        2,
        "k2",
        vec!["broken".into()],
        vec![],
    ))));

    // 1. Retrying the SAME RemoveMount clears its obsolete deferred refusal when it succeeds.
    w.sandbox.record_live_rpc_failure(
        "remove failed".into(),
        false,
        Some(ConfigMutationScope::RemoveMount("broken".into())),
    );
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "broken".into(),
        expected_host_path: String::new(),
    });
    assert!(w.sandbox.pending_scoped_refusals.is_empty());

    // 2. Stale RPC refusal arriving while an unrelated config edit is pending is deferred with scope, not dropped.
    w.sandbox
        .record_stale_rpc_failure("old mount refused".into(), Some(ConfigMutationScope::RemoveMount("old".into())));
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![(ConfigMutationScope::RemoveMount("old".into()), SandboxFeedback::Error("old mount refused".into()))]
    );
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("old mount refused".into())));
}

#[test]
fn clone_disconnect_and_stale_ok_survive_authenticating_and_drop_on_replacement() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));

    // Disconnected clone warning bound to gen 2 survives an Authenticating snapshot and drops only on gen 3.
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(2),
        expected_verified_key: Some("k2".into()),
    });
    w.on_sandbox(crate::model::sandbox::SandboxNotice::CloneDisconnected(Some(2), Some("k2".into())));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(2, 2));
    let mut authing = running_state(2, 2, "", vec![], vec![]);
    authing.phase = super::super::SandboxPhase::Authenticating;
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(authing)));
    assert_eq!(w.sandbox.pending_clone_feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(3, 3, "k3", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, None, "replacement VM must not display old VM CloneOutcomeUnknown");
    assert_eq!(w.sandbox.pending_clone_feedback, None);

    // Stale clone Ok before reconnect snapshot binds target and is dropped if replacement VM gen 4 reconnects.
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Disconnected);
    w.sandbox.record_stale_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/g3".into(), method: "git".into() }),
        (Some(3), Some("k3".into())),
        false,
    );
    assert_eq!(w.sandbox.pending_clone_target, Some((Some(3), Some("k3".into()))));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(3, 3));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(4, 4, "k4", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, None, "replacement VM gen 4 must drop stale gen 3 CloneOutcomeUnknown");

    // Superseded stale CloneTargetChanged discard is ignored when a newer clone is queued.
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo2"),
        expected_generation: Some(4),
        expected_verified_key: Some("k4".into()),
    });
    w.sandbox.record_discarded_feedback(SandboxFeedback::CloneTargetChanged, false);
    assert_eq!(w.sandbox.pending_discarded_feedback, None);
    assert_eq!(w.sandbox.pending_clone_feedback, None);
}

#[test]
fn stale_refusal_suppressed_by_pending_retry_and_stale_clone_deferred_while_authenticating() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));

    // 1. Retrying the same network patch suppresses a late stale refusal from the pre-reconnect attempt.
    let net_patch = crate::model::sandbox::SandboxConfigPatch {
        network: Some(super::super::NetworkMode::Offline),
        ..Default::default()
    };
    let net_scope = ConfigMutationScope::Patch(super::super::patch_field_mask(&net_patch));
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::PatchConfig(net_patch));
    w.sandbox.record_stale_rpc_failure("old network refused".into(), Some(net_scope));
    assert!(w.sandbox.pending_scoped_refusals.is_empty(), "overlapping pending retry must suppress stale refusal");
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();

    // 2. Stale clone Ok AND Err arriving during Authenticating defer until the same VM verifies.
    let mut authing = running_state(2, 2, "", vec![], vec![]);
    authing.phase = super::super::SandboxPhase::Authenticating;
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(authing.clone())));
    w.sandbox.record_stale_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/same".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        false,
    );
    assert_eq!(w.sandbox.feedback, None, "must stay deferred while Authenticating");
    assert_eq!(
        w.sandbox.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/same".into() })
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(3, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/same".into() }));

    w.sandbox.set_feedback(None, None);
    let mut authing2 = running_state(4, 2, "", vec![], vec![]);
    authing2.phase = super::super::SandboxPhase::Authenticating;
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(authing2)));
    w.sandbox.record_stale_clone_outcome(Err("disk full".into()), (Some(2), Some("k2".into())), false);
    assert_eq!(w.sandbox.feedback, None, "stale clone error must stay deferred while Authenticating");
    assert_eq!(w.sandbox.pending_clone_feedback, Some(SandboxFeedback::Error("disk full".into())));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(5, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("disk full".into())));
}

#[test]
fn live_clone_defers_while_authenticating_stale_mount_refusal_survives_running_and_picker_preserves_deferred_err() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));

    // 1. Live clone Ok and Err arriving during Authenticating defer and display once the same VM verifies.
    let mut authing = running_state(2, 2, "", vec![], vec![]);
    authing.phase = super::super::SandboxPhase::Authenticating;
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(authing)));
    w.sandbox.record_live_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/live".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        false,
    );
    assert_eq!(w.sandbox.feedback, None);
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(3, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/live".into() }));

    w.sandbox.set_feedback(None, None);
    let mut authing2 = running_state(4, 2, "", vec![], vec![]);
    authing2.phase = super::super::SandboxPhase::Authenticating;
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(authing2)));
    w.sandbox.record_live_clone_outcome(Err("clone refused".into()), (Some(2), Some("k2".into())), false);
    assert_eq!(w.sandbox.feedback, None, "must not misreport CloneTargetChanged while Authenticating");
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(5, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("clone refused".into())));

    // 2. Stale mount refusal is preserved even after an unrelated Start succeeded (feedback = Running).
    w.sandbox.set_feedback(Some(SandboxFeedback::Running), None);
    w.sandbox.record_stale_rpc_failure("mount denied".into(), Some(ConfigMutationScope::AddMount("/tmp/x".into())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount denied".into())));
}

#[test]
fn picker_notice_and_unrelated_config_edit_preserve_deferred_rpc_refusals() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));

    // 1. Stale picker notice behind an active daemon problem must not erase an existing deferred RPC error or scope.
    w.sandbox.set_problem_feedback("daemon problem".into());
    let scope = ConfigMutationScope::RemoveMount("broken".into());
    w.sandbox.record_live_rpc_failure("remove refused".into(), false, Some(scope.clone()));
    w.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
    assert_eq!(w.sandbox.pending_scoped_refusals, vec![(scope, SandboxFeedback::Error("remove refused".into()))]);
    assert_eq!(w.sandbox.pending_discarded_feedback, None);

    // 2. Deferred RPC refusal behind a failed lifecycle operation survives an unrelated config edit.
    w.sandbox.set_feedback(None, None);
    w.sandbox.pending_scoped_refusals.clear();
    assert!(w.sandbox.apply_operation_outcome(OperationOutcome {
        id: 9,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("start failed".into()),
    }));
    w.sandbox.record_live_rpc_failure(
        "add mount refused".into(),
        false,
        Some(ConfigMutationScope::AddMount("/tmp/proj".into())),
    );
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::PatchConfig(
        crate::model::sandbox::SandboxConfigPatch {
            network: Some(super::super::NetworkMode::Offline),
            ..Default::default()
        },
    ));
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![(ConfigMutationScope::AddMount("/tmp/proj".into()), SandboxFeedback::Error("add mount refused".into()))]
    );
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();
    w.sandbox.apply_deferred_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("add mount refused".into())));
}

#[test]
fn clone_preserves_deferred_config_refusal_and_failed_buffered_rpc_preserves_deferred_clone() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(
        1,
        2,
        "k2",
        vec!["broken mount".into()],
        vec![],
    ))));

    // 1. Starting a clone behind a daemon problem preserves an existing deferred scoped config refusal.
    let net_scope =
        ConfigMutationScope::Patch(super::super::patch_field_mask(&crate::model::sandbox::SandboxConfigPatch {
            network: Some(super::super::NetworkMode::Offline),
            ..Default::default()
        }));
    w.sandbox.record_live_rpc_failure("network refused".into(), false, Some(net_scope.clone()));
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(2),
        expected_verified_key: Some("k2".into()),
    });
    assert_eq!(w.sandbox.pending_scoped_refusals, vec![(net_scope, SandboxFeedback::Error("network refused".into()))]);
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();
    w.sandbox.pending_scoped_refusals.clear();

    // 2. When a config RPC fails after a buffered watch snapshot clears a problem, a deferred clone result is kept.
    w.sandbox.record_live_clone_success("/home/yori/projects/kept".into(), (Some(2), Some("k2".into())));
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::RemoveMount {
        guest_name: "broken".into(),
        expected_host_path: String::new(),
    });
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Failed("remove mount refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("remove mount refused".into())));
    assert_eq!(
        w.sandbox.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/kept".into() })
    );
}

#[test]
fn failed_clone_preserves_restored_deferred_config_refusal_from_buffered_snapshot() {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Connected(1, 1));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(
        1,
        2,
        "k2",
        vec!["broken mount".into()],
        vec![],
    ))));
    let net_scope =
        ConfigMutationScope::Patch(super::super::patch_field_mask(&crate::model::sandbox::SandboxConfigPatch {
            network: Some(super::super::NetworkMode::Offline),
            ..Default::default()
        }));
    w.sandbox.record_live_rpc_failure("network refused".into(), false, Some(net_scope));
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(2),
        expected_verified_key: Some("k2".into()),
    });
    w.on_sandbox(crate::model::sandbox::SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    w.on_sandbox(crate::model::sandbox::SandboxNotice::Cloned(
        Err("clone disk full".into()),
        Some(2),
        Some("k2".into()),
    ));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network refused".into())));
    assert_eq!(w.sandbox.pending_clone_feedback, Some(SandboxFeedback::Error("clone disk full".into())));
}

#[test]
fn consecutive_unrelated_edit_failures_behind_problem_are_preserved_independently_by_scope() {
    use crate::model::sandbox::{SandboxConfigPatch, SandboxEffect, SandboxNotice};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec!["broken mount".into()], vec![]))));
    let net_patch = SandboxConfigPatch { network: Some(super::super::NetworkMode::Offline), ..Default::default() };
    let rosetta_patch = SandboxConfigPatch { rosetta: Some(false), ..Default::default() };
    let net_scope = ConfigMutationScope::Patch(super::super::patch_field_mask(&net_patch));
    let rosetta_scope = ConfigMutationScope::Patch(super::super::patch_field_mask(&rosetta_patch));

    // 1. Both Network and Rosetta fail behind the active daemon problem; neither overwrites the other.
    w.sandbox.record_live_rpc_failure("network refused".into(), false, Some(net_scope.clone()));
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(rosetta_patch.clone()));
    w.on_sandbox(SandboxNotice::Failed("rosetta refused".into()));
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![
            (net_scope.clone(), SandboxFeedback::Error("network refused".into())),
            (rosetta_scope.clone(), SandboxFeedback::Error("rosetta refused".into())),
        ]
    );

    // 2. Retrying Rosetta supersedes ONLY Rosetta while keeping Network intact.
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(rosetta_patch));
    assert_eq!(w.sandbox.pending_scoped_refusals, vec![(net_scope, SandboxFeedback::Error("network refused".into()))]);
    w.on_sandbox(SandboxNotice::Failed("rosetta refused again".into()));

    // 3. Clearing the problem surfaces Network first and leaves Rosetta queued until next settlement.
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network refused".into())));
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![(rosetta_scope, SandboxFeedback::Error("rosetta refused again".into()))]
    );
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(net_patch));
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(running_state(3, 2, "k2", vec![], vec![])))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("rosetta refused again".into())));
    assert!(w.sandbox.pending_scoped_refusals.is_empty());
}

#[test]
fn buffered_clear_lifecycle_queue_and_picker_notices_preserve_deferred_outcomes() {
    use crate::model::sandbox::{SandboxConfigPatch, SandboxEffect, SandboxNotice};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec!["broken mount".into()], vec![]))));
    let net_patch = SandboxConfigPatch { network: Some(super::super::NetworkMode::Offline), ..Default::default() };
    let rosetta_patch = SandboxConfigPatch { rosetta: Some(false), ..Default::default() };
    let net_scope = ConfigMutationScope::Patch(super::super::patch_field_mask(&net_patch));

    // 1. Stale CloneTargetChanged picker notice must not overwrite deferred Cloned / CloneOutcomeUnknown.
    w.sandbox.record_live_clone_success("/home/yori/projects/app".into(), (Some(2), Some("k2".into())));
    w.sandbox.record_client_notice(SandboxFeedback::CloneTargetChanged);
    assert_eq!(
        w.sandbox.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() })
    );
    assert_eq!(w.sandbox.pending_clone_target, Some((Some(2), Some("k2".into()))));
    (w.sandbox.pending_clone_feedback, w.sandbox.pending_clone_target) =
        (Some(SandboxFeedback::CloneOutcomeUnknown), Some((Some(2), Some("k2".into()))));
    w.sandbox.record_client_notice(SandboxFeedback::CloneTargetChanged);
    assert_eq!(w.sandbox.pending_clone_feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
    assert_eq!(w.sandbox.pending_clone_target, Some((Some(2), Some("k2".into()))));

    // 2. Queuing a lifecycle action (Restart) retains unrelated deferred scoped config refusals.
    w.sandbox.record_live_rpc_failure("network refused".into(), false, Some(net_scope.clone()));
    w.sandbox.prepare_queued_effect(&SandboxEffect::Action(SandboxOperation::Restart));
    assert_eq!(
        w.sandbox.pending_scoped_refusals,
        vec![(net_scope.clone(), SandboxFeedback::Error("network refused".into()))]
    );
    (w.sandbox.pending_rpcs, w.sandbox.busy) = (0, false);
    w.sandbox.pending_rpc_kinds.clear();

    // 3. When a buffered snapshot clears the problem before an unrelated Rosetta RPC fails,
    //    the deferred Network refusal stays preserved instead of being overwritten.
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(rosetta_patch));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    w.on_sandbox(SandboxNotice::Failed("rosetta refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("rosetta refused".into())));
    assert_eq!(w.sandbox.pending_scoped_refusals, vec![(net_scope, SandboxFeedback::Error("network refused".into()))]);
}

#[test]
fn unscoped_lifecycle_refusal_survives_buffered_clear_and_inline_agent_button_binds_sandbox_target() {
    use crate::model::quick_actions::{Placed, Surface};
    use crate::model::sandbox::{HostVisibility, SandboxConfigPatch, SandboxEffect, SandboxNotice, SandboxPhase};
    use crate::model::workspace::quick_actions::PressedAt;
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut running = running_state(1, 2, "k2", vec!["broken mount".into()], vec![]);
    running.config.enabled = true;
    w.on_sandbox(SandboxNotice::State(Box::new(running.clone())));

    // 1. Unscoped lifecycle refusal behind a daemon problem survives an unrelated config failure
    //    when a buffered snapshot clears the daemon problem.
    w.sandbox.record_live_rpc_failure("restart refused".into(), false, None);
    let rosetta_patch = SandboxConfigPatch { rosetta: Some(false), ..Default::default() };
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(rosetta_patch));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    w.on_sandbox(SandboxNotice::Failed("rosetta refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("rosetta refused".into())));
    assert_eq!(w.sandbox.pending_discarded_feedback, Some(SandboxFeedback::Error("restart refused".into())));

    // 2. Inline favourite-agent button rendered for a running sandbox refuses stale clicks if
    //    the sandbox stops before the click lands, rather than launching on the host Mac.
    let sb_id = crate::model::machines::MachineId::new("1111111111111111");
    w.on_machines(vec![yori_client::Machine {
        name: "Mac Sandbox".into(),
        fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
        addresses: vec!["127.0.0.1:41234".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: true,
    }]);
    let cfg = format!("[surfaces]\ntop_bar = [\"{}\"]\n", Placed::FavouriteAgent.word());
    let parsed = crate::model::quick_actions::parse(&cfg, &crate::model::quick_actions::Surfaces::default()).unwrap();
    w.quick_actions.file.surfaces = parsed.surfaces;
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    running.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    let btn = w
        .quick_buttons(Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::FavouriteAgent)
        .expect("favourite agent button on top bar");
    assert_eq!(
        btn.target,
        crate::model::workspace::quick_actions::QuickTarget::Launch {
            machine: sb_id,
            pane: None,
            session: None,
            folder: None,
        }
    );

    let mut stopped = running_state(4, 2, "", vec![], vec![]);
    (stopped.phase, stopped.config.enabled, stopped.verified_fingerprint) = (SandboxPhase::Off, false, String::new());
    w.on_sandbox(SandboxNotice::State(Box::new(stopped)));
    let err = w.run_quick_action_for(&btn.placed, &PressedAt::TopBar, Some(&btn.target)).unwrap_err();
    assert!(err.contains("target changed"), "unexpected error: {err}");
}

#[test]
fn unresolved_quick_action_target_and_jump_routing_invalidate_stale_triggers() {
    use crate::model::quick_actions::{Placed, QuickActions, Surfaces, parse};
    use crate::model::sandbox::{HostVisibility, SandboxNotice, SandboxPhase};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    let toml = format!(
        "[surfaces]\ntop_bar = [\"{}\"]\n[[action]]\nid = \"fav\"\nlabel = \"Fav\"\nkind = \"agent\"\nagent = \"favourite\"\n",
        Placed::FavouriteAgent.word()
    );
    let parsed = parse(&toml, &Surfaces::default()).unwrap();
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };

    // 1. Unresolved button drawn while SandboxOnly awaits snapshot refuses stale click after Off arrives.
    (w.sandbox.supported, w.sandbox.visibility, w.sandbox.snapshot_received, w.machines.sandbox_blocks_local_launch) =
        (true, HostVisibility::SandboxOnly, false, true);
    let unresolved = w
        .quick_buttons(crate::model::quick_actions::Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::FavouriteAgent)
        .unwrap();
    assert_eq!(unresolved.target, QuickTarget::Unresolved);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut off = running_state(1, 2, "", vec![], vec![]);
    (off.phase, off.config.enabled, off.verified_fingerprint) = (SandboxPhase::Off, false, String::new());
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    let err = w.run_quick_action_for(&unresolved.placed, &PressedAt::TopBar, Some(&unresolved.target)).unwrap_err();
    assert!(err.contains("target changed"), "unresolved target must reject later host launch: {err}");

    // 2. Jump selection for a quick action clears when sandbox routing switches from SandboxOnly to Both.
    w.on_machines(vec![yori_client::Machine {
        name: "Mac Sandbox".into(),
        fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
        addresses: vec!["127.0.0.1:41234".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: true,
    }]);
    let mut running = running_state(2, 2, "k2", vec![], vec![]);
    running.config.enabled = true;
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    let mut jump = crate::model::jump::Jump::new(w.jump_items(), &w.recent, &w.languages);
    jump.type_text("Fav", &w.recent);
    w.win_mut().jump = Some(jump);
    assert!(matches!(
        w.win().jump.as_ref().and_then(|j| j.selected_item()).map(|i| &i.target),
        Some(crate::model::jump::Target::QuickAction { id, .. }) if id == "fav"
    ));
    w.press_sandbox(crate::model::sandbox::SandboxHit::Visibility(HostVisibility::Both));
    assert!(
        w.win().jump.as_ref().and_then(|j| j.selected_item()).is_none(),
        "routing change must clear Jump selection"
    );
}

#[test]
fn displayed_clone_outcome_survives_temporary_authenticating_phase() {
    use crate::model::sandbox::{SandboxNotice, SandboxPhase};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    w.sandbox.set_feedback(
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() }),
        Some((Some(2), Some("k2".into()))),
    );
    let mut authing = running_state(2, 2, "", vec![], vec![]);
    authing.phase = SandboxPhase::Authenticating;
    w.on_sandbox(SandboxNotice::State(Box::new(authing)));
    assert_eq!(w.sandbox.feedback, None);
    assert_eq!(
        w.sandbox.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() })
    );
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() }));

    // Displayed clone outcome followed by a temporary daemon problem is stashed and restored when problem clears.
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(4, 2, "k2", vec!["temp problem".into()], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("temp problem".into())));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(5, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/app".into() }));

    // Stale RPC failure before reconnect snapshot is deferred cleanly and NOT replayed after an unrelated edit.
    w.sandbox.set_feedback(None, None);
    w.on_sandbox(SandboxNotice::Disconnected);
    let net_scope =
        ConfigMutationScope::Patch(super::super::patch_field_mask(&crate::model::sandbox::SandboxConfigPatch {
            network: Some(super::super::NetworkMode::Offline),
            ..Default::default()
        }));
    w.sandbox.record_stale_rpc_failure("old network refused".into(), Some(net_scope));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(6, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("old network refused".into())));
    assert!(w.sandbox.pending_scoped_refusals.is_empty(), "displayed stale refusal must not stay duplicated in queue");
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::PatchConfig(
        crate::model::sandbox::SandboxConfigPatch { rosetta: Some(false), ..Default::default() },
    ));
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(running_state(7, 2, "k2", vec![], vec![])))));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::Error("old network refused".into())),
        "unrelated successful edit preserves unaddressed scoped refusal"
    );
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::PatchConfig(
        crate::model::sandbox::SandboxConfigPatch {
            network: Some(super::super::NetworkMode::Offline),
            ..Default::default()
        },
    ));
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(running_state(8, 2, "k2", vec![], vec![])))));
    assert_eq!(w.sandbox.feedback, None, "matching retry clears the scoped refusal");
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

#[test]
fn displayed_clone_outcome_survives_second_transient_disconnect_for_same_vm() {
    use crate::model::sandbox::SandboxNotice;
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&crate::model::sandbox::SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/app"),
        expected_generation: Some(2),
        expected_verified_key: Some("k2".into()),
    });
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(2), Some("k2".into())));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // A second transient disconnect must preserve the displayed warning for the same VM.
    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // If a replacement VM connects after a subsequent disconnect, the warning is dropped.
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(4, 4));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(4, 3, "k3", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, None);
}

#[test]
fn jump_snippet_selection_clears_when_sandbox_routing_changes() {
    use crate::model::sandbox::{HostVisibility, SandboxHit, SandboxNotice};
    use crate::model::snippets::{Snippet, SnippetTarget, Targeting};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.on_machines(vec![yori_client::Machine {
        name: "Mac Sandbox".into(),
        fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
        addresses: vec!["127.0.0.1:41234".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: true,
    }]);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut running = running_state(1, 2, "k2", vec![], vec![]);
    running.config.enabled = true;
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    w.snippets.list.push(Snippet {
        handle: "build".into(),
        name: "Build".into(),
        command: "cargo test".into(),
        targeting: Targeting::new(None, SnippetTarget::Shell, true),
    });
    let mut jump = crate::model::jump::Jump::new(w.jump_items(), &w.recent, &w.languages);
    jump.type_text("Build", &w.recent);
    w.win_mut().jump = Some(jump);
    assert!(matches!(
        w.win().jump.as_ref().and_then(|j| j.selected_item()).map(|i| &i.target),
        Some(crate::model::jump::Target::Snippet { id, target_key })
            if id == "build" && target_key.ends_with(":1111111111111111")
    ));
    w.press_sandbox(SandboxHit::Visibility(HostVisibility::Both));
    assert!(
        w.win().jump.as_ref().and_then(|j| j.selected_item()).is_none(),
        "ordinary snippet selection must clear when destination changes from sandbox to host"
    );
}

#[test]
fn displayed_config_refusal_survives_reconnect_until_matching_retry() {
    use crate::model::sandbox::{NetworkMode, SandboxConfigPatch, SandboxEffect, SandboxNotice};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        network: Some(NetworkMode::Offline),
        ..Default::default()
    }));
    w.on_sandbox(SandboxNotice::Failed("network refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network refused".into())));

    // Transient disconnect before user retries must preserve the refusal and restore it on reconnect.
    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network refused".into())));

    // Second disconnect + matching retry supersedes the stashed refusal.
    w.on_sandbox(SandboxNotice::Disconnected);
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        network: Some(NetworkMode::Full),
        ..Default::default()
    }));
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, None);
}

#[test]
fn stale_rpc_refusal_shown_after_snapshot_keeps_scope_across_second_reconnect() {
    use crate::model::sandbox::{NetworkMode, SandboxConfigPatch, SandboxEffect, SandboxNotice};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    let net_scope = ConfigMutationScope::Patch(super::super::patch_field_mask(&SandboxConfigPatch {
        network: Some(NetworkMode::Offline),
        ..Default::default()
    }));
    // Stale refusal arrives AFTER reconnect snapshot (immediate-display path).
    w.sandbox.record_stale_rpc_failure("stale network refused".into(), Some(net_scope));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stale network refused".into())));

    // A second transient disconnect must preserve the refusal and restore it on reconnect.
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stale network refused".into())));

    // A matching retry across a disconnect supersedes it cleanly.
    w.on_sandbox(SandboxNotice::Disconnected);
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        network: Some(NetworkMode::Full),
        ..Default::default()
    }));
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, None);
}

#[test]
fn jump_dispatch_revalidates_target_key_and_recency_ignores_destination() {
    use crate::model::jump::Target as JumpTarget;
    use crate::model::snippets::{Snippet, SnippetTarget, Targeting};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.snippets.list.push(Snippet {
        handle: "build".into(),
        name: "Build".into(),
        command: "cargo test".into(),
        targeting: Targeting::new(None, SnippetTarget::Shell, true),
    });
    // Captured target_key for sandbox is refused once destination points elsewhere.
    assert!(w.check_snippet_jump_target("build", "shell:1111111111111111").is_err());
    let current_key = w
        .jump_items()
        .into_iter()
        .find_map(|i| match i.target {
            JumpTarget::Snippet { id, target_key } if id == "build" => Some(target_key),
            _ => None,
        })
        .unwrap();
    assert!(w.check_snippet_jump_target("build", &current_key).is_ok());

    // Recency deduplicates and ranks by handle regardless of target_key.
    let s1 = JumpTarget::Snippet { id: "build".into(), target_key: "pane:1".into() };
    let s2 = JumpTarget::Snippet { id: "build".into(), target_key: "pane:2".into() };
    w.used(s1);
    w.used(s2.clone());
    assert_eq!(w.recent.len(), 1, "reusing same snippet on another pane must not duplicate history");
    assert!(s2.same_for_recency(&JumpTarget::Snippet { id: "build".into(), target_key: "shell:local".into() }));
}

#[test]
fn folder_picker_hit_targets_change_on_vm_replacement_and_new_terminal_honors_resolved_machine() {
    use crate::model::machines::MachineId;
    use crate::model::quick_actions::Placed;
    use crate::model::sandbox::{SandboxHit, SandboxNotice};
    use crate::model::workspace::Effect;
    use crate::model::workspace::quick_actions::PressedAt;
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    let drawn_mount = w.sandbox_mount_target().unwrap();
    let drawn_clone = w.sandbox_clone_target().unwrap();
    assert_eq!(SandboxHit::PickMount(drawn_mount), SandboxHit::PickMount(drawn_mount));
    assert_eq!(SandboxHit::PickClone(drawn_clone.clone()), SandboxHit::PickClone(drawn_clone.clone()));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 3, "k3", vec![], vec![]))));
    assert_ne!(w.sandbox_mount_target(), Some(drawn_mount));
    assert_ne!(w.sandbox_clone_target(), Some(drawn_clone));

    // Builtin::NewTerminal opened from a NewTabMenu bound to a specific machine honors that machine.
    let srv_id = MachineId::new("1111111111111111");
    w.on_machines(vec![yori_client::Machine {
        name: "prod".into(),
        fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
        addresses: vec!["10.0.0.2:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: false,
    }]);
    let srv = w.machines.get_mut(&srv_id).unwrap();
    srv.listed = true;
    srv.reach = crate::model::machines::Reach::Online {
        rtt: std::time::Duration::from_millis(5),
        path: yori_client::Path::Direct { at: "10.0.0.2:4710".parse().unwrap(), lan: true },
    };
    w.machines.set_star(&srv_id);
    w.effects.clear();
    w.run_quick_action(
        &Placed::Builtin(crate::model::quick_actions::Builtin::NewTerminal),
        &PressedAt::NewTabMenu(srv_id.clone()),
    )
    .unwrap();
    assert!(
        w.effects.iter().any(|e| matches!(e, Effect::Start { machine, .. } if machine == &srv_id)),
        "Builtin::NewTerminal must open on the menu's resolved machine"
    );
}

fn test_geometry() -> crate::model::workspace::Geometry {
    crate::model::workspace::Geometry {
        pane_area: Some(crate::model::layout::Rect::new(268.0, 44.0, 1164.0, 848.0)),
        cell_w: 8.0,
        cell_h: 20.0,
        gap: 6.0,
        border: 1.0,
        bar: 25.0,
        pad_y: 10.0,
        pad_x: 14.0,
        chat: None,
        shells: None,
        theme_bar: 0.0,
    }
}

fn sandbox_machine(fp: &str) -> yori_client::Machine {
    yori_client::Machine {
        name: "Mac Sandbox".into(),
        fingerprint: yori_client::Fingerprint::parse(fp).unwrap(),
        addresses: vec!["127.0.0.1:41234".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: true,
    }
}

#[test]
fn new_terminal_respects_sandbox_only_routing_from_focused_host_pane() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::sandbox::{HostVisibility, SandboxNotice, SandboxPhase};
    use crate::model::workspace::Effect;
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.set_geometry(test_geometry());
    let local_id = w.machines.local_id().clone();
    w.on_this_machine(local_id.clone(), "mac".into());
    w.on_connected();
    w.on_sessions(vec![]);
    w.run(crate::model::commands::Command::NewSession, &[]).unwrap();
    let host_pane = w.layout.active().unwrap().stored_focus();
    let (sb_fp, sb_id) = ("2222222222222222", crate::model::machines::MachineId::new("2222222222222222"));
    w.on_machines(vec![sandbox_machine(sb_fp)]);
    let sb = w.machines.get_mut(&sb_id).unwrap();
    (sb.listed, sb.reach) = (true, crate::model::machines::Reach::Local);
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!("[surfaces]\npane_bar = [\"{}\"]\n", Placed::Builtin(Builtin::NewTerminal).word()),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut running = running_state(1, 1, "k1", vec![], vec![]);
    (running.config.enabled, running.verified_fingerprint) = (true, sb_fp.into());
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    w.effects.clear();
    w.run_quick_action(&Placed::Builtin(Builtin::NewTerminal), &PressedAt::PaneBar(host_pane)).unwrap();
    assert!(w.effects.iter().any(|e| matches!(e, Effect::Start { machine, .. } if machine == &sb_id)));
    assert!(!w.effects.iter().any(|e| matches!(e, Effect::Start { machine, .. } if machine == &local_id)));

    let mut starting = running_state(2, 1, "k1", vec![], vec![]);
    (starting.config.enabled, starting.phase, starting.verified_fingerprint, starting.verified_public_key) =
        (true, SandboxPhase::Starting, String::new(), String::new());
    w.on_sandbox(SandboxNotice::State(Box::new(starting)));
    w.focus(host_pane);
    let btn = w
        .quick_buttons(Surface::PaneBar, &PressedAt::PaneBar(host_pane))
        .into_iter()
        .find(|b| b.placed == Placed::Builtin(Builtin::NewTerminal))
        .unwrap();
    assert_eq!(btn.target, QuickTarget::Unresolved);
    assert!(btn.dimmed.is_some());
    w.effects.clear();
    assert!(w.run_quick_action(&Placed::Builtin(Builtin::NewTerminal), &PressedAt::PaneBar(host_pane)).is_err());
    assert!(w.effects.is_empty());
}

#[test]
fn unreachable_supervisor_stop_button_dispatches_stop_rpc_and_ignores_start() {
    use crate::model::sandbox::{SandboxEffect, SandboxHit, SandboxNotice, SandboxOperation, SandboxPhase};
    use crate::model::workspace::Effect;
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut unreach = running_state(1, 1, "k1", vec![], vec![]);
    unreach.phase = SandboxPhase::SupervisorUnreachable;
    w.on_sandbox(SandboxNotice::State(Box::new(unreach)));
    assert!(!w.sandbox.is_stoppable());
    w.effects.clear();
    w.press_sandbox(SandboxHit::Start);
    assert!(w.effects.is_empty());
    w.press_sandbox(SandboxHit::Stop);
    assert!(matches!(w.effects.as_slice(), [Effect::Sandbox(_, SandboxEffect::Action(SandboxOperation::Stop))]));
}

#[test]
fn displayed_scoped_refusal_survives_unrelated_queues_and_lifecycle_outcomes() {
    use crate::model::sandbox::{
        OperationOutcome, PendingRpcKind, SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxNotice,
        SandboxOperation,
    };
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    let net_effect = SandboxEffect::PatchConfig(SandboxConfigPatch {
        network: Some(crate::model::sandbox::NetworkMode::Offline),
        ..Default::default()
    });
    let net_scope = PendingRpcKind::for_effect(&net_effect).config_scope().cloned().unwrap();
    w.sandbox.record_stale_rpc_failure("network denied".into(), Some(net_scope));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network denied".into())));

    // Queuing an unrelated Rosetta edit must stash and restore the Network refusal when Rosetta succeeds.
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        rosetta: Some(false),
        ..Default::default()
    }));
    w.sandbox.pending_rpcs = 0;
    w.sandbox.busy = false;
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network denied".into())));

    // Queuing a Start lifecycle op and receiving its successful outcome must also preserve the Network refusal.
    w.sandbox.prepare_queued_effect(&SandboxEffect::Action(SandboxOperation::Start));
    w.sandbox.pending_rpcs = 0;
    w.sandbox.busy = false;
    let mut started = running_state(3, 1, "k1", vec![], vec![]);
    started.last_operation = Some(OperationOutcome { id: 1, kind: SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(started)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network denied".into())));

    // A matching Network retry prunes the stashed refusal.
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        network: Some(crate::model::sandbox::NetworkMode::Offline),
        ..Default::default()
    }));
    assert!(w.sandbox.pending_scoped_refusals.is_empty());
}

#[test]
fn pane_dependent_quick_actions_bind_rendered_pane_and_reject_focus_change() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.set_geometry(test_geometry());
    let local_id = w.machines.local_id().clone();
    w.on_this_machine(local_id.clone(), "mac".into());
    w.on_connected();
    w.on_sessions(vec![]);
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!(
            "[surfaces]\ntop_bar = [\"{}\", \"{}\"]\n",
            Placed::Builtin(Builtin::SplitDown).word(),
            Placed::Builtin(Builtin::KeepTerminal).word(),
        ),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    w.run(crate::model::commands::Command::NewSession, &[]).unwrap();
    let pane_a = w.layout.active().unwrap().stored_focus();
    let drawn = w
        .quick_buttons(Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::Builtin(Builtin::SplitDown))
        .unwrap();
    assert_eq!(
        drawn.target,
        QuickTarget::Launch {
            machine: w.machines.local_id().clone(),
            pane: Some(pane_a),
            session: w.place_of_pane(pane_a).map(|p| p.session.clone()),
            folder: None,
        }
    );

    w.run(crate::model::commands::Command::NewSession, &[]).unwrap();
    let pane_b = w.layout.active().unwrap().stored_focus();
    assert_ne!(pane_a, pane_b);
    let err = w.run_quick_action_for(&drawn.placed, &PressedAt::TopBar, Some(&drawn.target)).unwrap_err();
    assert!(err.contains("target changed"), "expected stale target refusal, got: {err}");
}

#[test]
fn split_and_folder_quick_actions_bind_rendered_pane_and_path() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.set_geometry(test_geometry());
    let local_id = w.machines.local_id().clone();
    w.on_this_machine(local_id.clone(), "mac".into());
    w.on_connected();
    w.on_sessions(vec![]);
    let toml = format!(
        "[[action]]\nid = \"split-agent\"\nlabel = \"Split agent\"\nkind = \"agent\"\nagent = \"favourite\"\nin_pane = \"split-right\"\n\n\
         [surfaces]\ntop_bar = [\"split-agent\", \"{}\", \"{}\"]\n",
        Placed::Builtin(Builtin::PinToggle).word(),
        Placed::Panel(crate::model::quick_actions::Panel::Worktrees).word(),
    );
    let parsed = crate::model::quick_actions::parse(&toml, &crate::model::quick_actions::Surfaces::default()).unwrap();
    w.quick_actions.file =
        crate::model::quick_actions::QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };

    w.run(crate::model::commands::Command::NewSession, &[]).unwrap();
    let pane_a = w.layout.active().unwrap().stored_focus();
    w.panes.get_mut(&pane_a).unwrap().folder = Some("/tmp/proj-a".into());
    let buttons = w.quick_buttons(Surface::TopBar, &PressedAt::TopBar);
    let split_btn = buttons.iter().find(|b| b.placed == Placed::Action("split-agent".into())).unwrap();
    let pin_btn = buttons.iter().find(|b| b.placed == Placed::Builtin(Builtin::PinToggle)).unwrap();
    let wt_btn =
        buttons.iter().find(|b| b.placed == Placed::Panel(crate::model::quick_actions::Panel::Worktrees)).unwrap();
    assert_eq!(
        split_btn.target,
        QuickTarget::Launch {
            machine: local_id.clone(),
            pane: Some(pane_a),
            session: w.place_of_pane(pane_a).map(|p| p.session.clone()),
            folder: Some("/tmp/proj-a".into()),
        }
    );
    assert_eq!(pin_btn.target, QuickTarget::Path(local_id.clone(), "/tmp/proj-a".into()));
    assert_eq!(wt_btn.target, QuickTarget::Machine(local_id));

    // Changing only the pane's working folder (same PaneId) must still invalidate launch target!
    w.panes.get_mut(&pane_a).unwrap().folder = Some("/tmp/proj-b".into());
    assert!(w.run_quick_action_for(&split_btn.placed, &PressedAt::TopBar, Some(&split_btn.target)).is_err());
    assert!(w.run_quick_action_for(&pin_btn.placed, &PressedAt::TopBar, Some(&pin_btn.target)).is_err());
}

fn connected_local_workspace() -> crate::model::workspace::Workspace {
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.set_geometry(test_geometry());
    let local_id = w.machines.local_id().clone();
    w.on_this_machine(local_id, "mac".into());
    w.on_connected();
    w.on_sessions(vec![]);
    w
}

#[test]
fn new_tab_menu_split_requires_focused_pane_on_menu_machine() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::sandbox::{HostVisibility, SandboxNotice};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let mut w = connected_local_workspace();
    w.run(crate::model::commands::Command::NewSession, &[]).unwrap();
    let (sb_fp, sb_id) = ("2222222222222222", crate::model::machines::MachineId::new("2222222222222222"));
    w.on_machines(vec![sandbox_machine(sb_fp)]);
    let sb = w.machines.get_mut(&sb_id).unwrap();
    (sb.listed, sb.reach) = (true, crate::model::machines::Reach::Local);
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut running = running_state(1, 1, "k1", vec![], vec![]);
    (running.config.enabled, running.verified_fingerprint) = (true, sb_fp.into());
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!("[surfaces]\nnew_tab_menu = [\"{}\"]\n", Placed::Builtin(Builtin::SplitDown).word()),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    let split = w
        .quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(sb_id.clone()))
        .into_iter()
        .find(|b| b.placed == Placed::Builtin(Builtin::SplitDown))
        .unwrap();
    assert_eq!(split.target, QuickTarget::Unresolved);
    assert!(split.dimmed.is_some());
    assert!(w.run_quick_action(&Placed::Builtin(Builtin::SplitDown), &PressedAt::NewTabMenu(sb_id)).is_err());
}

#[test]
fn new_tab_snippet_jump_key_binds_focused_session_and_folder() {
    let (mut w, pane_a) = crate::model::workspace::tests::connected_one();
    let local_id = w.machines.local_id().clone();
    w.installs.reached(&local_id);
    w.installs.take_asks();
    w.on_looked(
        &local_id,
        Ok(crate::model::catalog::Installed { shell: Some("/bin/zsh".into()), paths: Default::default() }),
    );
    w.panes.get_mut(&pane_a).unwrap().folder = Some("/tmp/proj-a".into());
    w.snippets.list = vec![crate::model::snippets::Snippet {
        handle: "build".into(),
        name: "Build".into(),
        command: "cargo build".into(),
        targeting: crate::model::snippets::Targeting::new(None, crate::model::snippets::SnippetTarget::Shell, true),
    }];
    let key_a = w
        .jump_items()
        .into_iter()
        .find_map(|i| match i.target {
            crate::model::jump::Target::Snippet { id, target_key } if id == "build" => Some(target_key),
            _ => None,
        })
        .unwrap();
    assert!(key_a.contains("/tmp/proj-a"), "key must bind focused folder: {key_a}");
    w.panes.get_mut(&pane_a).unwrap().folder = Some("/tmp/proj-b".into());
    assert!(w.check_snippet_jump_target("build", &key_a).is_err());
}

#[test]
fn confirmed_clone_ok_survives_reconnect_and_dismiss_advances_deferred_clone() {
    use crate::model::sandbox::{SandboxCloned, SandboxFeedback, SandboxHit, SandboxNotice};
    let mut w = crate::model::workspace::Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "mac".into(),
        None,
    );
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.sandbox.record_stale_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/kept".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        false,
    );
    assert_eq!(
        w.sandbox.pending_clone_feedback,
        Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/kept".into() })
    );
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/kept".into() }));

    // Dismissing a displayed scoped refusal immediately surfaces a deferred clone outcome behind it.
    let net_scope = crate::model::sandbox::ConfigMutationScope::Patch(1);
    w.sandbox.set_feedback(None, None);
    w.sandbox.record_stale_rpc_failure("network denied".into(), Some(net_scope));
    w.sandbox.record_live_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/next".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        true,
    );
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network denied".into())));
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(SandboxHit::DismissFeedback(rev, SandboxFeedback::Error("network denied".into())));
    let next_cloned = SandboxFeedback::Cloned { guest_path: "/home/yori/projects/next".into() };
    assert_eq!(w.sandbox.feedback, Some(next_cloned.clone()));

    // Disconnected clone notice displayed immediately is not duplicated in deferred slot.
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(SandboxHit::DismissFeedback(rev, next_cloned));
    assert_eq!(w.sandbox.feedback, None);
    w.sandbox.record_disconnected_clone((Some(2), Some("k2".into())), false);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
    assert_eq!(w.sandbox.pending_clone_feedback, None);
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(SandboxHit::DismissFeedback(rev, SandboxFeedback::CloneOutcomeUnknown));
    assert_eq!(w.sandbox.feedback, None);
}

#[test]
fn top_bar_snippet_distinguishes_send_from_launch_target() {
    use crate::model::quick_actions::{Placed, Surface};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let (mut w, pane) = crate::model::workspace::tests::connected_one();
    let local_id = w.machines.local_id().clone();
    w.installs.reached(&local_id);
    w.installs.take_asks();
    w.on_looked(
        &local_id,
        Ok(crate::model::catalog::Installed { shell: Some("/bin/zsh".into()), paths: Default::default() }),
    );
    w.snippets.list = vec![crate::model::snippets::Snippet {
        handle: "ls".into(),
        name: "List".into(),
        command: "ls".into(),
        targeting: crate::model::snippets::Targeting::new(None, crate::model::snippets::SnippetTarget::Shell, false),
    }];
    let toml = "[[action]]\nid = \"run-ls\"\nlabel = \"List\"\nkind = \"snippet\"\nsnippet = \"ls\"\n\n[surfaces]\ntop_bar = [\"run-ls\"]\n";
    let parsed = crate::model::quick_actions::parse(toml, &crate::model::quick_actions::Surfaces::default()).unwrap();
    w.quick_actions.file =
        crate::model::quick_actions::QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    w.panes.get_mut(&pane).unwrap().program = Some(yori_client::Program { name: "vim".into(), script: None });
    let launch_btn = w
        .quick_buttons(Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::Action("run-ls".into()))
        .unwrap();
    assert!(matches!(launch_btn.target, QuickTarget::Launch { pane: Some(p), .. } if p == pane));
    w.panes.get_mut(&pane).unwrap().program = Some(yori_client::Program { name: "zsh".into(), script: None });
    let send_btn = w
        .quick_buttons(Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::Action("run-ls".into()))
        .unwrap();
    let orig_term = w.panes[&pane].terminal.clone();
    assert_eq!(send_btn.target, QuickTarget::SendTo(pane, orig_term.clone()));
    assert!(w.run_quick_action_for(&launch_btn.placed, &PressedAt::TopBar, Some(&launch_btn.target)).is_err());

    // Replacing the terminal inside the reused PaneId must invalidate the captured SendTo target.
    w.panes.get_mut(&pane).unwrap().terminal = Some(yori_client::TerminalId::new("replacement-term"));
    let updated_send = w
        .quick_buttons(Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::Action("run-ls".into()))
        .unwrap();
    assert_ne!(updated_send.target, send_btn.target);
    assert_ne!(updated_send.target.jump_key(), send_btn.target.jump_key());
    assert!(w.run_quick_action_for(&send_btn.placed, &PressedAt::TopBar, Some(&send_btn.target)).is_err());
}

#[test]
fn menu_session_panels_keep_eligibility_and_disconnected_dismiss_hide_unverified_clone() {
    use crate::model::quick_actions::{Builtin, Panel, Placed, Surface};
    use crate::model::sandbox::{SandboxCloned, SandboxFeedback, SandboxHit, SandboxNotice};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let (mut w, pane) = crate::model::workspace::tests::connected_one();
    let local_id = w.machines.local_id().clone();
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!(
            "[surfaces]\nnew_tab_menu = [\"{}\", \"{}\"]\n",
            Placed::Panel(Panel::History).word(),
            Placed::Builtin(Builtin::KeepTerminal).word(),
        ),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    let menu = w.quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(local_id.clone()));
    let hist = menu.iter().find(|b| b.placed == Placed::Panel(Panel::History)).unwrap();
    assert!(matches!(hist.target, QuickTarget::Session(ref m, _) if m == &local_id));
    // Starting/unlisted terminal must keep KeepTerminal dimmed via keep_check().
    w.panes.get_mut(&pane).unwrap().status = crate::model::pane::Status::Starting;
    let keep = w
        .quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(local_id))
        .into_iter()
        .find(|b| b.placed == Placed::Builtin(Builtin::KeepTerminal))
        .unwrap();
    assert!(keep.dimmed.is_some(), "KeepTerminal in + menu must retain keep_check() eligibility");

    // Dismissing MountTargetChanged while disconnected must NOT reveal deferred clone until reconnect.
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));
    w.sandbox.record_live_clone_outcome(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/app".into(), method: "git".into() }),
        (Some(2), Some("k2".into())),
        true,
    );
    w.on_sandbox(SandboxNotice::Disconnected);
    w.sandbox.record_discarded_feedback(SandboxFeedback::MountTargetChanged, false);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(SandboxHit::DismissFeedback(rev, SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.feedback, None, "must not surface unverified clone while disconnected");
    assert!(w.sandbox.pending_clone_feedback.is_some());
}

#[test]
fn closed_pane_bar_and_changes_menu_reject_stale_targets_and_secondary_feedback_surfaces_behind_problem() {
    use crate::model::quick_actions::{Builtin, Panel, Placed, Surface};
    use crate::model::sandbox::{ConfigMutationScope, SandboxFeedback, SandboxHit, SandboxNotice};
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let (mut w, pane) = crate::model::workspace::tests::connected_one();
    let local_id = w.machines.local_id().clone();
    w.panes.get_mut(&pane).unwrap().folder = Some("/tmp/host-repo".into());
    // Detached pane still in `self.panes` but gone from `self.layout` must be rejected.
    let detached = crate::model::layout::PaneId(999);
    let mut ghost = crate::model::pane::Pane::new(detached, w.panes[&pane].cells);
    ghost.machine = local_id.clone();
    w.panes.insert(detached, ghost);
    assert!(w.run_quick_action(&Placed::Builtin(Builtin::SplitDown), &PressedAt::PaneBar(detached)).is_err());

    // Changes in sandbox NewTabMenu with host pane focused must be Unresolved & dimmed.
    let (sb_fp, sb_id) = ("2222222222222222", crate::model::machines::MachineId::new("2222222222222222"));
    w.on_machines(vec![sandbox_machine(sb_fp)]);
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!("[surfaces]\nnew_tab_menu = [\"{}\"]\n", Placed::Panel(Panel::Changes).word()),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    let ch = w
        .quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(sb_id.clone()))
        .into_iter()
        .find(|b| b.placed == Placed::Panel(Panel::Changes))
        .unwrap();
    assert_eq!(ch.target, QuickTarget::Unresolved);
    assert!(ch.dimmed.is_some());
    assert!(w.run_quick_action(&Placed::Panel(Panel::Changes), &PressedAt::NewTabMenu(sb_id)).is_err());

    // Persistent problem keeps active diagnostic AND exposes queued refusal as dismissible secondary feedback.
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut prob = running_state(1, 2, "k2", vec![], vec![]);
    prob.problems = vec!["missing mount /Volumes/disk".into()];
    w.on_sandbox(SandboxNotice::State(Box::new(prob)));
    w.sandbox.record_stale_rpc_failure("permission denied".into(), Some(ConfigMutationScope::Patch(1)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("missing mount /Volumes/disk".into())));
    assert_eq!(w.sandbox.secondary_feedback(), Some(&SandboxFeedback::Error("permission denied".into())));
    let sec_rev = w.sandbox.secondary_feedback_rev;
    w.press_sandbox(SandboxHit::DismissSecondaryFeedback(sec_rev, SandboxFeedback::Error("permission denied".into())));
    assert_eq!(w.sandbox.secondary_feedback(), None);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("missing mount /Volumes/disk".into())));

    // Dismissing a direct config refusal with identical text must preserve an independent deferred clone error,
    // and repeating the stale hit from the same rendered frame must NOT dismiss the promoted clone error.
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    w.sandbox.record_stale_rpc_failure("permission denied".into(), Some(ConfigMutationScope::Patch(1)));
    w.sandbox.record_live_clone_outcome(Err("permission denied".into()), (Some(2), Some("k2".into())), true);
    let first_hit =
        SandboxHit::DismissFeedback(w.sandbox.feedback_rev, SandboxFeedback::Error("permission denied".into()));
    w.press_sandbox(first_hit.clone());
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("permission denied".into())));
    w.press_sandbox(first_hit);
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::Error("permission denied".into())),
        "stale duplicate dismiss hit must not dismiss newly promoted identical-text error"
    );
    let _ = local_id;
}

#[test]
fn failed_lifecycle_op_keeps_existing_problem_primary_and_surfaces_op_as_secondary() {
    use crate::model::sandbox::{OperationOutcome, SandboxFeedback, SandboxHit, SandboxNotice, SandboxOperation};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut prob = running_state(1, 2, "k2", vec![], vec![]);
    prob.problems = vec!["missing mount /Volumes/ext".into()];
    w.on_sandbox(SandboxNotice::State(Box::new(prob.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("missing mount /Volumes/ext".into())));

    // Next snapshot repeats the same problem AND reports a newly failed Start operation.
    prob.state_rev = 2;
    prob.last_operation = Some(OperationOutcome {
        id: 2,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("start failed: disk full".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(prob)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("missing mount /Volumes/ext".into())));
    assert!(w.sandbox.feedback_from_problem);
    assert_eq!(w.sandbox.secondary_feedback(), Some(&SandboxFeedback::Error("start failed: disk full".into())));
    let rev = w.sandbox.secondary_feedback_rev;
    w.press_sandbox(SandboxHit::DismissSecondaryFeedback(
        rev,
        SandboxFeedback::Error("start failed: disk full".into()),
    ));
    assert_eq!(w.sandbox.secondary_feedback(), None);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("missing mount /Volumes/ext".into())));
}

#[test]
fn keyboard_split_menu_paths_disconnected_mutation_and_clone_warning_across_config_edit() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::sandbox::{
        HostVisibility, NetworkMode, SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxNotice,
    };
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};
    let (mut w, pane) = crate::model::workspace::tests::connected_one();
    w.panes.get_mut(&pane).unwrap().folder = Some("/tmp/host-proj".into());
    let (sb_fp, sb_id) = ("2222222222222222", crate::model::machines::MachineId::new("2222222222222222"));
    w.on_machines(vec![sandbox_machine(sb_fp)]);
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut running = running_state(1, 2, "k2", vec![], vec![]);
    (running.config.enabled, running.verified_fingerprint) = (true, sb_fp.into());
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    // Keyboard SplitDown AND pane-menu split items must all be blocked/dimmed in SandboxOnly.
    assert!(w.run(crate::model::commands::Command::SplitDown, &[]).is_err());
    w.open_pane_menu(pane, (0.0, 0.0), None);
    let menu = w.pane_menu_items();
    assert!(
        menu.iter()
            .filter(|i| matches!(
                i.action,
                crate::model::workspace::PaneMenuAction::SplitDown
                    | crate::model::workspace::PaneMenuAction::SplitRight
            ))
            .all(|i| i.dimmed)
    );

    // Sandbox NewTabMenu path actions must reject host-pane folder.
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!("[surfaces]\nnew_tab_menu = [\"{}\"]\n", Placed::Builtin(Builtin::OpenEditor).word()),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    let ed = w
        .quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(sb_id))
        .into_iter()
        .find(|b| b.placed == Placed::Builtin(Builtin::OpenEditor))
        .unwrap();
    assert_eq!(ed.target, QuickTarget::Unresolved);
    assert!(ed.dimmed.is_some());

    // Displayed CloneOutcomeUnknown survives an unrelated Network config edit.
    w.sandbox.set_feedback(Some(SandboxFeedback::CloneOutcomeUnknown), Some((Some(2), Some("k2".into()))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        network: Some(NetworkMode::Offline),
        ..Default::default()
    }));
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(running_state(2, 2, "k2", vec![], vec![])))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // Disconnected mutation notice survives repeated disconnects until dismissed.
    w.sandbox.set_feedback(None, None);
    w.sandbox.record_disconnected_feedback(Some(SandboxFeedback::RequestOutcomeUnknown), true);
    for (epoch, rev) in [(2, 3), (3, 4)] {
        w.on_sandbox(SandboxNotice::Disconnected);
        w.on_sandbox(SandboxNotice::Connected(epoch, epoch));
        w.on_sandbox(SandboxNotice::State(Box::new(running_state(rev, 2, "k2", vec![], vec![]))));
        assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    }
}

#[test]
fn scoped_refusal_preserves_disconnected_warning_and_config_edits_keep_lifecycle_failures() {
    use crate::model::sandbox::{
        NetworkMode, OperationOutcome, SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxNotice,
        SandboxOperation,
    };
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));

    // 1. Failed Network edit + disconnected Rosetta edit retains BOTH refusal and outcome-unknown warning.
    let net_patch =
        SandboxEffect::PatchConfig(SandboxConfigPatch { network: Some(NetworkMode::Offline), ..Default::default() });
    let rosetta_patch = SandboxEffect::PatchConfig(SandboxConfigPatch { rosetta: Some(true), ..Default::default() });
    w.sandbox.prepare_queued_effect(&net_patch);
    w.on_sandbox(SandboxNotice::Failed("network refused".into()));
    w.sandbox.prepare_queued_effect(&rosetta_patch);
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("network refused".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.dismiss_feedback();

    // 2. Direct lifecycle RPC refusal (scope Some(None)) and failed op survive unrelated config edits.
    w.sandbox.prepare_queued_effect(&SandboxEffect::Action(SandboxOperation::Restart));
    w.on_sandbox(SandboxNotice::Failed("restart refused".into()));
    w.sandbox.prepare_queued_effect(&rosetta_patch);
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(running_state(3, 2, "k2", vec![], vec![])))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("restart refused".into())));
    w.sandbox.dismiss_feedback();

    let mut failed_op = running_state(4, 2, "k2", vec![], vec![]);
    failed_op.last_operation =
        Some(OperationOutcome { id: 11, kind: SandboxOperation::Start, ok: false, error: Some("boot failed".into()) });
    w.on_sandbox(SandboxNotice::State(Box::new(failed_op.clone())));
    w.sandbox.prepare_queued_effect(&rosetta_patch);
    failed_op.state_rev = 5;
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(failed_op))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("boot failed".into())));
}

#[test]
fn restart_refusal_mount_confirmation_and_local_new_tab_menu_preserve_warnings_and_home() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::sandbox::{
        SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxMount, SandboxNotice, SandboxOperation,
    };
    use crate::model::workspace::quick_actions::PressedAt;
    let mut w = connected_local_workspace();
    let rosetta_patch = SandboxEffect::PatchConfig(SandboxConfigPatch { rosetta: Some(true), ..Default::default() });
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 2, "k2", vec![], vec![]))));

    // Restart RPC refusal + disconnected config edit retains BOTH notices independently.
    w.sandbox.prepare_queued_effect(&SandboxEffect::Action(SandboxOperation::Restart));
    w.on_sandbox(SandboxNotice::Failed("restart refused".into()));
    w.sandbox.prepare_queued_effect(&rosetta_patch);
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("restart refused".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    // Deferred RequestOutcomeUnknown is not overwritten by subsequent mount success.
    w.sandbox.dismiss_feedback();
    w.sandbox.prepare_queued_effect(&SandboxEffect::AddMount {
        host_path: std::path::PathBuf::from("/tmp/proj"),
        expected_generation: Some(2),
    });
    w.sandbox.store_deferred_notice(SandboxFeedback::RequestOutcomeUnknown);
    let m = SandboxMount { host_path: "/tmp/proj".into(), guest_name: "proj".into() };
    w.on_sandbox(SandboxNotice::Mounted {
        state: Box::new(running_state(3, 2, "k2", vec![], vec![m])),
        host_path: std::path::PathBuf::from("/tmp/proj"),
    });
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    // Local NewTabMenu retains home fallback when Settings is focused (no focused local pane).
    w.home = Some(std::path::PathBuf::from("/Users/tester"));
    w.quick_actions.file.surfaces = crate::model::quick_actions::parse(
        &format!("[surfaces]\nnew_tab_menu = [\"{}\"]\n", Placed::Builtin(Builtin::CopyPath).word()),
        &crate::model::quick_actions::Surfaces::default(),
    )
    .unwrap()
    .surfaces;
    let local_id = w.machines.local_id().clone();
    let cp = w
        .quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(local_id.clone()))
        .into_iter()
        .find(|b| b.placed == Placed::Builtin(Builtin::CopyPath))
        .unwrap();
    assert!(cp.dimmed.is_none(), "local NewTabMenu must retain home fallback: {:?}", cp.dimmed);
    assert_eq!(cp.target, crate::model::workspace::quick_actions::QuickTarget::Path(local_id, "/Users/tester".into()));
}

#[test]
fn request_outcome_unknown_survives_routine_watch_updates_until_dismissed() {
    use crate::model::sandbox::{SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxNotice};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    // Display a clone confirmation, then queue a config patch that disconnects mid-RPC.
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(yori_client::SandboxCloned { guest_path: "/home/yori/projects/repo".into(), method: "git".into() }),
        Some(1),
        Some("k1".into()),
    ));
    assert!(matches!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { .. })));

    let patch = SandboxEffect::PatchConfig(SandboxConfigPatch { rosetta: Some(true), ..Default::default() });
    w.sandbox.prepare_queued_effect(&patch);
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    // A routine subsequent watch snapshot (e.g. dynamic memory update) must keep RequestOutcomeUnknown visible.
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    // Another client's lifecycle success or failure must not discard RequestOutcomeUnknown.
    let mut op_ok = running_state(4, 1, "k1", vec![], vec![]);
    op_ok.last_operation = Some(crate::model::sandbox::OperationOutcome {
        id: 1,
        kind: crate::model::sandbox::SandboxOperation::Start,
        ok: true,
        error: None,
    });
    w.on_sandbox(SandboxNotice::State(Box::new(op_ok)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    let mut op_err = running_state(5, 1, "k1", vec![], vec![]);
    op_err.last_operation = Some(crate::model::sandbox::OperationOutcome {
        id: 2,
        kind: crate::model::sandbox::SandboxOperation::Stop,
        ok: false,
        error: Some("stop failed".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(op_err)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stop failed".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    // Dismissing RequestOutcomeUnknown then advances to the deferred Cloned confirmation.
    w.sandbox.dismiss_feedback();
    assert!(matches!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { .. })));
}

#[test]
fn late_disconnected_and_discarded_notices_after_reconnect_preserve_cloned_confirmation() {
    use crate::model::sandbox::{SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxNotice};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(yori_client::SandboxCloned { guest_path: "/home/yori/projects/repo".into(), method: "git".into() }),
        Some(1),
        Some("k1".into()),
    ));

    // Queue config edit, disconnect + reconnect + restore Cloned BEFORE old worker sends RpcDisconnected.
    let patch = SandboxEffect::PatchConfig(SandboxConfigPatch { rosetta: Some(true), ..Default::default() });
    w.sandbox.prepare_queued_effect(&patch);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert!(matches!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { .. })));

    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));

    // A late Discarded notice arriving while Cloned is displayed must also stash Cloned until dismissed.
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));

    // Stale mount and clone picker notices must stay visible across routine watch updates and restore Cloned on dismiss.
    w.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));

    w.sandbox.record_client_notice(SandboxFeedback::CloneTargetChanged);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneTargetChanged));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(4, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneTargetChanged));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));
}

#[test]
fn refused_or_discarded_lifecycle_preserves_clone_outcome_unknown_until_dismissed_or_reset() {
    use crate::model::sandbox::{OperationOutcome, SandboxEffect, SandboxFeedback, SandboxNotice, SandboxOperation};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(1), Some("k1".into())));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // Queuing Stop that is then refused must keep CloneOutcomeUnknown when the refusal is dismissed.
    w.sandbox.prepare_queued_effect(&SandboxEffect::Action(SandboxOperation::Stop));
    w.on_sandbox(SandboxNotice::Failed("stop refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stop refused".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // A successful ResetDisk clears CloneOutcomeUnknown since the guest disk was wiped.
    let mut reset_ok = running_state(3, 1, "k1", vec![], vec![]);
    reset_ok.last_operation =
        Some(OperationOutcome { id: 5, kind: SandboxOperation::ResetDisk, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(reset_ok)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::DiskReset));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, None);
}

#[test]
fn late_clone_disconnect_during_pending_stop_and_picker_notices_behind_problem_are_preserved() {
    use crate::model::sandbox::{SandboxEffect, SandboxFeedback, SandboxNotice, SandboxOperation};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    // Watch reconnects BEFORE old clone worker reports CloneDisconnected, and user queues Stop in between.
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::Action(SandboxOperation::Stop));
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(1), Some("k1".into())));
    w.on_sandbox(SandboxNotice::Failed("stop refused".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stop refused".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
    w.sandbox.dismiss_feedback();

    // Displayed MountTargetChanged and CloneTargetChanged notices survive a transient daemon problem.
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo2"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(yori_client::SandboxCloned { guest_path: "/home/yori/projects/repo2".into(), method: "git".into() }),
        Some(1),
        Some("k1".into()),
    ));
    w.sandbox.record_client_notice(SandboxFeedback::CloneTargetChanged);
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 1, "k1", vec!["disk warning".into()], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("disk warning".into())));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(4, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneTargetChanged));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo2".into() }));
}

#[test]
fn stopped_same_generation_keeps_clone_outcome_unknown_and_disconnect_keeps_picker_refusals() {
    use crate::model::sandbox::{SandboxEffect, SandboxFeedback, SandboxNotice, SandboxPhase};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(1), Some("k1".into())));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));

    // Reconnecting while the same generation is Off must defer (not drop) CloneOutcomeUnknown until it starts again.
    let mut stopped_same = running_state(2, 1, "", vec![], vec![]);
    (stopped_same.phase, stopped_same.verified_fingerprint) = (SandboxPhase::Off, String::new());
    w.on_sandbox(SandboxNotice::State(Box::new(stopped_same)));
    assert_eq!(w.sandbox.feedback, None);
    assert_eq!(w.sandbox.pending_clone_feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // Resetting to Off with generation=None confirms replacement and drops the old generation's warning.
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    let mut reset_off = running_state(4, 1, "", vec![], vec![]);
    (reset_off.phase, reset_off.generation, reset_off.verified_fingerprint) = (SandboxPhase::Off, None, String::new());
    w.on_sandbox(SandboxNotice::State(Box::new(reset_off)));
    assert_eq!(w.sandbox.pending_clone_feedback, None);

    // Displayed MountTargetChanged picker notice survives a transient Disconnected -> Connected cycle.
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(5, 2, "k2", vec![], vec![]))));
    w.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));
    w.on_sandbox(SandboxNotice::Connected(4, 4));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(6, 2, "k2", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
}

#[test]
fn clone_outcome_unknown_survives_lifecycle_failure_until_dismissed() {
    use crate::model::sandbox::{OperationOutcome, SandboxEffect, SandboxFeedback, SandboxNotice, SandboxOperation};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo2"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(1), Some("k1".into())));
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
    let mut op_err = running_state(3, 1, "k1", vec![], vec![]);
    op_err.last_operation =
        Some(OperationOutcome { id: 3, kind: SandboxOperation::Stop, ok: false, error: Some("stop failed".into()) });
    w.on_sandbox(SandboxNotice::State(Box::new(op_err)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stop failed".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // Mid-clone buffered snapshot + picker notice must keep RequestOutcomeUnknown, and stale dismiss must fail.
    w.sandbox.set_feedback(Some(SandboxFeedback::RequestOutcomeUnknown), None);
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo3"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(4, 1, "k1", vec![], vec![]))));
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(yori_client::SandboxCloned { guest_path: "/home/yori/projects/repo3".into(), method: "git".into() }),
        Some(1),
        Some("k1".into()),
    ));
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(crate::model::sandbox::SandboxHit::DismissFeedback(rev, SandboxFeedback::Running));
    assert!(matches!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { .. })));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    // Discarded notices and stale RPC failures must also preserve RequestOutcomeUnknown.
    w.sandbox.record_discarded_feedback(SandboxFeedback::MountTargetChanged, false);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.record_stale_rpc_failure("mount denied".into(), None);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount denied".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    w.sandbox.dismiss_feedback();
    assert!(w.sandbox.store_deferred_notice(SandboxFeedback::Error("restart refused".into())));
    w.sandbox.snapshot_received = false;
    w.sandbox.record_discarded_feedback(SandboxFeedback::MountTargetChanged, false);
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("restart refused".into())));
}

#[test]
fn late_clone_replies_preserve_request_outcome_unknown_and_disconnected_dismiss_keeps_op_error() {
    use crate::model::sandbox::{OperationOutcome, SandboxEffect, SandboxFeedback, SandboxNotice, SandboxOperation};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));

    // 1. Late stale clone outcome and late disconnected clone notice must defer behind RequestOutcomeUnknown.
    w.sandbox.set_feedback(Some(SandboxFeedback::RequestOutcomeUnknown), None);
    w.sandbox.record_stale_clone_outcome(
        Ok(yori_client::SandboxCloned { guest_path: "/home/yori/projects/late".into(), method: "git".into() }),
        (Some(1), Some("k1".into())),
        true,
    );
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/late".into() }));

    w.sandbox.set_feedback(Some(SandboxFeedback::RequestOutcomeUnknown), None);
    w.sandbox.record_disconnected_clone((Some(1), Some("k1".into())), false);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // 2. Dismissing a discarded notice while disconnected must retain a deferred lifecycle failure
    //    until the reconnect snapshot re-establishes seen_operation_id.
    let mut failed_state = running_state(2, 1, "k1", vec![], vec![]);
    failed_state.last_operation =
        Some(OperationOutcome { id: 7, kind: SandboxOperation::Start, ok: false, error: Some("boot failed".into()) });
    w.on_sandbox(SandboxNotice::State(Box::new(failed_state.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("boot failed".into())));
    w.sandbox.prepare_queued_effect(&SandboxEffect::AddMount {
        host_path: std::path::PathBuf::from("/tmp/proj"),
        expected_generation: Some(1),
    });
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::RequestDiscarded));
    w.sandbox.dismiss_feedback();
    assert_eq!(
        w.sandbox.deferred_operation_error,
        Some((7, SandboxFeedback::Error("boot failed".into()))),
        "disconnected dismissal must not drop deferred operation error before reconnect baseline"
    );
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut reconnected = failed_state;
    reconnected.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(reconnected)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("boot failed".into())));
}

#[test]
fn new_terminal_machine_filter_follows_sandbox_only_redirect() {
    use crate::model::quick_actions::{Placed, Surface};
    use crate::model::sandbox::{HostVisibility, SandboxNotice};
    use crate::model::workspace::quick_actions::PressedAt;

    let (mut w, _pane) = crate::model::workspace::tests::connected_one();
    let local_name = w.machines.get(w.machines.local_id()).unwrap().name.clone();
    let sb_fp = "3333333333333333";
    w.on_machines(vec![sandbox_machine(sb_fp)]);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    let mut sb_state = running_state(1, 1, "k1", vec![], vec![]);
    (sb_state.config.enabled, sb_state.verified_fingerprint) = (true, sb_fp.into());
    w.on_sandbox(SandboxNotice::State(Box::new(sb_state)));
    let toml = format!(
        "[[action]]\nid = \"host-term\"\nlabel = \"Host Term\"\nkind = \"builtin\"\nbuiltin = \"new-terminal\"\nmachines = [\"{local_name}\"]\n\n\
         [[action]]\nid = \"sb-term\"\nlabel = \"Sandbox Term\"\nkind = \"builtin\"\nbuiltin = \"new-terminal\"\nmachines = [\"Mac Sandbox\"]\n\n\
         [surfaces]\ntop_bar = [\"host-term\", \"sb-term\"]\n[surfaces.sidebar]\nmachine = [\"host-term\", \"sb-term\"]\n"
    );
    let parsed = crate::model::quick_actions::parse(&toml, &crate::model::quick_actions::Surfaces::default()).unwrap();
    w.quick_actions.file =
        crate::model::quick_actions::QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    let btns = w.quick_buttons(Surface::TopBar, &PressedAt::TopBar);
    assert!(!btns.iter().any(|b| b.placed == Placed::Action("host-term".into())));
    assert!(btns.iter().any(|b| b.placed == Placed::Action("sb-term".into())));
    let local_id = w.machines.local_id().clone();
    let row_at = PressedAt::Row(crate::model::workspace::quick_actions::ActionRow::Machine { machine: local_id });
    let row_btns = w.quick_buttons(Surface::Machine, &row_at);
    assert!(row_btns.iter().any(|b| b.placed == Placed::Action("host-term".into())));
    assert!(!row_btns.iter().any(|b| b.placed == Placed::Action("sb-term".into())));
}

#[test]
fn routine_watch_preserves_cloned_and_identical_secondary_dismiss_uses_revision() {
    use crate::model::sandbox::{ConfigMutationScope, SandboxFeedback, SandboxHit, SandboxNotice};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.set_feedback(Some(SandboxFeedback::RequestOutcomeUnknown), None);
    w.sandbox.record_live_clone_success("/home/yori/projects/demo".into(), (Some(1), Some("k1".into())));
    let mut mem_tick = running_state(2, 1, "k1", vec![], vec![]);
    mem_tick.target_memory_mib = Some(2048);
    w.on_sandbox(SandboxNotice::State(Box::new(mem_tick)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/demo".into() }));
    let rev = w.sandbox.feedback_rev;
    w.press_sandbox(SandboxHit::DismissFeedback(
        rev,
        SandboxFeedback::Cloned { guest_path: "/home/yori/projects/demo".into() },
    ));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));

    let prob = running_state(3, 1, "k1", vec!["mount missing".into()], vec![]);
    w.on_sandbox(SandboxNotice::State(Box::new(prob)));
    w.sandbox.record_stale_rpc_failure("denied".into(), Some(ConfigMutationScope::Patch(1)));
    w.sandbox.record_stale_rpc_failure("denied".into(), Some(ConfigMutationScope::Patch(2)));
    let sec_hit =
        SandboxHit::DismissSecondaryFeedback(w.sandbox.secondary_feedback_rev, SandboxFeedback::Error("denied".into()));
    w.press_sandbox(sec_hit.clone());
    assert_eq!(w.sandbox.secondary_feedback(), Some(&SandboxFeedback::Error("denied".into())));
    w.press_sandbox(sec_hit);
    assert_eq!(w.sandbox.secondary_feedback(), Some(&SandboxFeedback::Error("denied".into())));
}

#[test]
fn late_disconnected_warnings_survive_watch_stopped_until_reconnect() {
    use crate::model::sandbox::{SandboxEffect, SandboxFeedback, SandboxNotice};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(crate::model::sandbox::SandboxConfigPatch {
        rosetta: Some(false),
        ..Default::default()
    }));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    // WatchStopped arrives BEFORE the mutation worker reports RpcDisconnected / CloneDisconnected.
    w.on_sandbox(SandboxNotice::WatchStopped(Some("watch refused".into())));
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)));
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(1), Some("k1".into())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("watch refused".into())));
    assert_eq!(w.sandbox.secondary_feedback(), Some(&SandboxFeedback::RequestOutcomeUnknown));

    // Reconnecting to the same VM surfaces RequestOutcomeUnknown and then CloneOutcomeUnknown.
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    // Late Discarded(MountTargetChanged) arriving AFTER WatchStopped must also be retained until reconnect.
    w.sandbox.dismiss_feedback();
    w.sandbox.prepare_queued_effect(&SandboxEffect::AddMount {
        host_path: std::path::PathBuf::from("/tmp/proj"),
        expected_generation: Some(1),
    });
    w.on_sandbox(SandboxNotice::WatchStopped(Some("watch refused".into())));
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.secondary_feedback(), Some(&SandboxFeedback::MountTargetChanged));
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(3, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));
}

#[test]
fn hidden_tab_pane_bar_is_rejected_and_clone_preserves_unrelated_lifecycle_failures() {
    use crate::model::commands::Command;
    use crate::model::quick_actions::{Builtin, Placed};
    use crate::model::sandbox::{OperationOutcome, SandboxEffect, SandboxFeedback, SandboxNotice, SandboxOperation};
    use crate::model::workspace::quick_actions::PressedAt;

    // 1. Pane on an inactive tab must be rejected by PaneBar quick-action dispatch.
    let (mut w, tab1_pane) = crate::model::workspace::tests::connected_one();
    w.run(Command::NewSession, &[]).unwrap();
    let tab2_pane = w.keyboard_pane().unwrap();
    assert_ne!(tab1_pane, tab2_pane);
    assert!(w.run_quick_action(&Placed::Builtin(Builtin::SplitDown), &PressedAt::PaneBar(tab1_pane)).is_err());

    // 2. Queuing a clone after a failed Stop preserves both the failed lifecycle operation and
    //    any deferred unscoped lifecycle refusal behind an active diagnostic.
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut stop_err = running_state(1, 1, "k1", vec![], vec![]);
    stop_err.last_operation =
        Some(OperationOutcome { id: 5, kind: SandboxOperation::Stop, ok: false, error: Some("stop failed".into()) });
    w.on_sandbox(SandboxNotice::State(Box::new(stop_err)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stop failed".into())));
    w.sandbox.record_live_rpc_failure("restart refused".into(), false, None);
    assert_eq!(w.sandbox.pending_discarded_feedback, Some(SandboxFeedback::Error("restart refused".into())));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    assert_eq!(w.sandbox.deferred_operation_error, Some((5, SandboxFeedback::Error("stop failed".into()))));
    assert_eq!(w.sandbox.pending_discarded_feedback, Some(SandboxFeedback::Error("restart refused".into())));
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(yori_client::SandboxCloned { guest_path: "/home/yori/projects/repo".into(), method: "git".into() }),
        Some(1),
        Some("k1".into()),
    ));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stop failed".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("restart refused".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/repo".into() }));
}

#[test]
fn unsupported_reconnect_retains_late_disconnect_warnings_until_supported_daemon_returns() {
    use crate::model::sandbox::{SandboxConfigPatch, SandboxEffect, SandboxFeedback, SandboxNotice};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));
    w.sandbox.prepare_queued_effect(&SandboxEffect::PatchConfig(SandboxConfigPatch {
        rosetta: Some(false),
        ..Default::default()
    }));
    w.sandbox.prepare_queued_effect(&SandboxEffect::CloneProject {
        host_path: std::path::PathBuf::from("/tmp/repo"),
        expected_generation: Some(1),
        expected_verified_key: Some("k1".into()),
    });
    // Temporarily connecting to an older daemon (`Unsupported`) before the worker reports
    // RpcDisconnected / CloneDisconnected must still preserve both warnings for reconnect.
    w.on_sandbox(SandboxNotice::Unsupported("older daemon".into()));
    assert!(!w.sandbox.supported && w.sandbox.restore_supported);
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::RequestOutcomeUnknown)));
    w.on_sandbox(SandboxNotice::CloneDisconnected(Some(1), Some("k1".into())));

    w.on_sandbox(SandboxNotice::Connected(0, 2));
    assert!(w.sandbox.supported);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(2, 1, "k1", vec![], vec![]))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::RequestOutcomeUnknown));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
}

#[test]
fn jump_select_matching_rejects_edited_snippet_command_at_same_row() {
    use crate::model::jump::{Jump, Listed, Target};
    use crate::model::snippets::{Snippet, SnippetTarget, Targeting};
    let mut w = connected_local_workspace();
    w.snippets.list.push(Snippet {
        handle: "deploy".into(),
        name: "Deploy".into(),
        command: "echo safe".into(),
        targeting: Targeting::new(None, SnippetTarget::Shell, true),
    });
    let mut jump = Jump::new(w.jump_items(), &w.recent, &w.languages);
    jump.type_text("Deploy", &w.recent);
    w.win_mut().jump = Some(jump);
    let idx = {
        let jump = w.win().jump.as_ref().unwrap();
        (0..jump.results.len())
            .find(|&i| matches!(jump.result(i), Some(Listed { target: Target::Snippet { id, .. }, .. }) if id == "deploy"))
            .expect("deploy snippet in Jump")
    };
    let drawn = w.win().jump.as_ref().unwrap().result(idx).unwrap().clone();
    // Same handle, same target key, same row index, but edited command on reload.
    w.snippets.list[0].command = "rm -rf /tmp/oops".into();
    w.refresh_jump();
    let jump = w.win_mut().jump.as_mut().unwrap();
    assert_eq!(jump.selected, None, "restore_selection must clear edited snippet");
    assert!(!jump.select_matching(idx, &drawn), "stale click on edited snippet command at same row must be rejected");
    assert_eq!(jump.selected, None);
    let updated = jump.result(idx).unwrap().clone();
    assert!(jump.select_matching(idx, &updated), "freshly drawn snippet must match");
    assert_eq!(jump.selected, Some(idx));
}

#[test]
fn operation_outcomes_preserve_picker_target_changed_notices() {
    use crate::model::sandbox::{OperationOutcome, SandboxFeedback, SandboxNotice, SandboxOperation};
    let mut w = connected_local_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_state(1, 1, "k1", vec![], vec![]))));

    // Successful unrelated external restart must not overwrite MountTargetChanged with Running.
    w.sandbox.record_client_notice(SandboxFeedback::MountTargetChanged);
    let mut ok_restart = running_state(2, 2, "k2", vec![], vec![]);
    ok_restart.last_operation =
        Some(OperationOutcome { id: 10, kind: SandboxOperation::Restart, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(ok_restart)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    // Failed external restart must stash CloneTargetChanged as secondary and restore it on dismiss.
    w.sandbox.dismiss_feedback();
    w.sandbox.record_client_notice(SandboxFeedback::CloneTargetChanged);
    let mut failed_restart = running_state(3, 2, "k2", vec![], vec![]);
    failed_restart.last_operation = Some(OperationOutcome {
        id: 11,
        kind: SandboxOperation::Restart,
        ok: false,
        error: Some("restart timed out".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(failed_restart)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("restart timed out".into())));
    w.sandbox.dismiss_feedback();
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneTargetChanged));
}
