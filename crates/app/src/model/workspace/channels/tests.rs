//! The attach limit: what the app holds open on a machine (its terminals,
//! attached or starting, chat watches, invites waited on or being made,
//! the nearby watch) is counted before a terminal starts or attaches, and
//! one past the protocol's channels is refused in the app's words, never
//! sent.

use super::super::super::chat::ChatKey;
use super::super::super::commands::Command;
use super::super::super::layout::WindowId;
use super::super::super::pane::Status;
use super::super::super::share::Invitation;
use super::super::Effect;
use super::super::tests::{T, connected, started, terminal};
use super::CHANNELS;
use crate::language::InEnglish as _;
use yori_client::{Invite, InviteId, Role, SessionId, TerminalState};

const REFUSED: &str = "close some panes first: at most 256 channels are open to one machine (its terminals, chats, \
                       invites and pairing), and 512 terminals in all";

/// This machine with one pane attached, `api` listed and not open, an
/// invite of it waited on, another being made in the Share dialog, the
/// nearby watch looking, and chats watched for every other channel but
/// `free`.
fn all_but(free: usize) -> T {
    let mut w = connected(None, vec![terminal("api", TerminalState::Running)]);
    started(&mut w);
    let machine = w.machines.local_id().clone();
    w.invitations.insert(0, invitation(&machine));
    w.run(Command::Share, &[]).unwrap();
    w.share_make().unwrap();
    w.connect.nearby.looking = true;
    for i in 0..CHANNELS - 4 - free {
        w.open_chat(&ChatKey { machine: machine.clone(), session: SessionId::new(format!("c{i}")) });
    }
    w.take_effects();
    assert_eq!(w.channels_held(&machine), CHANNELS - free);
    w
}

/// An invite of `api` on `machine`, waited on.
fn invitation(machine: &super::super::super::machines::MachineId) -> Invitation {
    let invite = Invite {
        id: InviteId::for_tests(1),
        session: SessionId::new("api"),
        session_name: Some("api".into()),
        role: Role::Viewer,
        expires: std::time::SystemTime::now() + std::time::Duration::from_secs(600),
        uses: 1,
        waiting: true,
        anywhere: None,
    };
    let (session, code, line) = (SessionId::new("api"), "otter-lamp-49-river".into(), String::new());
    Invitation {
        window: WindowId::FIRST,
        machine: machine.clone(),
        session,
        invite,
        code,
        line,
        joined: false,
        asked: Vec::new(),
        notice: None,
    }
}

fn starts(effects: &[Effect]) -> usize {
    effects.iter().filter(|e| matches!(e, Effect::Start { .. })).count()
}

#[test]
fn a_new_terminal_past_the_channels_held_starts_nothing_and_says_why_in_the_apps_words() {
    let mut w = all_but(1);
    w.run(Command::SplitRight, &[]).unwrap();
    assert_eq!(starts(&w.take_effects()), 1);
    let machine = w.machines.local_id().clone();
    assert_eq!(w.channels_held(&machine), CHANNELS, "the last channel went to the starting terminal");
    assert_eq!(w.run(Command::SplitRight, &[]).unwrap_err().in_english(), REFUSED);
    assert_eq!(w.run(Command::NewTab, &[]).unwrap_err().in_english(), REFUSED);
    assert_eq!(w.run(Command::NewSession, &[]).unwrap_err().in_english(), REFUSED);
    assert_eq!(starts(&w.take_effects()), 0, "nothing is started");
}

#[test]
fn a_terminal_started_at_the_last_channel_attaches() {
    let mut w = all_but(1);
    w.run(Command::SplitRight, &[]).unwrap();
    // It asks for its attach (`started` checks) and shows its terminal.
    let pane = started(&mut w);
    assert_eq!(w.panes[&pane].status, Status::Live);
}

#[test]
fn a_listed_terminal_opened_past_the_channels_held_is_not_attached_and_says_why() {
    let mut w = all_but(0);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Attach { .. })), "no attach is sent: {effects:?}");
    let api = w.panes.values().find(|p| p.session.as_ref().is_some_and(|s| s.as_str() == "api")).unwrap();
    assert_eq!(api.status.as_str(), "failed");
    assert_eq!(api.status.note().in_english().as_deref(), Some(REFUSED));
}
