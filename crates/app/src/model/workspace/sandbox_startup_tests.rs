use super::*;
use crate::model::sandbox::HostVisibility;

#[test]
fn problems_surface_even_when_last_operation_was_already_seen_and_on_machines_enforces_osc52() {
    let mut w = tests::test_workspace();
    w.setup.clipboard_writes = true;
    let mut state = tests::running_state("2222222222222222");
    state.last_operation =
        Some(OperationOutcome { id: 3, kind: crate::model::sandbox::SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(state.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Running));

    // Subsequent snapshot with the same seen operation ID but a new problem surfaces the problem.
    state.problems = vec!["disk image needs recovery".into()];
    state.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(state.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("disk image needs recovery".into())));

    // Updated problem replaces the previous problem, and clearing problems clears feedback.
    state.problems = vec!["different diagnostic".into()];
    state.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(state.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("different diagnostic".into())));

    state.problems.clear();
    state.state_rev = 4;
    w.on_sandbox(SandboxNotice::State(Box::new(state)));
    assert_eq!(w.sandbox.feedback, None);

    // Unavailable surfaces the reason, unblocks initial_loaded restore, and clears once a snapshot arrives.
    w.sandbox.initial_loaded = false;
    w.sandbox.snapshot_received = false;
    w.sandbox.last_authoritative = None;
    w.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert!(w.sandbox.initial_loaded);
    assert!(w.sandbox.supported);
    assert_eq!(w.sandbox.phase, SandboxPhase::Error);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("daemon restarting".into())));
    let mut recovered = tests::running_state("2222222222222222");
    recovered.state_rev = 5;
    w.on_sandbox(SandboxNotice::State(Box::new(recovered)));
    assert_eq!(w.sandbox.phase, SandboxPhase::Running);
    assert_eq!(w.sandbox.feedback, None);

    // A daemon-classified sandbox machine arriving via on_machines enforces OSC 52 guard.
    let remote_sb = MachineId::new("3333333333333333");
    assert!(w.screen_setup_for(&remote_sb).clipboard_writes);
    w.on_machines(vec![yori_client::Machine {
        name: "Remote Sandbox".into(),
        fingerprint: yori_client::Fingerprint::parse("3333333333333333").unwrap(),
        addresses: vec!["10.0.0.9:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: true,
    }]);
    assert!(!w.screen_setup_for(&remote_sb).clipboard_writes);
}

#[test]
fn mounted_feedback_matches_requested_host_path_under_concurrent_mount() {
    let mut w = tests::test_workspace();
    let initial = tests::running_state("2222222222222222");
    w.on_sandbox(SandboxNotice::State(Box::new(initial)));
    w.submit_sandbox_mount(PathBuf::from("/Users/alice/mine"));

    let mut updated = tests::running_state("2222222222222222");
    updated.state_rev = 2;
    updated.config.mounts = vec![
        yori_client::sandbox::Mount { host_path: "/Users/alice/other".into(), guest_name: "other".into() },
        yori_client::sandbox::Mount { host_path: "/Users/alice/mine".into(), guest_name: "mine".into() },
    ];
    w.on_sandbox(SandboxNotice::Mounted { state: Box::new(updated), host_path: PathBuf::from("/Users/alice/mine") });
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Mounted { guest_name: "mine".into() }));
}

fn sandbox_only_startup_workspace() -> super::super::tests::T {
    let mut w = super::super::tests::connected(None, vec![]);
    w.restored = false;
    w.layout = crate::model::layout::Layout::new();
    w.strip = Default::default();
    w.panes.clear();
    w.sandbox.supported = true;
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.sandbox.initial_loaded = false;
    w.sandbox.snapshot_received = false;
    w
}

#[test]
fn deferred_default_shell_resolves_on_terminal_watch_failure_and_waits_for_sandbox_reach() {
    // Case 1: terminal WatchStopped unblocks default shell on host instead of staying empty.
    let mut w1 = sandbox_only_startup_workspace();
    w1.on_sandbox(SandboxNotice::WatchStopped("refused".into()));
    assert!(w1.restored);
    assert!(!w1.sandbox.deferred_default_shell);
    assert!(!w1.panes.is_empty(), "terminal watch failure must open fallback shell");

    // Case 2: Running snapshot arrives before sandbox machine is listed/reachable.
    let mut w2 = sandbox_only_startup_workspace();
    w2.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert!(w2.restored && w2.sandbox.deferred_default_shell && w2.panes.is_empty());

    let sb_id = MachineId::new("2222222222222222");
    w2.on_sandbox(SandboxNotice::State(Box::new(tests::running_state("2222222222222222"))));
    assert!(w2.sandbox.deferred_default_shell && w2.panes.is_empty());

    w2.on_machines(vec![yori_client::Machine {
        name: "Mac Sandbox".into(),
        fingerprint: yori_client::Fingerprint::parse("2222222222222222").unwrap(),
        addresses: vec!["127.0.0.1:41234".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: true,
    }]);
    assert!(w2.sandbox.deferred_default_shell && w2.panes.is_empty());

    w2.on_machine_reach(&sb_id, crate::model::machines::Reach::Local);
    w2.on_machine_sessions(&sb_id, vec![]);
    assert!(!w2.sandbox.deferred_default_shell);
    assert_eq!(w2.panes.values().next().map(|p| &p.machine), Some(&sb_id));

    // Case 3: switching visibility to Both while deferred opens host shell immediately.
    let mut w3 = sandbox_only_startup_workspace();
    w3.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert!(w3.sandbox.deferred_default_shell);
    w3.press_sandbox(crate::model::sandbox::SandboxHit::Visibility(HostVisibility::Both));
    assert!(!w3.sandbox.deferred_default_shell);
    assert!(!w3.panes.is_empty(), "switching to Both must open deferred host shell immediately");

    // Case 4: Starting snapshot under SandboxOnly keeps shell deferred until Running.
    let mut w4 = sandbox_only_startup_workspace();
    let mut starting = tests::running_state("");
    starting.phase = SandboxPhase::Starting;
    w4.on_sandbox(SandboxNotice::State(Box::new(starting)));
    assert!(w4.restored && w4.sandbox.deferred_default_shell && w4.panes.is_empty());

    // Case 5: failed optimistic Start rollback under SandboxOnly retries deferred shell.
    let mut w5 = sandbox_only_startup_workspace();
    let mut off = tests::running_state("");
    off.phase = SandboxPhase::Off;
    off.config.enabled = false;
    w5.on_sandbox(SandboxNotice::State(Box::new(off)));
    w5.panes.clear();
    w5.layout = crate::model::layout::Layout::new();
    w5.sandbox.deferred_default_shell = true;
    w5.press_sandbox(crate::model::sandbox::SandboxHit::StartOrStop);
    assert_eq!(w5.sandbox.phase, SandboxPhase::Starting);
    w5.on_sandbox(SandboxNotice::Failed("start refused".into()));
    assert!(!w5.sandbox.deferred_default_shell);
    assert!(!w5.panes.is_empty(), "rollback to Off must retry deferred default shell");

    // Case 6: transient connection loss preserves deferred shell until local connection serves again.
    let mut w6 = sandbox_only_startup_workspace();
    w6.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    w6.on_local_connection(yori_client::Connection::Lost);
    w6.press_sandbox(crate::model::sandbox::SandboxHit::Visibility(HostVisibility::Both));
    assert!(w6.sandbox.deferred_default_shell, "lost connection must keep deferred shell pending");
    assert!(w6.panes.is_empty());
    w6.on_local_connection(yori_client::Connection::Serving { nth: 2 });
    assert!(!w6.sandbox.deferred_default_shell);
    assert!(!w6.panes.is_empty(), "reconnected local daemon must open preserved deferred shell");
}

#[test]
fn confirm_reset_clears_on_generation_change_and_rejects_stale_clicks() {
    let mut w = tests::test_workspace();
    let mut gen1 = tests::running_state("2222222222222222");
    gen1.generation = Some(1);
    w.on_sandbox(SandboxNotice::State(Box::new(gen1)));
    w.press_sandbox(crate::model::sandbox::SandboxHit::AskReset);
    assert!(w.sandbox.confirm_reset);

    // An external generation change dismisses the stale confirmation prompt,
    // and a stale ConfirmReset click from the previous frame is rejected.
    let mut gen2 = tests::running_state("3333333333333333");
    gen2.generation = Some(2);
    gen2.state_rev = 2;
    w.on_sandbox(SandboxNotice::State(Box::new(gen2)));
    assert!(!w.sandbox.confirm_reset, "generation change must clear confirm_reset");
    let effects_before = w.effects.len();
    w.press_sandbox(crate::model::sandbox::SandboxHit::ConfirmReset);
    assert_eq!(w.effects.len(), effects_before, "stale ConfirmReset after invalidation must be rejected");

    // Re-opening and confirming binds ResetDisk to generation 2.
    w.press_sandbox(crate::model::sandbox::SandboxHit::AskReset);
    w.press_sandbox(crate::model::sandbox::SandboxHit::ConfirmReset);
    assert!(matches!(
        w.effects.last(),
        Some(crate::model::workspace::Effect::Sandbox(crate::model::sandbox::SandboxEffect::ResetDisk {
            expected_generation: Some(2)
        }))
    ));

    // Disconnect invalidates mutation readiness until a fresh snapshot arrives.
    w.on_sandbox(SandboxNotice::Settled(None));
    w.on_sandbox(SandboxNotice::Unavailable("disconnected from daemon".into()));
    assert!(!w.sandbox.snapshot_received);
    let effects_after_disconnect = w.effects.len();
    w.press_sandbox(crate::model::sandbox::SandboxHit::StartOrStop);
    assert_eq!(w.effects.len(), effects_after_disconnect, "mutations must stay disabled until new snapshot arrives");
}
