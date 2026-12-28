//! What the window is told of an effect refused while the daemon isn't
//! connected.

use super::*;
use crate::model::files::{Asker, Refusal};
use crate::model::forwards::{Asker as ForwardAsker, ForwardsEffect, ForwardsNotice};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::worktrees::{WorktreesEffect, WorktreesNotice};
use yori_client::{SessionId, TerminalId};

#[test]
fn a_disconnected_fork_is_refused_for_the_provisional_pane() {
    let fork = Effect::ForkConversation(crate::model::workspace::ForkRequest {
        machine: MachineId::new("far"),
        pane: PaneId(7),
        terminal: TerminalId::new("source"),
        size: yori_client::Size::new(80, 24),
        keep: true,
    });
    let answer = refusal(fork, Said::AsSent("not connected".into()));
    assert!(
        matches!(answer, Some(Notice::ForkRefused { pane: PaneId(7), why }) if why.in_english() == "not connected")
    );
}

#[test]
fn every_edit_listing_and_read_is_answered_with_why_and_nothing_else_is_told() {
    let m = || MachineId::new("far");
    let why = || Said::AsSent("not connected".into());
    let told = |effect| refusal(effect, why());
    let arrange = Effect::Arrange {
        machine: m(),
        session: SessionId::new("s"),
        op: 1,
        edit: yori_client::Arrange::CloseTab(yori_client::TabId::fresh()),
    };
    assert!(matches!(told(arrange), Some(Notice::Arranged { op: 1, result: Err(w) }) if w == why()));
    let moved = Effect::MovePrivate { machine: m(), terminal: TerminalId::new("t"), op: 2 };
    assert!(matches!(told(moved), Some(Notice::MovedPrivate { op: 2, result: Err(w) }) if w == why()));
    let pins = Effect::EditPins {
        machine: m(),
        op: 3,
        edit: yori_client::PinEdit::Unpin(yori_client::PinItem::Pin(yori_client::PinId::fresh())),
    };
    assert!(matches!(told(pins), Some(Notice::PinsEdited { op: 3, result: Err(w) }) if w == why()));
    let list = Effect::ListFolder { machine: m(), path: "/src".into(), asker: Asker::Sidebar };
    assert!(matches!(
        told(list),
        Some(Notice::Listed { machine, path, asker: Asker::Sidebar, result: Err(w) })
            if machine == m() && path == "/src" && w == Refusal::Other(why())
    ));
    let read = Effect::ReadFile { machine: m(), pane: PaneId(4), path: "/a".into(), known: None };
    assert!(matches!(told(read), Some(Notice::Read { pane: PaneId(4), result: Err(w) }) if w == why()));
    let ssh = Effect::SetSsh { machine: m(), ssh: None };
    assert!(
        matches!(told(ssh), Some(Notice::SshSet { machine, ssh: None, result: Err(w) }) if machine == m() && w == why())
    );
    let relay = Effect::SetRelay { machine: m(), on: true };
    assert!(
        matches!(told(relay), Some(Notice::RelaySet { machine, on: true, result: Err(w) }) if machine == m() && w == why())
    );
    let named = Effect::NameMachine { machine: m(), name: "box".into() };
    assert!(
        matches!(told(named), Some(Notice::Named { machine, name, result: Err(w) }) if machine == m() && name == "box" && w == why())
    );
    let forget = Effect::Forget { machine: m(), leave: Vec::new(), forget: true };
    assert!(matches!(told(forget), Some(Notice::NotForgotten { machine, why: w }) if machine == m() && w == why()));
    let worktrees = Effect::Worktrees(WorktreesEffect::List { machine: m() });
    assert!(matches!(
        told(worktrees),
        Some(Notice::Worktrees(WorktreesNotice::Listed { machine, result: Err(w) })) if machine == m() && w == why()
    ));
    for unanswered in [Effect::Refresh, Effect::GitCheck { machine: m() }] {
        assert!(told(unanswered).is_none());
    }
}

#[test]
fn forwards_is_answered_with_why_while_unconnected() {
    let m = MachineId::new("far");
    let why = Said::AsSent("not connected".into());
    let forwards =
        Effect::Forwards(ForwardsEffect::Open { machine: m.clone(), port: 3000, asker: ForwardAsker::Command });
    assert!(matches!(
        refusal(forwards, why.clone()),
        Some(Notice::Forwards(ForwardsNotice::Opened { machine, port: 3000, asker: ForwardAsker::Command, result: Err(w) }))
            if machine == m && w == why
    ));
}

/// An editor asks nothing of the daemon: with none there, it is started, and
/// one that gives up is told with what it was to open.
#[cfg(unix)]
#[test]
fn an_editor_opens_while_unconnected_and_one_that_gives_up_is_told() {
    let home = std::env::temp_dir().join(format!("yori-unconnected-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let mut options = yori_client::Options::new(&home);
    // Never a real daemon started for it: there is no such program.
    options.yori = Some(home.join("no-yori"));
    options.start_again = false;
    let (woken, wakes) = std::sync::mpsc::channel();
    let mut bridge = crate::bridge::Bridge::start(options, Default::default(), move || {
        let _ = woken.send(());
    })
    .unwrap();
    let ran = home.join("ran");
    let script = format!("touch '{}'; exit 3", ran.display());
    let argv = ["/bin/sh", "-c", &script].map(String::from).to_vec();
    bridge.send(Effect::Open { argv, path: "/cfg/languages/ja.toml".into() });
    assert!(bridge.flush());
    let by = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let told = loop {
        let told = bridge.notices().into_iter().find_map(|notice| match notice {
            Notice::NotOpened(why) => Some(why.in_english()),
            _ => None,
        });
        if let Some(told) = told {
            break told;
        }
        let left = by.saturating_duration_since(std::time::Instant::now());
        wakes.recv_timeout(left).expect("told in time");
    };
    assert_eq!(told, "/cfg/languages/ja.toml couldn't be opened");
    assert!(ran.exists());
    assert!(!home.join("daemon.log").exists(), "no daemon was started");
    drop(bridge);
    let _ = std::fs::remove_dir_all(&home);
}
