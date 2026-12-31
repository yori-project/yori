use super::*;
use crate::model::keymap::Keymap;
use yori_sandbox::{NetworkMode, SandboxConfig, SandboxEndpoint, SandboxStatus};

fn test_workspace() -> Workspace {
    let mut w = Workspace::new(
        Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "my-mac".into(),
        Some(PathBuf::from("/Users/alice")),
    );
    w.sandbox.supported = true;
    w
}

#[test]
fn start_stop_follows_live_phase_and_requires_reset_confirmation() {
    let mut w = test_workspace();
    w.effects.clear();
    // Start when stopped (even if enabled was previously true after a crash/reboot)
    w.sandbox.config.enabled = true;
    w.press_sandbox(SandboxHit::StartOrStop);
    assert!(matches!(w.effects.last(), Some(Effect::Sandbox(SandboxEffect::Start(_)))));
    assert_eq!(w.sandbox.status.phase, SandboxPhase::Starting);
    assert!(w.sandbox.progress.is_some());

    // Busy ignores overlapping clicks
    let count = w.effects.len();
    w.press_sandbox(SandboxHit::StartOrStop);
    assert_eq!(w.effects.len(), count);

    // Reset disk requires confirmation first
    w.sandbox.busy = false;
    w.press_sandbox(SandboxHit::AskReset);
    assert!(w.sandbox.confirm_reset);
    assert_eq!(w.effects.len(), count);

    w.press_sandbox(SandboxHit::ConfirmReset);
    assert!(!w.sandbox.confirm_reset);
    assert!(matches!(w.effects.last(), Some(Effect::Sandbox(SandboxEffect::ResetDisk))));
}

#[test]
fn first_start_from_image_missing_immediately_transitions_to_starting_and_streams_progress() {
    let mut w = test_workspace();
    w.sandbox.status = SandboxStatus::image_missing("not downloaded yet");
    w.press_sandbox(SandboxHit::StartOrStop);

    assert_eq!(w.sandbox.status.phase, SandboxPhase::Starting);
    assert!(w.sandbox.busy);
    assert!(w.sandbox.is_expanded());
    assert!(w.sandbox.is_stoppable());
    assert!(w.sandbox.progress.as_ref().is_some_and(|p| p.label.contains("first-time")));

    let step = SandboxProgress::transfer("Downloading Linux system image (750 MB / 1.50 GB · 50%)…", 750, Some(1500));
    w.on_sandbox(SandboxNotice::Progress(step.clone()));
    assert_eq!(w.sandbox.progress, Some(step));
    assert!((w.sandbox.progress.as_ref().unwrap().fraction().unwrap() - 0.5).abs() < 0.001);
}

#[test]
fn sandbox_only_mode_never_falls_back_to_unrelated_server_and_blocks_osc52() {
    let mut w = test_workspace();
    w.win_mut().screen_setup.clipboard_writes = true;
    let ep = SandboxEndpoint {
        public_key: "yori-key-test".into(),
        fingerprint: "0123456789abcdef".into(),
        udp_addr: "127.0.0.1:41234".into(),
        network: NetworkMode::Internet,
        pid: 42,
    };
    let sb_id = MachineId::new("0123456789abcdef");
    w.on_sandbox(SandboxNotice::Loaded {
        config: SandboxConfig { enabled: true, visibility: HostVisibility::SandboxOnly, ..SandboxConfig::default() },
        status: SandboxStatus::running(ep, false),
        verified_id: Some(sb_id.clone()),
        problems: Vec::new(),
    });
    assert!(w.machines.local_hidden());
    assert!(w.machines.starred_now().is_err());
    assert!(!w.new_pane_on(crate::model::layout::PaneId(1), sb_id).setup.clipboard_writes);
    assert!(w.new_pane_on(crate::model::layout::PaneId(2), w.machines.local_id().clone()).setup.clipboard_writes);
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
        },
    ]);
    w.machines.set_star(&remote);
    w.sandbox.config.visibility = HostVisibility::SandboxOnly;
    w.sandbox.config.enabled = false;
    w.press_sandbox(SandboxHit::StartOrStop);
    // Pressing Start must NOT hide This Mac before the VM actually starts.
    assert!(!w.machines.local_hidden());
    assert!(!w.sandbox.config.enabled);

    // Once running, SandboxOnly targets sandbox without overwriting user's saved star.
    let ep = SandboxEndpoint {
        public_key: "a".repeat(52),
        fingerprint: "2222222222222222".into(),
        udp_addr: "127.0.0.1:41234".into(),
        network: NetworkMode::Internet,
        pid: 42,
    };
    w.on_sandbox(SandboxNotice::Status {
        config: Some(SandboxConfig {
            enabled: true,
            visibility: HostVisibility::SandboxOnly,
            ..SandboxConfig::default()
        }),
        status: SandboxStatus::running(ep, false),
        verified_id: Some(sb_id.clone()),
        feedback: Some(SandboxFeedback::Running),
    });
    assert!(w.machines.local_hidden());
    assert_eq!(w.machines.starred().id, sb_id);
    assert_eq!(w.machines.star.as_ref(), Some(&remote));

    // Switching back to Show both restores the user's saved star.
    w.press_sandbox(SandboxHit::Visibility(HostVisibility::Both));
    assert!(!w.machines.local_hidden());
    assert_eq!(w.machines.starred().id, remote);
}

#[test]
fn sandbox_only_routes_new_tab_and_agent_menu_away_from_hidden_host_tab() {
    let mut w = super::super::tests::connected(None, vec![]);
    w.sandbox.supported = true;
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
    }]);
    let sb = w.machines.get_mut(&sb_id).unwrap();
    sb.reach = crate::model::machines::Reach::Local;
    sb.listed = true;
    // Open a host tab while Both is active.
    w.new_session(crate::model::run::Run::Shell).unwrap();
    let ep = SandboxEndpoint {
        public_key: "a".repeat(52),
        fingerprint: "2222222222222222".into(),
        udp_addr: "127.0.0.1:41234".into(),
        network: NetworkMode::Internet,
        pid: 42,
    };
    w.on_sandbox(SandboxNotice::Loaded {
        config: SandboxConfig { enabled: true, visibility: HostVisibility::SandboxOnly, ..SandboxConfig::default() },
        status: SandboxStatus::running(ep, false),
        verified_id: Some(sb_id.clone()),
        problems: Vec::new(),
    });
    assert_eq!(w.tab_destination().unwrap().machine(), &sb_id);
    w.effects.clear();
    w.new_tab_in_session(crate::model::run::Run::Shell).unwrap();
    assert!(matches!(w.effects.last(), Some(Effect::Start { machine, .. }) if machine == &sb_id));
}

#[test]
fn sandbox_keeps_the_layout_cursor_without_allowing_clipboard_writes() {
    use crate::model::pane::ScreenSetup;
    use crate::model::settings::CursorStyle;
    let (mut w, id) = super::super::tests::connected_one();
    let node = w.sizing_owners().into_iter().find(|view| view.pane == id).unwrap().node;
    let sandbox = MachineId::new("2222222222222222");
    w.panes.get_mut(&id).unwrap().machine = sandbox.clone();
    w.machines.set_sandbox_id(Some(sandbox));
    let cursor = Some((CursorStyle::Bar, true));
    let setup = ScreenSetup { cursor, clipboard_writes: true, ..Default::default() };
    w.set_node_screens(Default::default(), [(node, setup)].into());
    assert_eq!(w.panes[&id].setup.cursor, cursor);
    assert!(!w.panes[&id].setup.clipboard_writes);
}
