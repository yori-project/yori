use super::*;
use crate::model::keymap::Keymap;
use crate::model::sandbox::{
    HostVisibility, ProgressStage, SandboxConfig, SandboxEffect, SandboxHit, SandboxOperation, SandboxProgress,
    SandboxRecipe, progress_fraction,
};
use crate::model::workspace::Effect;
use yori_client::sandbox::NetworkMode;

pub(in super::super) fn test_workspace() -> Workspace {
    let mut w = Workspace::new(
        Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "my-mac".into(),
        Some(PathBuf::from("/Users/alice")),
    );
    w.sandbox.supported = true;
    w.sandbox.snapshot_received = true;
    w
}

pub(in super::super) fn running_state(fp: &str) -> SandboxState {
    SandboxState {
        recipe: SandboxRecipe::MacOsVirtualization,
        supported: true,
        unsupported_reason: String::new(),
        phase: SandboxPhase::Running,
        format: crate::model::sandbox::SandboxFormat::LegacyDirectBoot,
        generation: Some(1),
        config: SandboxConfig {
            enabled: true,
            name: "Mac Sandbox".into(),
            network: NetworkMode::Internet,
            resource_mode: crate::model::sandbox::ResourceMode::Auto,
            cpus: 4,
            memory_mib: 4096,
            disk_gib: 32,
            rosetta: true,
            mounts: Vec::new(),
        },
        effective_network: Some(NetworkMode::Internet),
        restart_needed: false,
        verified_public_key: "yori-key-test".into(),
        verified_fingerprint: fp.into(),
        udp_addr: "127.0.0.1:41234".into(),
        busy: false,
        progress: None,
        last_operation: None,
        detail: String::new(),
        problems: Vec::new(),
        effective_cpus: 8,
        effective_memory_mib: 8192,
        target_memory_mib: Some(2048),
        state_rev: 1,
        active_operation: None,
        effective_mounts: Some(Vec::new()),
    }
}

#[test]
fn start_stop_follows_live_phase_and_requires_reset_confirmation() {
    let mut w = test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut off = running_state("");
    (off.phase, off.generation, off.state_rev, off.verified_fingerprint) = (SandboxPhase::Off, None, 1, String::new());
    w.on_sandbox(SandboxNotice::State(Box::new(off.clone())));
    w.effects.clear();
    w.press_sandbox(SandboxHit::Start);
    assert!(matches!(w.effects.last(), Some(Effect::Sandbox(_, SandboxEffect::Action(SandboxOperation::Start)))));
    assert_eq!(w.sandbox.phase, SandboxPhase::Starting);
    assert!(w.sandbox.progress.is_some());

    // Busy ignores overlapping clicks
    let count = w.effects.len();
    w.press_sandbox(SandboxHit::Stop);
    assert_eq!(w.effects.len(), count);

    // Complete start via the real Accepted(op_id) + matching outcome snapshot path.
    w.on_sandbox(SandboxNotice::Accepted(1));
    off.state_rev = 2;
    off.last_operation =
        Some(OperationOutcome { id: 1, kind: SandboxOperation::Start, ok: false, error: Some("stopped".into()) });
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    assert!(!w.sandbox.busy);

    // Reset disk requires confirmation first
    w.press_sandbox(SandboxHit::AskReset);
    assert!(w.sandbox.confirm_reset);
    assert_eq!(w.effects.len(), count);

    w.press_sandbox(SandboxHit::ConfirmReset);
    assert!(!w.sandbox.confirm_reset);
    assert!(matches!(
        w.effects.last(),
        Some(Effect::Sandbox(_, SandboxEffect::ResetDisk { expected_generation: Some(0) }))
    ));
}

#[test]
fn first_start_from_image_missing_immediately_transitions_to_starting_and_streams_progress() {
    let mut w = test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut missing = running_state("");
    (missing.phase, missing.generation, missing.state_rev) = (SandboxPhase::ImageMissing, None, 1);
    w.on_sandbox(SandboxNotice::State(Box::new(missing)));
    w.press_sandbox(SandboxHit::Start);

    assert_eq!(w.sandbox.phase, SandboxPhase::Starting);
    assert!(w.sandbox.busy);
    assert!(w.sandbox.is_expanded());
    assert!(w.sandbox.is_stoppable());
    assert!(w.sandbox.progress.as_ref().is_some_and(|p| p.label.contains("first-time")));

    let mut state = running_state("");
    state.phase = SandboxPhase::Starting;
    state.busy = true;
    state.state_rev = 2;
    state.active_operation = Some(yori_client::sandbox::ActiveOperation { id: 1, kind: SandboxOperation::Start });
    state.progress = Some(SandboxProgress {
        stage: ProgressStage::DownloadingImage,
        label: "Downloading Linux system image (750 MB / 1.50 GB · 50%)…".into(),
        downloaded_bytes: Some(750),
        total_bytes: Some(1500),
    });
    w.on_sandbox(SandboxNotice::Accepted(1));
    w.on_sandbox(SandboxNotice::State(Box::new(state)));
    assert!((progress_fraction(w.sandbox.progress.as_ref().unwrap()).unwrap() - 0.5).abs() < 0.001);
}

#[test]
fn sandbox_only_mode_never_falls_back_to_unrelated_server_and_blocks_osc52() {
    let mut w = test_workspace();
    w.win_mut().screen_setup.clipboard_writes = true;
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    let sb_id = MachineId::new("0123456789abcdef");
    w.on_sandbox(SandboxNotice::State(Box::new(running_state("0123456789abcdef"))));
    assert!(w.machines.local_hidden());
    assert!(w.machines.starred_now().is_err());
    assert!(!w.screen_setup_for(&sb_id).clipboard_writes);
    assert!(w.screen_setup_for(&w.machines.local_id().clone()).clipboard_writes);
}

#[test]
fn failed_start_does_not_hide_local_and_visibility_toggle_preserves_star() {
    let mut w = test_workspace();
    let remote = MachineId::new("1111111111111111");
    let sb_id = MachineId::new("2222222222222222");
    w.on_machines(vec![
        yori_client::Machine {
            name: "build".into(),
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
            name: "Mac Sandbox".into(),
            fingerprint: yori_client::Fingerprint::parse("2222222222222222").unwrap(),
            addresses: vec!["127.0.0.1:41234".into()],
            gives: yori_client::Gives::Owner,
            ssh: None,
            last_seen: None,
            let_in: Vec::new(),
            relay: None,
            is_sandbox: true,
        },
    ]);
    w.machines.set_star(&remote);
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut off = running_state("");
    (off.phase, off.config.enabled, off.state_rev) = (SandboxPhase::Off, false, 1);
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.press_sandbox(SandboxHit::Start);
    // Pressing Start must NOT hide This Mac before the VM actually starts.
    assert!(!w.machines.local_hidden());
    assert!(!w.sandbox.config.enabled);

    // Once running, SandboxOnly targets sandbox without overwriting user's saved star.
    let mut running = running_state("2222222222222222");
    running.state_rev = 2;
    running.last_operation = Some(OperationOutcome { id: 1, kind: SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::Accepted(1));
    w.on_sandbox(SandboxNotice::State(Box::new(running)));
    assert!(w.machines.local_hidden());
    assert_eq!(w.machines.starred().id, sb_id);
    assert_eq!(w.machines.star.as_ref(), Some(&remote));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Running));

    // Switching back to Show both restores the user's saved star.
    w.press_sandbox(SandboxHit::Visibility(HostVisibility::Both));
    assert!(!w.machines.local_hidden());
    assert_eq!(w.machines.starred().id, remote);
}

#[test]
fn sandbox_only_routes_new_tab_and_agent_menu_away_from_hidden_host_tab() {
    let mut w = super::super::tests::connected(None, vec![]);
    w.sandbox.supported = true;
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    let sb_id = MachineId::new("2222222222222222");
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
    let sb = w.machines.get_mut(&sb_id).unwrap();
    sb.reach = crate::model::machines::Reach::Local;
    sb.listed = true;
    w.new_session(crate::model::run::Run::Shell).unwrap();
    w.on_sandbox(SandboxNotice::State(Box::new(running_state("2222222222222222"))));
    assert_eq!(w.new_tab_machine(), Some(sb_id.clone()));
    w.effects.clear();
    w.new_tab_in_session(crate::model::run::Run::Shell).unwrap();
    assert!(matches!(w.effects.last(), Some(Effect::Start { machine, .. }) if machine == &sb_id));
}

#[test]
fn mutations_wait_for_authoritative_snapshot_and_rpc_failure_restores_state() {
    let mut w = test_workspace();
    w.sandbox.snapshot_received = false;
    w.effects.clear();
    w.press_sandbox(SandboxHit::Start);
    assert!(w.effects.is_empty(), "must not mutate daemon config before initial snapshot arrives");

    let mut off = running_state("");
    off.phase = SandboxPhase::Off;
    off.config.enabled = false;
    off.config.network = NetworkMode::Offline;
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    assert!(w.sandbox.snapshot_received);

    // Optimistic start rejected by RPC restores authoritative Off + Offline state.
    w.press_sandbox(SandboxHit::Start);
    assert_eq!(w.sandbox.phase, SandboxPhase::Starting);
    assert!(w.sandbox.busy);
    w.on_sandbox(SandboxNotice::Failed("disk full".into()));
    assert_eq!(w.sandbox.phase, SandboxPhase::Off);
    assert!(!w.sandbox.busy);
    assert_eq!(w.sandbox.config.network, NetworkMode::Offline);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("disk full".into())));
}

#[test]
fn clearing_cached_sandbox_id_does_not_leave_ordinary_machine_flagged_as_sandbox() {
    let mut w = test_workspace();
    let ordinary = MachineId::new("1111111111111111");
    w.on_machines(vec![yori_client::Machine {
        name: "build".into(),
        fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
        addresses: vec!["10.0.0.2:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: Vec::new(),
        relay: None,
        is_sandbox: false,
    }]);
    w.machines.set_sandbox_id(Some(ordinary.clone()));
    assert!(w.machines.get(&ordinary).unwrap().is_sandbox);
    w.machines.set_sandbox_id(None);
    assert!(!w.machines.get(&ordinary).unwrap().is_sandbox);
    assert!(w.machines.sandbox_id.is_none());
}

#[test]
fn stale_watch_snapshot_during_pending_config_save_does_not_overwrite_edit() {
    let mut w = test_workspace();
    let initial = running_state("2222222222222222");
    w.on_sandbox(SandboxNotice::State(Box::new(initial.clone())));
    w.press_sandbox(SandboxHit::Network(NetworkMode::Offline));
    assert!(w.sandbox.config.network == NetworkMode::Offline && w.sandbox.busy);
    w.on_sandbox(SandboxNotice::State(Box::new(initial)));
    assert!(w.sandbox.config.network == NetworkMode::Offline && w.sandbox.busy);
    let mut updated = SandboxState { restart_needed: true, state_rev: 2, ..running_state("2222222222222222") };
    updated.config.network = NetworkMode::Offline;
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(updated))));
    assert!(w.sandbox.config.network == NetworkMode::Offline && w.sandbox.restart_needed && !w.sandbox.busy);
}

#[test]
fn newer_buffered_watch_beats_older_rpc_reply_and_failure_restores_verified_id() {
    let mut w = test_workspace();
    let initial = running_state("2222222222222222");
    w.on_sandbox(SandboxNotice::State(Box::new(initial)));
    w.press_sandbox(SandboxHit::Network(NetworkMode::Offline));

    // Concurrent external mutation arrived on watch with higher state_rev = 5.
    let mut newer_watch = running_state("4444444444444444");
    newer_watch.config.network = NetworkMode::Full;
    newer_watch.state_rev = 5;
    w.on_sandbox(SandboxNotice::State(Box::new(newer_watch)));

    // Older RPC reply (state_rev = 4) must NOT overwrite state_rev = 5.
    let mut older_reply = running_state("2222222222222222");
    older_reply.config.network = NetworkMode::Offline;
    older_reply.state_rev = 4;
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(older_reply))));
    assert_eq!(w.sandbox.config.network, NetworkMode::Full);
    assert_eq!(w.sandbox.verified_id, Some(MachineId::new("4444444444444444")));

    // RPC failure rollback restores verified_id from latest buffered authoritative snapshot.
    w.press_sandbox(SandboxHit::SetRosetta(false));
    assert_eq!(w.sandbox.pending_rpcs, 1, "SetRosetta(false) must queue a real pending RPC");
    let mut reset_watch = running_state("");
    reset_watch.phase = SandboxPhase::Off;
    reset_watch.generation = None;
    reset_watch.state_rev = 6;
    w.on_sandbox(SandboxNotice::State(Box::new(reset_watch)));
    assert_eq!(w.sandbox.live_verified_id, None, "buffered non-Running watch must drop stale live routing at once");
    w.on_sandbox(SandboxNotice::Failed("rejected".into()));
    assert_eq!(w.sandbox.verified_id, None);
    assert_eq!(w.machines.sandbox_id, None);
}

#[test]
fn sandbox_restart_keeps_manual_launches_off_host_and_revalidates_stale_clicks() {
    use yori_client::sandbox::ActiveOperation;

    let mut w = test_workspace();
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    let mut running = running_state("3333333333333333");
    running.restart_needed = false;
    running.config.rosetta = true;
    w.on_sandbox(SandboxNotice::State(Box::new(running)));

    // Stale Restart (restart_needed == false) and stale SetRosetta(true) must be ignored.
    let before = w.effects.len();
    w.press_sandbox(SandboxHit::Restart);
    w.press_sandbox(SandboxHit::SetRosetta(true));
    assert_eq!(w.effects.len(), before);

    // Watched Stopping(Restart) and Starting must keep starred_now / new_tab_machine off host.
    let mut stopping = running_state("3333333333333333");
    stopping.phase = SandboxPhase::Stopping;
    stopping.active_operation = Some(ActiveOperation { id: 2, kind: SandboxOperation::Restart });
    w.on_sandbox(SandboxNotice::State(Box::new(stopping)));
    assert!(w.machines.starred_now().is_err(), "Restart Stopping must not fall back to host");
    assert!(w.new_tab_machine().is_none(), "new-tab menu must not fall back to host during Restart");

    let mut starting = running_state("3333333333333333");
    starting.phase = SandboxPhase::Starting;
    w.on_sandbox(SandboxNotice::State(Box::new(starting)));
    assert!(w.machines.starred_now().is_err(), "Restart Starting must not fall back to host");

    // Explicit switch to Both unlocks host immediately without waiting for Restart.
    w.press_sandbox(SandboxHit::Visibility(HostVisibility::Both));
    assert_eq!(w.machines.starred_now().unwrap().id, *w.machines.local_id());

    // Optimistic Stop in SandboxOnly keeps starred_now off host until daemon settles,
    // and routing changes close any open new-tab menu bound to the sandbox.
    w.press_sandbox(SandboxHit::Visibility(HostVisibility::SandboxOnly));
    let sb = MachineId::new("3333333333333333");
    w.on_sandbox(SandboxNotice::State(Box::new(running_state("3333333333333333"))));
    w.win_mut().new_tab_menu = Some(crate::model::workspace::agents::NewTabMenu {
        machine: sb.clone(),
        top: None,
        origin: crate::model::workspace::block_menu::Origin::Tabs {
            destination: crate::model::workspace::tabs::Destination::New(sb),
            anchor: None,
        },
        selected: None,
        flyout: None,
    });
    let anchor = crate::model::layout::Rect::new(0.0, 0.0, 10.0, 10.0);
    w.win_mut().quick_group = Some(crate::model::workspace::quick_actions::GroupMenu {
        id: "g".into(),
        at: crate::model::workspace::quick_actions::PressedAt::TopBar,
        anchor,
        pinned: true,
        selected: None,
    });
    w.win_mut().quick_more = Some(crate::model::workspace::quick_actions::MoreMenu {
        from: crate::model::workspace::quick_actions::MoreAnchor::TopBar,
        anchor,
        selected: None,
        flyout: None,
    });
    w.press_sandbox(SandboxHit::Stop);
    assert!(w.machines.starred_now().is_err(), "optimistic Stop must keep host launches blocked until settled");
    assert!(w.win().new_tab_menu.is_none(), "routing change must close stale new-tab menu");
    assert!(w.win().quick_group.is_none() && w.win().quick_more.is_none(), "routing change must close quick menus");

    // Settling Stop to Off rejects stale mount removal, and a clone RPC started while
    // running that fails without a watch snapshot restores routing on completion.
    let mut off = SandboxState { phase: SandboxPhase::Off, state_rev: 9, ..running_state("") };
    off.config.enabled = false;
    off.config.mounts =
        vec![crate::model::sandbox::SandboxMount { host_path: "/tmp/proj-b".into(), guest_name: "proj".into() }];
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(off.clone()))));
    w.on_sandbox(SandboxNotice::State(Box::new(off.clone())));
    let before = w.effects.len();
    w.press_sandbox(SandboxHit::RemoveMount { guest_name: "proj".into(), host_path: "/tmp/proj-a".into() });
    assert_eq!(w.effects.len(), before);
    let mut running_again = running_state("3333333333333333");
    running_again.state_rev = 10;
    w.on_sandbox(SandboxNotice::State(Box::new(running_again)));
    w.submit_sandbox_clone("/tmp/proj-b".into());
    assert!(w.machines.starred_now().is_err());
    off.state_rev = 11;
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    w.on_sandbox(SandboxNotice::Cloned(Err("sandbox not running".into()), None, None));
    assert_eq!(w.machines.starred_now().unwrap().id, *w.machines.local_id());
}

#[test]
fn failed_operation_and_new_problem_in_same_snapshot_restores_operation_error_when_problem_clears() {
    let mut w = test_workspace();
    w.on_sandbox(SandboxNotice::Connected(1, 1));
    let mut both = SandboxState {
        state_rev: 1,
        problems: vec!["mount '/tmp/missing' unreadable".into()],
        last_operation: Some(OperationOutcome {
            id: 2,
            kind: crate::model::sandbox::SandboxOperation::Start,
            ok: false,
            error: Some("vm boot failed".into()),
        }),
        ..running_state("1111111111111111")
    };
    w.on_sandbox(SandboxNotice::State(Box::new(both.clone())));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("mount '/tmp/missing' unreadable".into())));
    (both.state_rev, both.problems) = (2, Vec::new());
    w.on_sandbox(SandboxNotice::State(Box::new(both)));
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("vm boot failed".into())));
}

#[test]
fn indexed_folder_session_resolves_recent_duplicate_and_invalidates_stale_row_target() {
    use crate::model::quick_actions::{Builtin, Placed, Surface};
    use crate::model::workspace::quick_actions::{ActionRow, PressedAt, QuickTarget};
    use yori_client::{Pin, PinId, Pinned, Pins, Role, Session, SessionId};

    let mut w = test_workspace();
    let local = w.machines.local_id().clone();
    let folder = std::path::PathBuf::from("/tmp/app");
    let pin_id = PinId::fresh();
    w.machines.local_mut().pins = Some(Pins {
        pinned: vec![Pinned::Pin(Pin { id: pin_id.clone(), folder: folder.clone() })],
        read_only: None,
        kept_unseen: 0,
    });
    let (s1, s2) = (SessionId::new("s1"), SessionId::new("s2"));
    let mk = |id: &SessionId, name: &str| Session {
        id: id.clone(),
        name: name.into(),
        terminals: Vec::new(),
        structure: Default::default(),
        role: Role::Owner,
        shared: false,
    };
    w.on_sessions(vec![mk(&s1, "app"), mk(&s2, "app")]);
    let at = PressedAt::Row(ActionRow::Pin { machine: local.clone(), pin: pin_id });
    let find_new = |ws: &Workspace| {
        ws.quick_buttons(Surface::Pin, &at)
            .into_iter()
            .find(|b| b.placed == Placed::Builtin(Builtin::NewTerminal))
            .unwrap()
    };
    let expect =
        |session| QuickTarget::Launch { machine: local.clone(), pane: None, session, folder: Some(folder.clone()) };
    assert_eq!(find_new(&w).target, expect(Some(s1.clone())));
    w.recent_places.push(crate::model::machines::Place::new(local.clone(), s2.clone()));
    let before = find_new(&w);
    assert_eq!(before.target, expect(Some(s2)));
    w.on_sessions(vec![mk(&s1, "other")]);
    let after = find_new(&w);
    assert_eq!(after.target, expect(None));
    assert!(!before.same_as(&after));
}
