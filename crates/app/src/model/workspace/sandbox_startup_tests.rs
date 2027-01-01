use super::*;
use crate::model::sandbox::HostVisibility;

#[test]
fn problems_surface_even_when_last_operation_was_already_seen_and_on_machines_enforces_osc52() {
    let mut w = tests::test_workspace();
    w.win_mut().screen_setup.clipboard_writes = true;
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

    // Cached/remote machines keep OSC 52 clipboard writes disabled until authoritative MachineList arrives.
    let (remote_sb, remote_normal) = (MachineId::new("3333333333333333"), MachineId::new("4444444444444444"));
    assert!(!w.screen_setup_for(&remote_sb).clipboard_writes && !w.screen_setup_for(&remote_normal).clipboard_writes);
    let mk = |name: &str, fp: &str, addr: &str, is_sandbox: bool| yori_client::Machine {
        name: name.into(),
        fingerprint: yori_client::Fingerprint::parse(fp).unwrap(),
        addresses: vec![addr.into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox,
    };
    w.on_machines(vec![
        mk("Remote Sandbox", "3333333333333333", "10.0.0.9:4710", true),
        mk("Remote Server", "4444444444444444", "10.0.0.10:4710", false),
    ]);
    assert!(!w.screen_setup_for(&remote_sb).clipboard_writes && w.screen_setup_for(&remote_normal).clipboard_writes);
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
    w.panes = Default::default();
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
    w1.on_sandbox(SandboxNotice::WatchStopped(Some("refused".into())));
    assert!(w1.restored);
    assert!(!w1.sandbox.deferred_default_shell);
    assert!(w1.panes.values().next().is_some(), "terminal watch failure must open fallback shell");

    // Case 2: Running snapshot arrives before sandbox machine is listed/reachable.
    let mut w2 = sandbox_only_startup_workspace();
    w2.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert!(w2.restored && w2.sandbox.deferred_default_shell && w2.panes.values().next().is_none());

    let sb_id = MachineId::new("2222222222222222");
    w2.on_sandbox(SandboxNotice::State(Box::new(tests::running_state("2222222222222222"))));
    assert!(w2.sandbox.deferred_default_shell && w2.panes.values().next().is_none());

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
    assert!(w2.sandbox.deferred_default_shell && w2.panes.values().next().is_none());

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
    assert!(w3.panes.values().next().is_some(), "switching to Both must open deferred host shell immediately");

    // Case 4: Starting snapshot under SandboxOnly keeps shell deferred until Running.
    let mut w4 = sandbox_only_startup_workspace();
    let mut starting = tests::running_state("");
    starting.phase = SandboxPhase::Starting;
    w4.on_sandbox(SandboxNotice::State(Box::new(starting)));
    assert!(w4.restored && w4.sandbox.deferred_default_shell && w4.panes.values().next().is_none());

    // Case 5: failed optimistic Start rollback under SandboxOnly retries deferred shell.
    let mut w5 = sandbox_only_startup_workspace();
    let mut off = tests::running_state("");
    off.phase = SandboxPhase::Off;
    off.config.enabled = false;
    w5.on_sandbox(SandboxNotice::State(Box::new(off)));
    w5.panes = Default::default();
    w5.layout = crate::model::layout::Layout::new();
    w5.sandbox.deferred_default_shell = true;
    w5.press_sandbox(crate::model::sandbox::SandboxHit::Start);
    assert_eq!(w5.sandbox.phase, SandboxPhase::Starting);
    w5.on_sandbox(SandboxNotice::Failed("start refused".into()));
    assert!(!w5.sandbox.deferred_default_shell);
    assert!(w5.panes.values().next().is_some(), "rollback to Off must retry deferred default shell");

    // Case 6: transient connection loss preserves deferred shell until local connection serves again.
    let mut w6 = sandbox_only_startup_workspace();
    w6.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    w6.on_local_connection(yori_client::Connection::Lost);
    w6.press_sandbox(crate::model::sandbox::SandboxHit::Visibility(HostVisibility::Both));
    assert!(w6.sandbox.deferred_default_shell, "lost connection must keep deferred shell pending");
    assert!(w6.panes.values().next().is_none());
    w6.on_local_connection(yori_client::Connection::Serving { nth: 2 });
    assert!(!w6.sandbox.deferred_default_shell);
    assert!(w6.panes.values().next().is_some(), "reconnected local daemon must open preserved deferred shell");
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
        Some(crate::model::workspace::Effect::Sandbox(
            _,
            crate::model::sandbox::SandboxEffect::ResetDisk { expected_generation: Some(2) },
        ))
    ));
}

#[test]
fn disconnect_discards_stale_rpc_replies_and_watch_stopped_restores_host_routing() {
    let mut w = tests::test_workspace();
    let mut s1 = tests::running_state("3333333333333333");
    s1.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(s1)));
    w.submit_sandbox_clone(PathBuf::from("/Users/alice/app"));
    let mut s2 = tests::running_state("3333333333333333");
    s2.state_rev = 4;
    w.on_sandbox(SandboxNotice::State(Box::new(s2)));
    w.on_sandbox(SandboxNotice::Unavailable("disconnected from daemon".into()));
    assert_eq!(w.sandbox.pending_rpcs, 0, "disconnect must not block reconnect snapshots behind stale RPCs");
    // Fresh reconnect snapshot with reset state_rev=1 arrives BEFORE stale pre-disconnect reply drains.
    let mut reconnected = tests::running_state("3333333333333333");
    reconnected.state_rev = 1;
    reconnected.last_operation =
        Some(OperationOutcome { id: 1, kind: crate::model::sandbox::SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(reconnected)));
    assert!(w.sandbox.snapshot_received, "restarted daemon's state_rev=1 snapshot must restore readiness");
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Running));
    // Stale pre-disconnect Cloned reply arriving after reconnect is discarded silently.
    w.on_sandbox(SandboxNotice::Cloned(Err("disconnected".into()), None, None));
    assert!(w.sandbox.snapshot_received);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Running));

    // Equal-ID different operation outcome after daemon restart updates feedback,
    // and interrupted optimistic Stopping rolls back to last authoritative phase on disconnect.
    w.press_sandbox(crate::model::sandbox::SandboxHit::Stop);
    assert_eq!(w.sandbox.phase, SandboxPhase::Stopping);
    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.phase, SandboxPhase::Running, "transient disconnect must roll back optimistic Stopping");
    assert!(!w.sandbox.busy && w.sandbox.progress.is_none(), "disconnect clears stale busy/progress");
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));
    let mut restarted = tests::running_state("3333333333333333");
    restarted.phase = SandboxPhase::Off;
    restarted.config.enabled = false;
    restarted.state_rev = 1;
    restarted.last_operation =
        Some(OperationOutcome { id: 1, kind: crate::model::sandbox::SandboxOperation::Stop, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(restarted)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Stopped));
    // Stale pre-disconnect Stop dropped by the FIFO bridge worker is discarded silently.
    w.on_sandbox(SandboxNotice::Failed(String::new()));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Stopped));

    // Accepted lifecycle action ignores an earlier idle snapshot until watch catches up to op_id.
    w.press_sandbox(crate::model::sandbox::SandboxHit::Start);
    w.on_sandbox(SandboxNotice::Accepted(2));
    let mut stale_idle = tests::running_state("3333333333333333");
    stale_idle.phase = SandboxPhase::Off;
    stale_idle.busy = false;
    stale_idle.state_rev = 2;
    stale_idle.last_operation =
        Some(OperationOutcome { id: 1, kind: crate::model::sandbox::SandboxOperation::Stop, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(stale_idle)));
    assert!(w.sandbox.busy, "pre-action idle snapshot must not clear optimistic busy before op 2 arrives");
    let mut acked = tests::running_state("3333333333333333");
    acked.state_rev = 3;
    acked.last_operation =
        Some(OperationOutcome { id: 2, kind: crate::model::sandbox::SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::State(Box::new(acked)));
    assert!(!w.sandbox.busy && w.sandbox.phase == SandboxPhase::Running);
}

#[test]
fn watch_stopped_restores_host_routing_and_newer_problem_replaces_stale_op_error() {
    let mut w = tests::test_workspace();
    // Terminal WatchStopped after Running restores host routing while keeping verified_id for OSC 52.
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    let mut s3 = tests::running_state("3333333333333333");
    s3.state_rev = 5;
    w.on_sandbox(SandboxNotice::State(Box::new(s3)));
    assert!(w.sandbox.hides_local());
    w.on_sandbox(SandboxNotice::WatchStopped(None));
    assert!(!w.sandbox.hides_local(), "terminal watch failure must release SandboxOnly host hiding");
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::WatchStopped));
    assert_eq!(w.sandbox.verified_id, Some(MachineId::new("3333333333333333")));

    // Newer daemon problem replaces an obsolete operation Error in feedback.
    let mut s4 = tests::running_state("3333333333333333");
    s4.state_rev = 6;
    s4.last_operation = Some(OperationOutcome {
        id: 9,
        kind: crate::model::sandbox::SandboxOperation::Start,
        ok: false,
        error: Some("stale op error".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(s4)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("stale op error".into())));
    let mut s5 = tests::running_state("3333333333333333");
    s5.state_rev = 7;
    s5.problems = vec!["mount '/tmp/gone' missing".into()];
    w.on_sandbox(SandboxNotice::State(Box::new(s5)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount '/tmp/gone' missing".into())));

    // Unsupported invalidates obsolete snapshot so a later Disconnected never restores Running.
    w.on_sandbox(SandboxNotice::Unsupported("older daemon".into()));
    assert!(!w.sandbox.supported);
    assert_eq!(w.sandbox.verified_id, Some(MachineId::new("3333333333333333")));
    w.on_sandbox(SandboxNotice::Disconnected);
    assert!(!w.sandbox.supported);
    assert_eq!(w.sandbox.phase, SandboxPhase::Error);
    assert!(!w.sandbox.hides_local());
}

#[test]
fn restart_and_unverified_running_defer_startup_and_watch_stopped_clears_rollback() {
    // Stopping during a Restart keeps SandboxOnly startup shell deferred until Running.
    let mut r = tests::test_workspace();
    r.sandbox.visibility = HostVisibility::SandboxOnly;
    r.sandbox.deferred_default_shell = true;
    let mut restarting = tests::running_state("3333333333333333");
    restarting.phase = SandboxPhase::Stopping;
    restarting.busy = true;
    restarting.active_operation =
        Some(yori_client::sandbox::ActiveOperation { id: 10, kind: crate::model::sandbox::SandboxOperation::Restart });
    r.on_sandbox(SandboxNotice::State(Box::new(restarting)));
    assert!(r.should_defer_default_shell(), "Restart Stopping transition must keep startup shell deferred");
    assert!(r.sandbox.deferred_default_shell);

    // A Running snapshot on a new generation with empty verified_fingerprint must NOT
    // hide local or route to the previous generation's cached verified_id.
    let mut g = tests::test_workspace();
    g.sandbox.visibility = HostVisibility::SandboxOnly;
    g.on_sandbox(SandboxNotice::State(Box::new(tests::running_state("3333333333333333"))));
    assert!(g.sandbox.hides_local());
    let mut unverified_gen2 = tests::running_state("");
    unverified_gen2.generation = Some(2);
    unverified_gen2.state_rev = 2;
    g.on_sandbox(SandboxNotice::State(Box::new(unverified_gen2)));
    assert!(!g.sandbox.hides_local(), "empty verified_fingerprint must not reuse old generation for routing");
    assert!(g.should_defer_default_shell(), "enabled Running VM without live verified id must keep startup deferred");
    assert_eq!(g.sandbox.verified_id, Some(MachineId::new("3333333333333333")));

    // WatchStopped invalidates last_authoritative so a later Disconnected never revives Running.
    let mut t = tests::test_workspace();
    t.sandbox.visibility = HostVisibility::SandboxOnly;
    t.on_sandbox(SandboxNotice::State(Box::new(tests::running_state("3333333333333333"))));
    assert!(t.sandbox.hides_local());
    t.on_sandbox(SandboxNotice::WatchStopped(Some("refused".into())));
    assert!(!t.sandbox.hides_local());
    t.on_sandbox(SandboxNotice::Disconnected);
    assert!(!t.sandbox.hides_local(), "Disconnected after WatchStopped must not revive obsolete Running state");
    assert_eq!(t.sandbox.phase, SandboxPhase::Error);
    assert_eq!(t.sandbox.verified_id, Some(MachineId::new("3333333333333333")));

    // Optimistic Stop while SandboxOnly startup is deferred keeps deferral until daemon settles.
    let mut o = tests::test_workspace();
    o.sandbox.visibility = HostVisibility::SandboxOnly;
    o.sandbox.deferred_default_shell = true;
    o.on_sandbox(SandboxNotice::State(Box::new(tests::running_state("3333333333333333"))));
    o.press_sandbox(crate::model::sandbox::SandboxHit::Stop);
    assert!(o.should_defer_default_shell(), "in-flight optimistic Stop must not open a host shell prematurely");

    // Unknown daemon phase refuses phase-dependent Start/Stop/Restart actions and defers SandboxOnly startup.
    let mut u = tests::test_workspace();
    u.sandbox.visibility = HostVisibility::SandboxOnly;
    let mut unk = tests::running_state("3333333333333333");
    unk.phase = SandboxPhase::Unknown;
    u.on_sandbox(SandboxNotice::State(Box::new(unk)));
    assert!(u.should_defer_default_shell(), "enabled Unknown phase must defer SandboxOnly startup");
    let before_effects = u.effects.len();
    u.press_sandbox(crate::model::sandbox::SandboxHit::Start);
    u.press_sandbox(crate::model::sandbox::SandboxHit::Stop);
    u.press_sandbox(crate::model::sandbox::SandboxHit::Restart);
    assert_eq!(u.effects.len(), before_effects);
}

#[test]
fn acknowledged_active_start_while_off_or_image_missing_keeps_sandbox_only_blocked() {
    use crate::model::sandbox::SandboxOperation;
    use yori_client::sandbox::ActiveOperation;

    for phase in [SandboxPhase::Off, SandboxPhase::ImageMissing] {
        let mut w = tests::test_workspace();
        w.sandbox.visibility = HostVisibility::SandboxOnly;
        w.sandbox.deferred_default_shell = true;
        w.on_sandbox(SandboxNotice::Connected(1, 1));
        let mut initial = tests::running_state("");
        initial.phase = phase;
        initial.config.enabled = false;
        initial.state_rev = 1;
        w.on_sandbox(SandboxNotice::State(Box::new(initial.clone())));

        w.press_sandbox(crate::model::sandbox::SandboxHit::Start);
        w.on_sandbox(SandboxNotice::Accepted(10));
        let mut preparing = initial;
        preparing.busy = true;
        preparing.active_operation = Some(ActiveOperation { id: 10, kind: SandboxOperation::Start });
        preparing.state_rev = 2;
        w.on_sandbox(SandboxNotice::State(Box::new(preparing)));

        assert_eq!(w.sandbox.pending_operation_id, None, "snapshot acknowledged operation");
        assert!(w.should_defer_default_shell(), "{phase:?} with active Start must keep default shell deferred");
        assert!(w.machines.starred_now().is_err(), "{phase:?} with active Start must keep host launches blocked");
    }
}
