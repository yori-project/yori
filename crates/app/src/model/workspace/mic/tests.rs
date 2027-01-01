//! Unit tests for global focus-following microphone pass-through (M10i T10i.5).

use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::{MachineId, Reach};
use crate::model::mic::{MicCommand, MicEffect, MicStartedInfo, MicState, PauseReason, RECONNECT_GRACE};
use crate::model::pane::Status;
use crate::model::panebar::{self, Piece, Widths};
use crate::model::workspace::{Effect, Workspace};
use crate::ui::mic::CaptureEvent;
use std::time::Instant;
use yori_client::{Event, Member, MemberId, Role, Session, SessionId, Size, Terminal, TerminalId, TerminalState};
use yori_proto::mic::MicStopReason;

fn remote_terminal(session: &str, id: &str, name: &str, mic_ready: bool) -> Terminal {
    Terminal {
        id: TerminalId::new(id),
        session: SessionId::new(session),
        name: name.into(),
        folder: None,
        command: "sh".into(),
        title: None,
        size: Size::new(80, 24),
        state: TerminalState::Running,
        driver: None,
        watchers: Vec::new(),
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready,
    }
}

fn setup_remote_workspace() -> (Workspace, MachineId) {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "laptop".into(), None);
    let studio_fp = crate::model::machines::tests_support::fingerprint(3);
    let local_fp = crate::model::machines::tests_support::fingerprint(1);
    let studio = MachineId::of(&studio_fp);
    w.on_this_machine(MachineId::of(&local_fp), "laptop".into());
    w.on_machines(vec![yori_client::Machine {
        name: "studio".into(),
        fingerprint: studio_fp,
        addresses: vec!["127.0.0.1:4710".into()],
        ssh: None,
        gives: yori_client::Gives::Owner,
        relay: None,
        let_in: Vec::new(),
        last_seen: None,
        is_sandbox: false,
    }]);
    w.on_machine_reach(
        &studio,
        Reach::Online {
            path: yori_client::Path::Direct { at: "127.0.0.1:4710".parse().unwrap(), lan: true },
            rtt: std::time::Duration::from_millis(5),
        },
    );
    w.on_mic_supported(studio.clone(), true);
    w.on_machine_sessions(
        &studio,
        vec![Session {
            id: SessionId::new("s1"),
            name: "dev".into(),
            terminals: vec![
                remote_terminal("s1", "t1", "agent-a", true),
                remote_terminal("s1", "t2", "agent-b", true),
                remote_terminal("s1", "t3", "legacy", false),
            ],
            role: Role::Owner,
            shared: false,
            structure: Default::default(),
        }],
    );
    (w, studio)
}

fn open_remote_pane(w: &mut Workspace, studio: &MachineId, tid: &str, name: &str) -> crate::model::layout::PaneId {
    w.open_session("s1", Some(studio)).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    let p = w.panes.get_mut(&pane).unwrap();
    p.machine = studio.clone();
    p.terminal = Some(TerminalId::new(tid));
    p.name = Some(name.into());
    p.status = Status::Live;
    p.presence.driver = Some(Member {
        id: MemberId::for_tests(1),
        name: "laptop".into(),
        fingerprint: None,
        role: Role::Owner,
        is_you: true,
        counted_as: None,
        this_connection: true,
    });
    pane
}

#[test]
fn global_toggle_follows_focus_pauses_on_ineligible_and_suppresses_echo() {
    let (mut w, studio) = setup_remote_workspace();
    assert!(w.show_mic_pill());
    let p1 = open_remote_pane(&mut w, &studio, "t1", "agent-a");
    let _ = w.take_effects();

    // Start Echo first, then toggle mic ON: Echo must stop.
    w.echo_preview(None);
    assert!(w.echo.echoing().is_some());

    w.run(Command::MicToggle, &[]).unwrap();
    assert!(w.echo.echoing().is_none(), "turning mic ON must stop Echo");
    assert_eq!(w.mic_global_state(), MicState::Starting);
    assert!(w.mic.take_capture_commands().iter().any(|c| matches!(c, MicCommand::OpenStream { .. })));

    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Mic(MicEffect::Start { pane, .. }) if *pane == p1)));

    w.on_mic_started(p1, Ok(MicStartedInfo { alsa_pulse_plugin: false, shared_machine_editors: true }));
    assert_eq!(w.mic_global_state(), MicState::Live);
    assert_eq!(w.mic.active_hints(), (true, true));

    // Echo must remain suppressed while live.
    w.run(Command::EchoSelection, &[]).unwrap();
    assert!(w.echo.echoing().is_none());

    // Switching focus to Settings pauses remote streaming cleanly.
    w.run(Command::Settings, &[]).unwrap();
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Mic(MicEffect::Stop { pane }) if *pane == p1)));
    assert_eq!(w.mic_global_state(), MicState::Paused(PauseReason::NonTerminal));

    // Focusing back to the remote terminal resumes automatically!
    w.focus(p1);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Mic(MicEffect::Start { pane, .. }) if *pane == p1)));
    w.on_mic_started(p1, Ok(MicStartedInfo { alsa_pulse_plugin: true, shared_machine_editors: false }));
    assert_eq!(w.mic_global_state(), MicState::Live);

    // Losing OS window focus (switching to browser/docs) keeps mic live!
    w.win_mut().window_focused = false;
    let _ = w.take_effects();
    assert_eq!(w.mic_global_state(), MicState::Live);

    // Focusing an older (!mic_ready) terminal pauses with TerminalNotReady.
    w.panes.get_mut(&p1).unwrap().terminal = Some(TerminalId::new("t3"));
    let _ = w.take_effects();
    assert_eq!(w.mic_global_state(), MicState::Paused(PauseReason::TerminalNotReady));
}

#[test]
fn a_live_microphone_pauses_while_its_pane_isnt_on_screen() {
    use crate::model::blocks::{Block, Holds, Node};
    let (mut w, studio) = setup_remote_workspace();
    let pane = open_remote_pane(&mut w, &studio, "t1", "agent-a");
    w.run(Command::MicToggle, &[]).unwrap();
    let _ = w.take_effects();
    w.on_mic_started(pane, Ok(MicStartedInfo { alsa_pulse_plugin: true, shared_machine_editors: false }));
    let shown = std::mem::replace(&mut w.layouts.yoris, Node::new("list", Holds::Block(Block::Machines)).into());
    assert!(w.take_effects().contains(&Effect::Mic(MicEffect::Stop { pane })));
    assert_eq!(w.mic_global_state(), MicState::Paused(PauseReason::NonTerminal));
    w.layouts.yoris = shown;
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Mic(MicEffect::Start { .. }))));
}

#[test]
fn reconnect_grace_and_auto_off_on_disconnect_and_device_loss() {
    let (mut w, studio) = setup_remote_workspace();
    let p1 = open_remote_pane(&mut w, &studio, "t1", "agent-a");
    let _ = w.take_effects();

    w.run(Command::MicToggle, &[]).unwrap();
    let _ = w.take_effects();
    w.on_mic_started(p1, Ok(MicStartedInfo { alsa_pulse_plugin: true, shared_machine_editors: false }));
    assert_eq!(w.mic_global_state(), MicState::Live);

    // StreamLost while session still online enters 5 s Reconnecting grace.
    w.on_pane_event(p1, Event::MicStopped(MicStopReason::StreamLost));
    assert_eq!(w.mic_global_state(), MicState::Reconnecting);
    let due = w.mic_turn(Instant::now());
    assert!(due.is_some());

    // After 5 s grace expires, mic auto-offs completely.
    assert!(w.mic_turn(Instant::now() + RECONNECT_GRACE + std::time::Duration::from_millis(10)).is_none());
    assert_eq!(w.mic_global_state(), MicState::Off);
    assert!(!w.mic.toggled_on);

    // Pinned device lost turns mic off with error state.
    w.run(Command::MicToggle, &[]).unwrap();
    let _ = w.take_effects();
    w.on_mic_capture_event(CaptureEvent::DeviceLost("USB Headset".into()));
    assert!(!w.mic.toggled_on);
    assert!(matches!(w.mic_global_state(), MicState::Failed(_)));

    // Permission denied shows PermissionNeeded.
    w.on_mic_capture_event(CaptureEvent::PermissionDenied);
    assert_eq!(w.mic_global_state(), MicState::PermissionNeeded);
}

#[test]
fn hot_mic_never_drops_in_narrow_pane_bar() {
    let widths = Widths {
        fixed: 120.0,
        title: 200.0,
        note: 0.0,
        pieces: vec![
            (Piece::Folder, 80.0),
            (Piece::Branch, 80.0),
            (Piece::Mic, 26.0),
            (Piece::Invite, 26.0),
            (Piece::Split, 26.0),
        ],
        pin_mic: true,
    };
    let fit = panebar::fit(&widths, 180.0);
    assert!(fit.shown.contains(&Piece::Mic), "live mic must never drop in narrow panes");
    assert!(!fit.dropped.contains(&Piece::Mic));

    let off_fit = panebar::fit(&Widths { pin_mic: false, ..widths }, 180.0);
    assert!(off_fit.dropped.contains(&Piece::Mic), "off mic may drop in narrow panes");
}
