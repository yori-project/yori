use super::*;

#[test]
fn hides_local_only_when_supported_enabled_running_verified_and_sandbox_only() {
    let mut m = SandboxModel { supported: true, ..SandboxModel::default() };
    assert!(!m.hides_local());
    assert!(!m.is_expanded());
    m.config.enabled = true;
    assert!(m.is_expanded());
    assert!(!m.hides_local());
    m.visibility = HostVisibility::SandboxOnly;
    assert!(!m.hides_local());
    m.phase = SandboxPhase::Running;
    m.verified_id = Some(MachineId::new("2222222222222222"));
    assert!(!m.hides_local(), "cached verified_id alone must not hide local without live_verified_id");
    m.live_verified_id = Some(MachineId::new("2222222222222222"));
    assert!(m.hides_local());
    m.config.enabled = false;
    assert!(!m.hides_local());
}

#[test]
fn migrates_legacy_visibility_and_reads_persisted_identity_for_immediate_guardrails() {
    let root = std::env::temp_dir().join(format!("yori-app-sb-mig-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = crate::paths::Paths {
        yori_home: root.join("home"),
        app_home: root.join("app"),
        config: root.join("cfg"),
        home: Some(root.clone()),
    };
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::create_dir_all(paths.app_home.join("sandbox/default")).unwrap();
    std::fs::write(paths.config.join("sandbox.toml"), "visibility = \"sandbox_only\"\n").unwrap();
    std::fs::write(
        paths.app_home.join("sandbox/default/state.json"),
        r#"{"fingerprint":"0123456789abcdef","public_key":"test"}"#,
    )
    .unwrap();

    // Pre-Phase-1 layout (saved_visibility: None, saved_id: None) migrates both.
    let m = SandboxModel::load_initial_from(None, None, &paths);
    assert_eq!(m.visibility, HostVisibility::SandboxOnly);
    assert!(m.visibility_explicit);
    assert_eq!(m.verified_id, Some(MachineId::new("0123456789abcdef")));

    // Explicit "both" in layout.json is never overridden by legacy sandbox.toml.
    let explicit_both = SandboxModel::load_initial_from(Some(&OrUnknown::Known(HostVisibility::Both)), None, &paths);
    assert_eq!(explicit_both.visibility, HostVisibility::Both);
    assert!(explicit_both.visibility_explicit);

    // Unknown future value is NOT replaced by legacy sandbox.toml and stays
    // non-explicit so `carry_window` preserves it verbatim across saves.
    let unknown_vis = SandboxModel::load_initial_from(Some(&OrUnknown::Unknown("future_mode".into())), None, &paths);
    assert_eq!(unknown_vis.visibility, HostVisibility::Both);
    assert!(!unknown_vis.visibility_explicit);

    // Daemon-private active.json is NOT parsed directly by yori-app; legacy
    // app-owned state.json remains the only startup fallback when layout.json
    // has not cached a verified ID yet.
    std::fs::create_dir_all(paths.yori_home.join("sandbox/instances/default/gen-2")).unwrap();
    std::fs::write(paths.yori_home.join("sandbox/instances/default/active.json"), r#"{"active_generation":2}"#)
        .unwrap();
    std::fs::write(
        paths.yori_home.join("sandbox/instances/default/gen-2/identity.json"),
        r#"{"generation":2,"fingerprint":"fedcba9876543210","public_key":"test"}"#,
    )
    .unwrap();
    let from_legacy_only = SandboxModel::load_initial_from(Some(&OrUnknown::Known(HostVisibility::Both)), None, &paths);
    assert_eq!(from_legacy_only.verified_id, Some(MachineId::new("0123456789abcdef")));

    // Explicit empty saved_id ("") marks an authoritative cleared sandbox and
    // must NOT re-import the old legacy state.json fingerprint.
    let cleared = SandboxModel::load_initial_from(Some(&OrUnknown::Known(HostVisibility::Both)), Some(""), &paths);
    assert_eq!(cleared.verified_id, None);
    assert!(cleared.id_authoritative);

    let _ = std::fs::remove_dir_all(&root);
}

fn running_test_state(rev: u64) -> SandboxState {
    SandboxState {
        supported: true,
        recipe: SandboxRecipe::MacOsVirtualization,
        phase: SandboxPhase::Running,
        generation: Some(1),
        verified_fingerprint: "1111111111111111".into(),
        verified_public_key: "yori-key-1".into(),
        state_rev: rev,
        ..SandboxState::default()
    }
}

#[test]
fn blank_rpc_failure_keeps_connection_healthy_and_clone_disconnect_invalidates_only_current() {
    use crate::model::keymap::{Keymap, Platform};
    use crate::model::workspace::Workspace;
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "host".into(), None);
    w.on_sandbox(SandboxNotice::Connected(7, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(1))));

    w.press_sandbox(SandboxHit::Network(NetworkMode::Offline));
    w.on_sandbox(SandboxNotice::Failed(String::new()));
    assert_eq!(w.sandbox.connection_epoch, 7);
    assert!(w.sandbox.snapshot_received);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::OperationFailed));

    w.press_sandbox(SandboxHit::Network(NetworkMode::Offline));
    w.on_sandbox(SandboxNotice::RpcDisconnected(None));
    assert_eq!(w.sandbox.connection_epoch, 0);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));

    w.on_sandbox(SandboxNotice::Connected(8, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(2))));
    let target = w.sandbox_clone_target().unwrap();
    w.submit_sandbox_clone_for("/tmp/repo".into(), target);
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::CloneOutcomeUnknown)));
    assert_eq!(w.sandbox.connection_epoch, 0);
    assert!(!w.sandbox.snapshot_received && w.sandbox.live_verified_id.is_none());
    w.on_sandbox(SandboxNotice::Connected(9, 3));
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(3))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));

    let target2 = w.sandbox_clone_target().unwrap();
    w.submit_sandbox_clone_for("/tmp/repo2".into(), target2);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(10, 4));
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(4))));
    w.on_sandbox(SandboxNotice::RpcDisconnected(Some(SandboxFeedback::CloneOutcomeUnknown)));
    assert_eq!(w.sandbox.connection_epoch, 10);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::CloneOutcomeUnknown));
}

#[test]
fn non_mutating_clicks_and_transient_disconnects_preserve_sandbox_diagnostics() {
    use crate::model::keymap::{Keymap, Platform};
    use crate::model::workspace::Workspace;
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "host".into(), None);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut st = running_test_state(1);
    st.config.network = NetworkMode::Internet;
    st.problems = vec!["mount '/tmp/gone' missing".into()];
    st.last_operation = Some(OperationOutcome {
        id: 5,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("image verification failed".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(st.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount '/tmp/gone' missing".into())));

    // Opening/cancelling reset confirmation or clicking the already-selected network mode must not drop diagnostics.
    w.press_sandbox(SandboxHit::AskReset);
    w.press_sandbox(SandboxHit::CancelReset);
    w.press_sandbox(SandboxHit::Network(NetworkMode::Internet));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount '/tmp/gone' missing".into())));

    // Clearing the mount problem restores the deferred failed-start error, which also survives a transient disconnect.
    st.state_rev = 2;
    st.problems.clear();
    w.on_sandbox(SandboxNotice::State(Box::new(st.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("image verification failed".into())));

    w.on_sandbox(SandboxNotice::Disconnected);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Reconnecting));
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    st.state_rev = 3;
    w.on_sandbox(SandboxNotice::State(Box::new(st)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("image verification failed".into())));
}

#[test]
fn stale_clone_error_ignored_during_newer_clone_and_stale_picker_preserves_lifecycle_error() {
    use crate::model::keymap::{Keymap, Platform};
    use crate::model::workspace::Workspace;
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "host".into(), None);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(1))));

    // Clone A disconnects, reconnects, user starts Clone B, then stale Clone A fails before B succeeds.
    let t1 = w.sandbox_clone_target().unwrap();
    w.submit_sandbox_clone_for("/tmp/a".into(), t1);
    w.on_sandbox(SandboxNotice::Disconnected);
    w.on_sandbox(SandboxNotice::Connected(2, 2));
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(2))));
    let t2 = w.sandbox_clone_target().unwrap();
    w.submit_sandbox_clone_for("/tmp/b".into(), t2.clone());
    w.on_sandbox(SandboxNotice::Cloned(Err("stale clone A error".into()), Some(1), Some(t2.verified_key.clone())));
    assert_eq!(w.sandbox.feedback, None, "superseded stale clone failure must not mask pending clone B");
    w.on_sandbox(SandboxNotice::Cloned(
        Ok(SandboxCloned { guest_path: "/home/yori/projects/b".into(), method: "git".into() }),
        Some(1),
        Some(t2.verified_key),
    ));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Cloned { guest_path: "/home/yori/projects/b".into() }));

    // Open mount picker, receive a failed lifecycle op, then submit stale mount target: op error must stay visible.
    let mount_t = w.sandbox_mount_target().unwrap();
    let mut failed = running_test_state(3);
    failed.generation = Some(2);
    failed.last_operation =
        Some(OperationOutcome { id: 7, kind: SandboxOperation::Start, ok: false, error: Some("disk full".into()) });
    w.on_sandbox(SandboxNotice::State(Box::new(failed)));
    w.submit_sandbox_mount_for("/tmp/proj".into(), mount_t);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("disk full".into())));
    assert_eq!(w.sandbox.pending_discarded_feedback, Some(SandboxFeedback::MountTargetChanged));
}

fn workspace_with_host_pane_and_split_agent() -> (crate::model::workspace::Workspace, crate::model::layout::PaneId) {
    use crate::model::catalog::Installed;
    use crate::model::keymap::{Keymap, Platform};
    use crate::model::quick_actions::{QuickActions, Surfaces, parse};
    use crate::model::workspace::Workspace;
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "host".into(), None);
    let local = w.machines.local_id().clone();
    w.on_this_machine(local.clone(), "host".into());
    w.on_connected();
    w.on_looked(
        &local,
        Ok(Installed { shell: Some("/bin/sh".into()), paths: [("claude".into(), "/usr/bin/claude".into())].into() }),
    );
    let term = yori_client::Terminal {
        id: yori_client::TerminalId::new("t1"),
        session: yori_client::SessionId::new("s1"),
        name: "sh".into(),
        command: "/bin/sh".into(),
        title: None,
        size: yori_client::Size::new(80, 24),
        folder: None,
        state: yori_client::TerminalState::Running,
        driver: None,
        watchers: Vec::new(),
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    };
    w.on_sessions(vec![yori_client::Session {
        id: yori_client::SessionId::new("s1"),
        name: "work".into(),
        terminals: vec![term],
        role: yori_client::Role::Owner,
        shared: false,
        structure: yori_client::Structure::default(),
    }]);
    w.open_terminal(local.as_str(), "s1", "t1").unwrap();
    let host_pane = w.layout.focused().unwrap();
    let parsed = parse(
        "[[action]]\nid = \"split-agent\"\nlabel = \"Split Agent\"\nkind = \"agent\"\nagent = \"favourite\"\nin_pane = \"split-right\"\n\n[surfaces]\ntop_bar = [\"split-agent\", \"builtin:favourite-agent\"]\n",
        &Surfaces::default(),
    )
    .unwrap();
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    (w, host_pane)
}

#[test]
fn quick_action_agent_split_respects_sandbox_only_local_launch_block() {
    use crate::model::catalog::Installed;
    use crate::model::quick_actions::{Placed, Surface};
    use crate::model::workspace::quick_actions::{ActionLook, PressedAt};
    let (mut w, host_pane) = workspace_with_host_pane_and_split_agent();

    // Enter SandboxOnly during a sandbox restart while host pane is focused: agent split must be refused.
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut starting = running_test_state(1);
    starting.phase = SandboxPhase::Starting;
    starting.verified_fingerprint.clear();
    w.on_sandbox(SandboxNotice::State(Box::new(starting)));
    assert!(w.machines.local_launch_blocked());
    let blocked_err = w.run_quick_action(&Placed::Action("split-agent".into()), &PressedAt::TopBar).unwrap_err();
    assert!(blocked_err.to_lowercase().contains("sandbox"), "unexpected refusal: {blocked_err}");
    assert_eq!(w.panes.len(), 1, "blocked host pane must NOT split during sandbox restart");
    assert_eq!(w.layout.focused(), Some(host_pane));

    // When sandbox is online with a different favourite agent (codex vs host's claude), the top-bar
    // favourite-agent button must advertise the sandbox's agent name and icon, not the host's.
    let sb = MachineId::new("2222222222222222");
    w.on_machines(vec![yori_client::Machine {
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
    w.machines.get_mut(&sb).unwrap().reach = crate::model::machines::Reach::Online {
        rtt: std::time::Duration::from_millis(1),
        path: yori_client::Path::Direct { at: "127.0.0.1:41234".parse().unwrap(), lan: true },
    };
    let mut running = running_test_state(2);
    running.config.enabled = true;
    running.verified_fingerprint = sb.as_str().into();
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    assert!(w.sandbox.hides_local());
    assert!(w.machines.local_launch_blocked());
    w.installs.reached(&sb);
    w.on_looked(
        &sb,
        Ok(Installed { shell: Some("/bin/sh".into()), paths: [("codex".into(), "/usr/bin/codex".into())].into() }),
    );
    let fav = w
        .quick_buttons(Surface::TopBar, &PressedAt::TopBar)
        .into_iter()
        .find(|b| b.placed == Placed::FavouriteAgent)
        .expect("favourite-agent button");
    assert_eq!(fav.name, "Start Codex", "top-bar favourite must reflect effective sandbox target");
    assert_eq!(fav.look, ActionLook::Mark(w.catalog.get("codex").unwrap().mark.clone()));

    // Outside SandboxOnly, the exact same split-agent action succeeds and splits the host pane.
    w.sandbox.visibility = HostVisibility::Both;
    w.on_sandbox(SandboxNotice::State(Box::new(running_test_state(3))));
    assert!(!w.machines.local_launch_blocked());
    w.run_quick_action(&Placed::Action("split-agent".into()), &PressedAt::TopBar).unwrap();
    assert_eq!(w.panes.len(), 2, "unblocked split-right agent action must actually split the host pane");
}

#[test]
fn agent_machine_filter_uses_effective_sandbox_target_and_config_edit_keeps_deferred_error() {
    use crate::model::quick_actions::{Placed, QuickActions, Surface, Surfaces, parse};
    use crate::model::workspace::quick_actions::PressedAt;
    let (mut w, _) = workspace_with_host_pane_and_split_agent();
    let parsed = parse(
        "[[action]]\nid = \"host-only\"\nlabel = \"Host Agent\"\nkind = \"agent\"\nagent = \"favourite\"\nmachines = [\"host\"]\n\n[[action]]\nid = \"sb-only\"\nlabel = \"SB Agent\"\nkind = \"agent\"\nagent = \"favourite\"\nmachines = [\"Mac Sandbox\"]\n\n[surfaces]\ntop_bar = [\"host-only\", \"sb-only\"]\n",
        &Surfaces::default(),
    )
    .unwrap();
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    let sb = MachineId::new("2222222222222222");
    w.on_machines(vec![yori_client::Machine {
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
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut running = running_test_state(1);
    running.config.enabled = true;
    running.verified_fingerprint = sb.as_str().into();
    running.problems = vec!["mount '/tmp/gone' missing".into()];
    running.last_operation = Some(OperationOutcome {
        id: 8,
        kind: SandboxOperation::Start,
        ok: false,
        error: Some("start failed earlier".into()),
    });
    w.on_sandbox(SandboxNotice::State(Box::new(running.clone())));
    let ids: Vec<_> = w.quick_buttons(Surface::TopBar, &PressedAt::TopBar).into_iter().map(|b| b.placed).collect();
    assert_eq!(ids, vec![Placed::Action("sb-only".into())], "host-only agent must hide and sandbox-only must show");

    // Removing the broken mount (non-lifecycle edit) must preserve the deferred Start failure.
    w.press_sandbox(SandboxHit::Network(NetworkMode::Offline));
    let mut cleared = running;
    cleared.state_rev = 2;
    cleared.problems.clear();
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(cleared))));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("start failed earlier".into())));
}

#[test]
fn mount_display_distinguishes_active_removed_pending_and_unknown_mounts() {
    let (mut w, _) = workspace_with_host_pane_and_split_agent();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let m_live = SandboxMount { host_path: "/tmp/live".into(), guest_name: "live".into() };
    let m_new = SandboxMount { host_path: "/tmp/new".into(), guest_name: "new".into() };
    let mut state = running_test_state(1);
    (state.config.mounts, state.effective_mounts) = (vec![m_new.clone()], Some(vec![m_live.clone()]));
    w.on_sandbox(SandboxNotice::State(Box::new(state.clone())));
    let d = w.sandbox.mount_display();
    assert_eq!((d.configured, d.removed_still_active, d.unknown_live), (vec![(m_new, true)], vec![m_live], false));
    assert_eq!(w.sandbox.mount_list_row_count(), 2);

    (state.state_rev, state.effective_mounts) = (2, None);
    state.config.mounts.clear();
    w.on_sandbox(SandboxNotice::State(Box::new(state.clone())));
    assert!(w.sandbox.mount_display().unknown_live && w.sandbox.mount_list_row_count() == 1);

    (state.state_rev, state.phase) = (3, SandboxPhase::Unknown);
    state.effective_mounts = Some(vec![SandboxMount { host_path: "/tmp/keep".into(), guest_name: "keep".into() }]);
    w.on_sandbox(SandboxNotice::State(Box::new(state.clone())));
    assert_eq!(w.sandbox.mount_display().removed_still_active.len(), 1);
    (state.state_rev, state.effective_mounts) = (4, None);
    w.on_sandbox(SandboxNotice::State(Box::new(state)));
    assert!(w.sandbox.mount_display().unknown_live);
}
