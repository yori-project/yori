//! Unit tests for remote-only (daemonless) workspace mode (Gate M9e).

use super::tests::{dialed, with_machines};
use crate::model::commands::Command;
use crate::model::connect::ConnectNotice;
use crate::model::machines::Reach;
use crate::model::sidebar::{Row, rows};
use yori_client::Gives;

const SAMPLE_KEY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn remote_only_hides_local_machine_and_never_starts_local_shell() {
    let (mut w, _, _) = with_machines();
    // Reset to a fresh unconnected remote-only workspace.
    w.machines.list.truncate(1);
    w.machines.local_mut().listed = false;
    w.machines.remote_only = true;
    w.on_connected_mode(true);
    assert!(w.win().quick_start.is_none(), "local quick-start guide must be dismissed in remote-only mode");
    let effects = w.take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, super::Effect::Start { .. })),
        "remote-only must never auto-start a local shell"
    );
    let (placed, _) = rows(&w);
    assert!(
        !placed.iter().any(|p| p.row == Row::Machine(w.machines.local_id().clone())),
        "local machine row must be hidden in remote-only sidebar"
    );
    assert!(w.machines.starred_now().is_err(), "no remote servers paired yet");
    assert!(w.update_pill().is_none());
    assert!(w.run(Command::OpenPairing, &[]).is_err());
    assert!(w.run(Command::UpdateAll, &[]).is_err());
}

#[test]
fn remote_only_stars_first_paired_server_and_uses_ssh_bootstrap() {
    let (mut w, build, _) = with_machines();
    w.on_connected_mode(true);
    w.on_machines(vec![dialed("build", 3, Gives::Owner)]);
    w.machines.get_mut(&build).unwrap().reach = Reach::online(Default::default());
    w.machines.get_mut(&build).unwrap().listed = true;

    let (placed, _) = rows(&w);
    let machine_rows: Vec<_> = placed
        .iter()
        .filter_map(|p| match &p.row {
            Row::Machine(id) => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(machine_rows, vec![build.clone()], "only paired Linux servers appear");
    assert_eq!(w.machines.starred_now().unwrap().id, build);

    // SSH install in remote-only mode opens the copyable bootstrap step instead of a local PTY.
    w.on_connect(ConnectNotice::Prepared {
        hosts: vec!["build".into()],
        yori: None,
        device_key: Some(SAMPLE_KEY.into()),
    });
    w.install("deploy@build.example.com", None).unwrap();
    assert_eq!(w.connect.shows(), "bootstrap");
    let boot = w.connect.bootstrap.as_ref().unwrap();
    assert!(boot.command.contains(SAMPLE_KEY));
    assert!(boot.command.contains("deploy@build.example.com"));
    w.connect_back().unwrap();
    assert_eq!(w.connect.shows(), "list");
}
