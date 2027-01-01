use super::*;
use crate::model::sandbox::{SandboxNotice, SandboxState};

#[test]
fn reconnect_picker_clone_target_and_stale_phase_feedback_are_safe() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.on_sandbox(SandboxNotice::WatchStopped(Some("refused".into())));
    assert_eq!(w.machines.starred_now().unwrap().id, *w.machines.local_id());
    w.on_sandbox(SandboxNotice::Connected(0, 1));
    assert!(w.machines.starred_now().is_err());
    w.on_sandbox(SandboxNotice::Unsupported("older daemon".into()));
    assert!(!w.sandbox.supported);
    w.on_sandbox(SandboxNotice::Connected(0, 2));
    assert!(w.sandbox.supported && w.machines.starred_now().is_err());
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(SandboxState {
        phase: SandboxPhase::Off,
        state_rev: 11,
        ..running("")
    })));
    w.press_sandbox(SandboxHit::Start);
    w.on_sandbox(SandboxNotice::Failed(String::new()));
    assert!(!w.sandbox.snapshot_received && w.machines.starred_now().is_err());
    assert!(!w.sandbox_spins());

    let mut r1 = running("1111111111111111");
    r1.state_rev = 20;
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    w.on_sandbox(SandboxNotice::State(Box::new(r1)));
    let picked_target = w.sandbox_clone_target().expect("running sandbox has clone target");
    let mut r2 = running("2222222222222222");
    r2.generation = Some(2);
    r2.verified_public_key = "yori-key-gen2".into();
    r2.state_rev = 21;
    w.on_sandbox(SandboxNotice::State(Box::new(r2)));
    let before = w.effects.len();
    w.submit_sandbox_clone_for("/tmp/proj".into(), picked_target);
    assert_eq!(w.effects.len(), before);
    w.sandbox.feedback = Some(SandboxFeedback::Running);
    w.on_sandbox(SandboxNotice::State(Box::new(SandboxState {
        phase: SandboxPhase::SupervisorUnreachable,
        state_rev: 22,
        ..running("")
    })));
    assert_ne!(w.sandbox.feedback, Some(SandboxFeedback::Running));

    // Reconnect Serving arriving before SandboxNotice::Connected must restore SandboxOnly
    // blocking so deferred startup shells never race onto the host before fresh snapshot.
    w.on_local_connection(yori_client::Connection::Serving { nth: 3 });
    w.on_local_connection(yori_client::Connection::Lost);
    w.on_sandbox(SandboxNotice::Unsupported("older daemon".into()));
    w.sandbox.deferred_default_shell = true;
    w.on_local_connection(yori_client::Connection::Serving { nth: 4 });
    assert!(w.sandbox.supported && !w.sandbox.snapshot_received && w.machines.starred_now().is_err());
}

#[test]
fn newer_serving_invalidates_old_replies_and_binds_mount_picker_epoch() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.on_sandbox(SandboxNotice::Connected(4, 4));
    let mut r4 = running("4444444444444444");
    r4.state_rev = 30;
    w.on_sandbox(SandboxNotice::State(Box::new(r4.clone())));
    let clone_target = w.sandbox_clone_target().expect("running sandbox target");
    let mount_target = w.sandbox_mount_target().expect("active mount target");
    w.press_sandbox(SandboxHit::Network(crate::model::sandbox::NetworkMode::Offline));
    assert_eq!(w.sandbox.pending_rpcs, 1);
    w.on_local_connection(yori_client::Connection::Serving { nth: 5 });
    assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
    let mut old_reply = r4.clone();
    old_reply.state_rev = 31;
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(old_reply.clone()))));
    w.on_sandbox(SandboxNotice::State(Box::new(old_reply)));
    assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
    w.on_sandbox(SandboxNotice::Disconnected);
    assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
    // Clone and mount submitted while disconnected/restarting must explain refusal instead of silently dropping.
    w.submit_sandbox_clone_for("/tmp/proj".into(), clone_target);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneTargetChanged));
    w.submit_sandbox_mount("/tmp/proj".into());
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    // Mount captured on epoch 4 must be rejected even after reconnection settles cleanly on epoch 6.
    w.on_sandbox(SandboxNotice::Connected(6, 5));
    let mut r6 = running("4444444444444444");
    r6.generation = Some(1);
    r6.state_rev = 1;
    w.on_sandbox(SandboxNotice::State(Box::new(r6)));
    let gen1_target = w.sandbox_mount_target().expect("gen 1 mount target");
    assert_eq!(gen1_target, SandboxMountTarget { epoch: 6, generation: 1 });
    let effects_before = w.effects.len();
    w.submit_sandbox_mount_for("/tmp/proj".into(), mount_target);
    assert_eq!(w.effects.len(), effects_before);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    // Replacing the sandbox on the SAME epoch (gen 1 -> gen 2) must reject gen 1's mount selection.
    let mut gen2 = running("5555555555555555");
    gen2.generation = Some(2);
    gen2.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(gen2)));
    w.submit_sandbox_mount_for("/tmp/proj".into(), gen1_target);
    assert_eq!(w.effects.len(), effects_before);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    let gen2_target = w.sandbox_mount_target().expect("gen 2 mount target");
    w.submit_sandbox_mount_for("/tmp/proj".into(), gen2_target);
    assert!(matches!(
        w.effects.last(),
        Some(Effect::Sandbox { effect: SandboxEffect::AddMount { expected_generation: Some(2), .. }, .. })
    ));
}

#[test]
fn choosing_fallback_both_visibility_replaces_unknown_saved_preference() {
    let mut w = super::super::sandbox::tests::test_workspace();
    w.sandbox.visibility = HostVisibility::Both;
    w.sandbox.visibility_explicit = false;
    w.layout_changed = false;

    w.press_sandbox(SandboxHit::Visibility(HostVisibility::Both));
    assert_eq!(w.sandbox.visibility, HostVisibility::Both);
    assert!(w.sandbox.visibility_explicit, "clicking Show both must mark visibility explicit");
    assert!(w.layout_changed, "clicking Show both must mark layout dirty so unknown saved value is overwritten");
}

#[test]
fn clone_success_feedback_is_suppressed_when_sandbox_was_replaced_mid_clone() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running("1111111111111111");
    gen1.generation = Some(1);
    gen1.verified_public_key = "yori-key-gen1".into();
    gen1.state_rev = 1;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1)));
    let target = w.sandbox_clone_target().expect("gen 1 clone target");
    w.submit_sandbox_clone_for("/tmp/proj".into(), target.clone());

    // Replacement snapshot arrives while clone RPC is outstanding and gets buffered.
    let mut gen2 = running("2222222222222222");
    gen2.generation = Some(2);
    gen2.verified_public_key = "yori-key-gen2".into();
    gen2.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(gen2)));

    // Stale gen-1 clone completion must NOT claim the project was cloned into gen 2.
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(crate::model::sandbox::SandboxCloned {
            guest_path: "/home/yori/projects/proj".into(),
            method: "git".into(),
        }),
        Some(target.generation),
        Some(target.verified_key),
    ));
    assert_eq!(w.sandbox.generation, Some(2));
    assert!(!matches!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { .. })));
}

#[test]
fn obsolete_mount_and_clone_feedback_clears_on_external_watch_updates() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running("1111111111111111");
    gen1.generation = Some(1);
    gen1.verified_public_key = "yori-key-gen1".into();
    gen1.state_rev = 1;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));

    // Mount succeeds for `/tmp/proj`, then another client replaces `/tmp/proj` with
    // `/tmp/other` under the same guest name `proj`; stale mount feedback must clear.
    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    let mut mounted = gen1.clone();
    mounted.config.mounts =
        vec![crate::model::sandbox::SandboxMount { host_path: "/tmp/proj".into(), guest_name: "proj".into() }];
    mounted.state_rev = 2;
    w.on_sandbox(SandboxNotice::Mounted { state: Box::new(mounted), host_path: "/tmp/proj".into() });
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Mounted { guest_name: "proj".into() }));

    let mut remapped = gen1.clone();
    remapped.config.mounts =
        vec![crate::model::sandbox::SandboxMount { host_path: "/tmp/other".into(), guest_name: "proj".into() }];
    remapped.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(remapped)));
    assert_eq!(w.sandbox.feedback, None, "mount feedback must clear when host mapping changes for same guest name");

    // Clone picker must stay disabled when running snapshot omits verified public key or generation.
    let mut missing_key = gen1.clone();
    missing_key.verified_public_key.clear();
    missing_key.state_rev = 4;
    w.on_sandbox(SandboxNotice::State(Box::new(missing_key)));
    assert!(w.sandbox_clone_target().is_none(), "clone target must require verified public key");
    let mut missing_gen = gen1.clone();
    missing_gen.generation = None;
    missing_gen.state_rev = 5;
    w.on_sandbox(SandboxNotice::State(Box::new(missing_gen)));
    assert!(w.sandbox_clone_target().is_none(), "clone target must require generation");

    // Restore valid gen 1 target, clone succeeds, then gen 2 replacement clears clone feedback.
    let mut valid = gen1.clone();
    valid.state_rev = 6;
    w.on_sandbox(SandboxNotice::State(Box::new(valid)));
    let clone_target = w.sandbox_clone_target().unwrap();
    w.submit_sandbox_clone_for("/tmp/proj".into(), clone_target.clone());
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(crate::model::sandbox::SandboxCloned {
            guest_path: "/home/yori/projects/proj".into(),
            method: "git".into(),
        }),
        Some(clone_target.generation),
        Some(clone_target.verified_key),
    ));
    assert!(matches!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { .. })));

    let mut gen2 = running("2222222222222222");
    gen2.generation = Some(2);
    gen2.verified_public_key = "yori-key-gen2".into();
    gen2.state_rev = 7;
    w.on_sandbox(SandboxNotice::State(Box::new(gen2)));
    assert_eq!(w.sandbox.feedback, None, "clone feedback must clear when sandbox generation is replaced");
}

#[test]
fn stale_mount_reply_from_prior_generation_does_not_overwrite_replacement_feedback() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running("1111111111111111");
    gen1.generation = Some(1);
    gen1.state_rev = 1;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);

    // A newer watch snapshot for replacement gen 2 arrives while the gen 1 mount RPC is still in flight,
    // retaining `/tmp/proj` in config.mounts and carrying replacement feedback.
    let mut gen2 = running("2222222222222222");
    gen2.generation = Some(2);
    gen2.config.mounts =
        vec![crate::model::sandbox::SandboxMount { host_path: "/tmp/proj".into(), guest_name: "proj".into() }];
    gen2.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(gen2)));
    w.sandbox.feedback = Some(SandboxFeedback::DiskReset);

    // Now the stale gen 1 AddMount reply arrives.
    let mut stale_reply = gen1;
    stale_reply.config.mounts =
        vec![crate::model::sandbox::SandboxMount { host_path: "/tmp/proj".into(), guest_name: "proj".into() }];
    stale_reply.state_rev = 2;
    w.on_sandbox(SandboxNotice::Mounted { state: Box::new(stale_reply), host_path: "/tmp/proj".into() });
    assert_eq!(w.sandbox.generation, Some(2));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::DiskReset),
        "stale mount reply from gen 1 must not overwrite gen 2 feedback"
    );
}

#[test]
fn cached_sandbox_id_guards_clipboard_without_reclassifying_ordinary_machine() {
    let ordinary = MachineId::new("1111111111111111");
    let mut saved = super::super::sandbox::tests::test_workspace().saved();
    saved.window.sandbox_id = Some(ordinary.as_str().to_owned());
    let mut w = Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        Some(saved),
        "host".into(),
        None,
    );
    w.on_machines(vec![yori_client::Machine {
        name: "ordinary-server".into(),
        fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
        addresses: vec!["10.0.0.9:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: false,
    }]);
    assert!(
        w.is_sandbox_machine(&ordinary),
        "cached sandbox_id must conservatively block OSC 52 until authoritative watch clears it"
    );
    assert!(
        !w.machines.get(&ordinary).unwrap().is_sandbox,
        "stale cached sandbox_id must NOT reclassify an ordinary MachineList entry as a sandbox"
    );
    assert!(w.machines.sandbox_id.is_none());

    // Open a pane on `ordinary` while cached `verified_id` restricts clipboard, then clear cache
    // via an authoritative Off snapshot with no generation; existing pane clipboard must unlock.
    w.setup.clipboard_writes = true;
    {
        let m = w.machines.get_mut(&ordinary).unwrap();
        (m.reach, m.listed) = (crate::model::machines::Reach::Local, true);
    }
    w.machines.set_star(&ordinary);
    w.new_session(crate::model::run::Run::Shell).unwrap();
    let pid = *w.panes.keys().next().expect("pane opened on ordinary machine");
    assert!(!w.panes.get(&pid).unwrap().clipboard_writes_enabled());
    let mut off = super::super::sandbox::tests::running_state("");
    off.phase = SandboxPhase::Off;
    off.generation = None;
    off.state_rev = 1;
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    assert!(w.sandbox.verified_id.is_none());
    assert!(
        w.panes.get(&pid).unwrap().clipboard_writes_enabled(),
        "existing pane clipboard writes must re-enable once stale cached verified_id clears"
    );
}

#[test]
fn discarded_mount_before_reconnect_snapshot_survives_cleared_operation_baseline() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running("1111111111111111");
    gen1.generation = Some(1);
    gen1.state_rev = 1;
    gen1.last_operation =
        Some(crate::model::sandbox::OperationOutcome { id: 1, kind: SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    w.on_sandbox(SandboxNotice::Disconnected);
    // Discarded arrives BEFORE the replacement daemon's first snapshot (which has last_operation: None).
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::MountTargetChanged));

    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut fresh = running("1111111111111111");
    fresh.generation = Some(1);
    fresh.state_rev = 1;
    fresh.last_operation = None;
    w.on_sandbox(SandboxNotice::State(Box::new(fresh)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::MountTargetChanged),
        "discarded mount feedback must survive a reconnect snapshot with last_operation: None"
    );

    // Transient watch Unavailable error while canonicalizing must not swallow Discarded feedback after recovery.
    let target2 = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj2".into(), target2);
    w.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("daemon restarting".into())));
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    w.on_sandbox(SandboxNotice::Connected(3, 3));
    let mut recovered = running("1111111111111111");
    recovered.generation = Some(1);
    recovered.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(recovered)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::MountTargetChanged),
        "discarded mount feedback must surface once transient Unavailable error clears"
    );

    // Discarded arriving AFTER reconnect while a daemon problem is displayed must surface once that problem clears.
    let target3 = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj3".into(), target3);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(4, 4));
    let mut with_problem = running("1111111111111111");
    with_problem.generation = Some(1);
    with_problem.state_rev = 3;
    with_problem.problems = vec!["mount check failed".into()];
    w.on_sandbox(SandboxNotice::State(Box::new(with_problem)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount check failed".into())));
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    let mut cleared = running("1111111111111111");
    cleared.generation = Some(1);
    cleared.state_rev = 4;
    w.on_sandbox(SandboxNotice::State(Box::new(cleared)));
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::MountTargetChanged),
        "discarded mount feedback hidden behind active daemon problem must surface once problem clears"
    );
}

#[test]
fn discarded_mount_after_reconnect_surfaces_target_changed_feedback() {
    let mut w = super::super::sandbox::tests::test_workspace();
    let running = |fp: &str| super::super::sandbox::tests::running_state(fp);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut gen1 = running("1111111111111111");
    gen1.generation = Some(1);
    gen1.state_rev = 1;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1.clone())));

    let target = w.sandbox_mount_target().unwrap();
    w.submit_sandbox_mount_for("/tmp/proj".into(), target);
    assert_eq!(w.sandbox.pending_rpcs, 1);

    // Disconnect moves pending_rpcs into stale_pending_rpcs, then reconnect snapshot clears Reconnecting.
    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.stale_pending_rpcs, 1);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    let mut gen1_after = gen1;
    gen1_after.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(gen1_after)));
    assert_eq!(w.sandbox.feedback, None);

    // Bridge worker finishes canonicalize_detached on old epoch and reports Discarded.
    w.on_sandbox(SandboxNotice::Discarded(SandboxFeedback::MountTargetChanged));
    assert_eq!(w.sandbox.stale_pending_rpcs, 0);
    assert_eq!(
        w.sandbox.feedback,
        Some(SandboxFeedback::MountTargetChanged),
        "user must be told to retry when mount request was discarded before dispatch"
    );
}
