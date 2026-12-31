use super::super::ssh::EditorState::{CantTakePort, NeedsAddress, Ready};
use super::super::tests::connected_one;
use super::tests::with_stand_in;
use super::*;
use crate::language::InEnglish as _;
use crate::model::catalog::{Catalog, Installed};
use crate::model::commands::Command;
use crate::model::jump::Target;

/// Build, a machine this home is an Owner of, dialed with `ssh`; the
/// stand-in editors installed here (where an editor runs).
fn with_build(w: &mut Workspace, ssh: Option<yori_client::SshAddress>) -> MachineId {
    let local = w.machines.local_id().clone();
    let mut i = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    for name in ["yori-fake-editor", "yori-fake-editor-b"] {
        i.paths.insert(name.into(), format!("/b/{name}"));
    }
    w.installs.reached(&local);
    w.installs.take_asks();
    w.on_looked(&local, Ok(i));
    let fp = crate::model::machines::tests_support::fingerprint(3);
    w.on_machines(vec![yori_client::Machine {
        name: "build".into(),
        fingerprint: fp,
        addresses: vec!["10.0.0.3:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }]);
    w.take_effects();
    MachineId::of(&fp)
}

fn at(address: &str, port: Option<u16>) -> yori_client::SshAddress {
    yori_client::SshAddress { address: address.into(), port }
}

#[test]
fn another_machines_folder_opens_in_this_machines_editor_over_ssh_by_its_address() {
    // The remote form, run here through the login shell,
    // the address and the folder each one argument; a port only where
    // the form takes one.
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    let build = with_build(&mut w, Some(at("alice@build", None)));
    assert_eq!(w.pin_editor(&build).map(|(e, s)| (e.id.as_str(), s)), Some(("yori-fake-editor", Ready)));
    w.open_in_editor(&build, vec!["/home/alice/ci".into(), "/home/alice/web app".into()]).unwrap();
    let argv = |rest: &[&str]| {
        ["/bin/sh", "-l", "-c", crate::model::catalog::POSIX_RUN, "sh", "/b/yori-fake-editor"]
            .iter()
            .chain(rest)
            .map(|a| a.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        w.take_effects(),
        [
            Effect::Open { argv: argv(&["--remote", "alice@build", "/home/alice/ci"]), path: "/home/alice/ci".into() },
            Effect::Open {
                argv: argv(&["--remote", "alice@build", "/home/alice/web app"]),
                path: "/home/alice/web app".into()
            },
        ]
    );
    // With a port, the stand-in's form takes it in its own argument.
    let build = with_build(&mut w, Some(at("alice@build", Some(2222))));
    w.open_in_editor(&build, vec!["/src".into()]).unwrap();
    assert_eq!(
        w.take_effects(),
        [Effect::Open { argv: argv(&["--remote", "alice@build", "--port=2222", "/src"]), path: "/src".into() }]
    );
    // An editor whose form has no `{port}`: drawn disabled, saying why,
    // and nothing runs.
    let mut b = w.catalog.get("yori-fake-editor-b").unwrap().clone();
    b.remote = Some(["yori-fake-editor-b", "{ssh}", "{folder}"].map(String::from).to_vec());
    let entries: Vec<_> =
        w.catalog.entries().iter().cloned().map(|e| if e.id == b.id { b.clone() } else { e }).collect();
    w.catalog = Catalog::of(entries).0;
    w.editor = Some("yori-fake-editor-b".into());
    assert_eq!(w.pin_editor(&build).map(|(_, s)| s), Some(CantTakePort));
    let why = w.open_in_editor(&build, vec!["/src".into()]).unwrap_err().in_english();
    assert_eq!(why, "yori-fake-editor-b can't take a port: give build a Host in ~/.ssh/config and use that");
    let tooltip = CantTakePort.why_not("yori-fake-editor-b", "build").in_english();
    assert_eq!(tooltip.as_deref(), Some(why.as_str()), "the tooltip says the same");
    assert!(w.take_effects().is_empty());
    // An editor with no remote form draws no button on other machines.
    let mut entries = w.catalog.entries().to_vec();
    entries.iter_mut().for_each(|e| e.remote = None);
    w.catalog = Catalog::of(entries).0;
    assert!(w.pin_editor(&build).is_none());
    assert!(w.pin_editor(w.machines.local_id()).is_some(), "this machine's pins keep theirs");
}

#[test]
fn the_cards_and_the_buttons_words_carry_no_markdown_backticks() {
    // UI text, not Markdown: every refusal the card can show, and what
    // the editor button's tooltip adds.
    for bad in ["", "-oProxyCommand=sh", "alice@build box", "a\u{7}b", &"h".repeat(256)] {
        let why = at(bad, None).problem().unwrap_or_else(|| panic!("{bad:?} let through"));
        assert!(!why.contains('`'), "{bad:?}: {why}");
    }
    assert!(at("alice@build", Some(0)).problem().is_some_and(|why| !why.contains('`')));
    for state in [Ready, NeedsAddress, CantTakePort] {
        let why = state.why_not("yori-fake-editor", "build").in_english();
        assert!(!why.is_some_and(|why| why.contains('`')), "{state:?}");
    }
}

#[test]
fn with_no_address_the_editor_asks_for_one_then_opens_what_was_asked() {
    // The card, its field empty, the suggestions read
    // again; Enter records the address (the daemon decides), and once
    // it has, the folder opens with it.
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    let build = with_build(&mut w, None);
    assert_eq!(w.pin_editor(&build).map(|(_, s)| s), Some(NeedsAddress));
    let asks = NeedsAddress.why_not("yori-fake-editor", "build").in_english();
    assert_eq!(asks.as_deref(), Some("needs an SSH address for build"));
    w.open_in_editor(&build, vec!["/home/alice/ci".into()]).unwrap();
    let card = w.win().ssh_card.clone().expect("the card");
    assert_eq!((card.name.as_str(), card.text.as_str(), card.saving), ("build", "", false));
    assert_eq!(w.take_effects(), [Effect::Connect(crate::model::connect::ConnectEffect::Prepare)]);
    // Refused here as the daemon would: nothing is sent.
    w.ssh_card_type("-oProxyCommand=sh");
    let refused = w.ssh_card_save().unwrap_err().in_english();
    assert!(refused.contains("can't start with a dash"), "{refused}");
    assert!(!refused.contains('`'), "UI text carries no Markdown backticks: {refused}");
    assert!(w.win().ssh_card.as_ref().unwrap().error.is_some());
    assert!(w.take_effects().is_empty());
    for _ in 0.."-oProxyCommand=sh".len() {
        w.ssh_card_key(Some("backspace"), "");
    }
    // Typed (control characters left out), then Enter.
    w.ssh_card_key(None, "alice@bu\u{7}ild");
    assert_eq!(w.win().ssh_card.as_ref().unwrap().text, "alice@build");
    assert_eq!(w.win().ssh_card.as_ref().unwrap().error, None, "typing clears the refusal");
    w.ssh_card_key(Some("enter"), "");
    assert!(w.win().ssh_card.as_ref().unwrap().saving);
    let ssh = Some(at("alice@build", None));
    assert_eq!(w.take_effects(), [Effect::SetSsh { machine: build.clone(), ssh: ssh.clone() }]);
    // Refused by the daemon: the card says why and stays.
    w.on_ssh_set(&build, ssh.clone(), Err("no machine is called \"build\"".into()));
    let card = w.win().ssh_card.clone().unwrap();
    assert!(!card.saving && card.error.in_english().as_deref() == Some("no machine is called \"build\""));
    assert!(w.take_effects().is_empty());
    // Recorded: closed, and the folder opens over ssh at once.
    w.ssh_card_save().unwrap();
    w.take_effects();
    w.on_ssh_set(&build, ssh.clone(), Ok(()));
    assert!(w.win().ssh_card.is_none());
    assert_eq!(w.machines.get(&build).unwrap().ssh, ssh);
    let opened = w.take_effects();
    assert!(
        matches!(&opened[..], [Effect::Open { argv, .. }] if argv.ends_with(&["--remote".into(), "alice@build".into(), "/home/alice/ci".into()])),
        "{opened:?}"
    );
}

#[test]
fn set_ssh_card_validates_suggestions_ports_and_targets() {
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    let build = with_build(&mut w, Some(at("alice@build", None)));
    // A paste past 255 bytes is kept whole, and refused when saved.
    w.run(Command::SetSsh, &["build".into()]).unwrap();
    w.take_effects();
    w.ssh_card_key(None, &"h".repeat(300));
    assert_eq!(w.win().ssh_card.as_ref().unwrap().text.len(), "alice@build".len() + 300);
    assert!(w.ssh_card_save().unwrap_err().in_english().contains("at most 255 bytes"));
    assert!(w.take_effects().is_empty());
    w.win_mut().ssh_card = None;
    // From Jump anywhere, to change it: its address in the field; a
    // suggestion picked; Escape closes, sending nothing.
    w.connect.hosts = vec!["ci-box".into()];
    w.run(Command::SetSsh, &["build".into()]).unwrap();
    assert_eq!(w.win().ssh_card.as_ref().unwrap().text, "alice@build");
    assert!(w.win().ssh_card.as_ref().unwrap().opens.is_empty());
    w.ssh_card_suggest("ci-box").unwrap();
    assert_eq!(w.win().ssh_card.as_ref().unwrap().text, "ci-box");
    assert!(w.ssh_card_suggest("elsewhere").is_err());
    w.ssh_card_key(Some("escape"), "");
    assert!(w.win().ssh_card.is_none());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::SetSsh { .. })));
    // A port it has is kept while the address stays, and goes with a new one.
    let ported = Some(at("alice@build", Some(2222)));
    w.on_ssh_set(&build, ported.clone(), Ok(()));
    w.run(Command::SetSsh, &["build".into()]).unwrap();
    w.take_effects();
    w.ssh_card_save().unwrap();
    assert_eq!(w.take_effects(), [Effect::SetSsh { machine: build.clone(), ssh: ported }]);
    w.win_mut().ssh_card = None;
    w.run(Command::SetSsh, &["build".into()]).unwrap();
    w.take_effects();
    w.ssh_card_key(None, "2");
    w.ssh_card_save().unwrap();
    assert_eq!(w.take_effects(), [Effect::SetSsh { machine: build.clone(), ssh: Some(at("alice@build2", None)) }]);
    w.win_mut().ssh_card = None;
    // This machine needs none; an unknown one is refused.
    let local = w.machines.local_id().as_str().to_string();
    assert!(w.run(Command::SetSsh, &[local]).unwrap_err().in_english().contains("open here"));
    assert!(w.run(Command::SetSsh, &["nowhere".into()]).is_err());
    assert!(w.run(Command::SetSsh, &[]).is_err());
}

#[test]
fn an_address_set_elsewhere_reaches_the_button_with_the_machines_list() {
    // The daemon's `Machines` event has the list read
    // again; the button follows it with no focus change.
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    let build = with_build(&mut w, None);
    assert_eq!(w.pin_editor(&build).map(|(_, s)| s), Some(NeedsAddress));
    with_build(&mut w, Some(at("ci-box", None)));
    assert_eq!(w.pin_editor(&build).map(|(_, s)| s), Some(Ready));
    assert_eq!(w.machines.get(&build).unwrap().ssh, Some(at("ci-box", None)));
    // Jump anywhere lists the card for it, saying the address.
    w.run(Command::Jump, &[]).unwrap();
    let items = w.jump_items();
    let item = items.iter().find(|i| matches!(&i.target, Target::SshAddress(m) if m == build.as_str())).unwrap();
    assert_eq!(item.in_english(), ("SSH address for build…".into(), "machine · ssh ci-box".into()));
}
