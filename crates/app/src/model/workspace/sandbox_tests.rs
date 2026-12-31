use super::*;
use crate::model::keymap::Keymap;
use crate::model::sandbox::{SandboxConfig, SandboxProgress, SandboxRecipe, progress_fraction};
use yori_client::sandbox::NetworkMode;

fn test_workspace() -> Workspace {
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

fn running_state(fp: &str) -> SandboxState {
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
    }
}

#[test]
fn start_stop_follows_live_phase_and_requires_reset_confirmation() {
    let mut w = test_workspace();
    w.effects.clear();
    w.sandbox.config.enabled = true;
    w.press_sandbox(SandboxHit::StartOrStop);
    assert!(matches!(w.effects.last(), Some(Effect::Sandbox(SandboxEffect::Action(SandboxOperation::Start)))));
    assert_eq!(w.sandbox.phase, SandboxPhase::Starting);
    assert!(w.sandbox.progress.is_some());

    // Busy ignores overlapping clicks
    let count = w.effects.len();
    w.press_sandbox(SandboxHit::StartOrStop);
    assert_eq!(w.effects.len(), count);

    // Reset disk requires confirmation first
    w.on_sandbox(SandboxNotice::Settled(None));
    w.sandbox.busy = false;
    w.press_sandbox(SandboxHit::AskReset);
    assert!(w.sandbox.confirm_reset);
    assert_eq!(w.effects.len(), count);

    w.press_sandbox(SandboxHit::ConfirmReset);
    assert!(!w.sandbox.confirm_reset);
    assert!(matches!(w.effects.last(), Some(Effect::Sandbox(SandboxEffect::Action(SandboxOperation::ResetDisk)))));
}

#[test]
fn first_start_from_image_missing_immediately_transitions_to_starting_and_streams_progress() {
    let mut w = test_workspace();
    w.sandbox.phase = SandboxPhase::ImageMissing;
    w.press_sandbox(SandboxHit::StartOrStop);

    assert_eq!(w.sandbox.phase, SandboxPhase::Starting);
    assert!(w.sandbox.busy);
    assert!(w.sandbox.is_expanded());
    assert!(w.sandbox.is_stoppable());
    assert!(w.sandbox.progress.as_ref().is_some_and(|p| p.label.contains("first-time")));

    let mut state = running_state("");
    state.phase = SandboxPhase::Starting;
    state.busy = true;
    state.progress = Some(SandboxProgress {
        stage: ProgressStage::DownloadingImage,
        label: "Downloading Linux system image (750 MB / 1.50 GB · 50%)…".into(),
        downloaded_bytes: Some(750),
        total_bytes: Some(1500),
    });
    w.on_sandbox(SandboxNotice::Settled(None));
    w.on_sandbox(SandboxNotice::State(Box::new(state)));
    assert!((progress_fraction(w.sandbox.progress.as_ref().unwrap()).unwrap() - 0.5).abs() < 0.001);
}

#[test]
fn sandbox_only_mode_never_falls_back_to_unrelated_server_and_blocks_osc52() {
    let mut w = test_workspace();
    w.setup.clipboard_writes = true;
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
    w.sandbox.visibility = HostVisibility::SandboxOnly;
    w.sandbox.config.enabled = false;
    w.press_sandbox(SandboxHit::StartOrStop);
    // Pressing Start must NOT hide This Mac before the VM actually starts.
    assert!(!w.machines.local_hidden());
    assert!(!w.sandbox.config.enabled);

    // Once running, SandboxOnly targets sandbox without overwriting user's saved star.
    let mut running = running_state("2222222222222222");
    running.last_operation = Some(OperationOutcome { id: 1, kind: SandboxOperation::Start, ok: true, error: None });
    w.on_sandbox(SandboxNotice::Settled(None));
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
    w.press_sandbox(SandboxHit::StartOrStop);
    assert!(w.effects.is_empty(), "must not mutate daemon config before initial snapshot arrives");

    let mut off = running_state("");
    off.phase = SandboxPhase::Off;
    off.config.enabled = false;
    off.config.network = NetworkMode::Offline;
    w.on_sandbox(SandboxNotice::State(Box::new(off)));
    assert!(w.sandbox.snapshot_received);

    // Optimistic start rejected by RPC restores authoritative Off + Offline state.
    w.press_sandbox(SandboxHit::StartOrStop);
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
    assert_eq!(w.sandbox.config.network, NetworkMode::Internet);

    w.press_sandbox(SandboxHit::Network(NetworkMode::Offline));
    assert_eq!(w.sandbox.config.network, NetworkMode::Offline);
    assert!(w.sandbox.busy);

    // Pre-save watch snapshot arrives before SaveConfig settles: must NOT revert UI.
    w.on_sandbox(SandboxNotice::State(Box::new(initial)));
    assert_eq!(w.sandbox.config.network, NetworkMode::Offline);
    assert!(w.sandbox.busy);

    // SaveConfig settles with the post-save authoritative state.
    let mut updated = running_state("2222222222222222");
    updated.config.network = NetworkMode::Offline;
    updated.restart_needed = true;
    updated.state_rev = 2;
    w.on_sandbox(SandboxNotice::Settled(Some(Box::new(updated))));
    assert_eq!(w.sandbox.config.network, NetworkMode::Offline);
    assert!(w.sandbox.restart_needed);
    assert!(!w.sandbox.busy);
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
    w.press_sandbox(SandboxHit::ToggleRosetta);
    let mut reset_watch = running_state("");
    reset_watch.phase = SandboxPhase::Off;
    reset_watch.generation = None;
    reset_watch.state_rev = 6;
    w.on_sandbox(SandboxNotice::State(Box::new(reset_watch)));
    w.on_sandbox(SandboxNotice::Failed("rejected".into()));
    assert_eq!(w.sandbox.verified_id, None);
    assert_eq!(w.machines.sandbox_id, None);
}

#[test]
fn problems_surface_even_when_last_operation_was_already_seen_and_on_machines_enforces_osc52() {
    let mut w = test_workspace();
    w.setup.clipboard_writes = true;
    let mut state = running_state("2222222222222222");
    state.last_operation = Some(OperationOutcome { id: 3, kind: SandboxOperation::Start, ok: true, error: None });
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
    w.on_sandbox(SandboxNotice::Unavailable("daemon restarting".into()));
    assert!(w.sandbox.initial_loaded);
    assert!(w.sandbox.supported);
    assert_eq!(w.sandbox.phase, SandboxPhase::Error);
    assert_eq!(w.sandbox.feedback, Some(SandboxFeedback::Error("daemon restarting".into())));
    let mut recovered = running_state("2222222222222222");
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
