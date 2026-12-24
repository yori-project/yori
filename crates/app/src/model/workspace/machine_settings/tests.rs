use super::super::tests::{T, dialed, far_shell, kai_gives, started, with_machines};
use super::*;
use crate::language::InEnglish as _;
use crate::language::{Theirs, messages};
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use yori_client::{Event, SessionId};

#[test]
fn settings_machines_opens_the_tab_on_machines_and_the_choice_is_kept_for_this_run() {
    let (mut w, _, _) = with_machines();
    w.run(Command::Settings, &[]).unwrap();
    assert_eq!(w.settings_section, Section::General, "it opens on General");
    w.run(Command::SettingsMachines, &[]).unwrap();
    assert!(w.settings_shown());
    assert_eq!(w.settings_section, Section::Machines);
    w.run(Command::ClosePane, &[]).unwrap();
    w.run(Command::Settings, &[]).unwrap();
    assert_eq!(w.settings_section, Section::Machines, "kept");
    w.show_section(Section::General);
    assert_eq!(w.settings_section, Section::General);
}

#[test]
fn the_cards_are_in_the_sidebars_order_and_say_what_each_gives() {
    let (w, build, kai) = with_machines();
    let ids: Vec<&MachineId> = w.machine_cards().iter().map(|m| &m.id).collect();
    assert_eq!(ids, [&build, &kai]);
    assert_eq!(gives(w.machines.get(&build).unwrap()).in_english(), "owner of that machine");
    assert_eq!(gives(w.machines.get(&kai).unwrap()).in_english(), "Viewer in pairing");
    assert_eq!(grouped(&build).split(' ').count(), 4);
}

#[test]
fn a_rename_is_sent_by_fingerprint_on_enter_and_escape_or_a_click_elsewhere_puts_it_back() {
    let (mut w, build, _) = with_machines();
    w.take_effects();
    w.run(Command::SettingsMachines, &[]).unwrap();
    // Opening it finds the `yori` an update runs.
    assert_eq!(w.take_effects(), [Effect::Connect(crate::model::connect::ConnectEffect::Prepare)]);
    w.type_in_card(&build, CardField::Name).unwrap();
    assert!(w.machine_settings_keys());
    w.card_key(Some("backspace"), "");
    w.card_key(None, "\u{7}x");
    assert_eq!(w.machine_settings.typing.as_ref().unwrap().text, "builx");
    w.card_key(Some("escape"), "");
    assert!(w.machine_settings.typing.is_none(), "put back");
    assert!(w.take_effects().is_empty(), "nothing renamed");
    // Enter applies: by the machine's id (its fingerprint), trimmed.
    w.type_in_card(&build, CardField::Name).unwrap();
    for _ in 0..5 {
        w.card_key(Some("backspace"), "");
    }
    w.card_key(None, "  dev ");
    w.card_key(Some("enter"), "");
    assert_eq!(w.take_effects(), [Effect::NameMachine { machine: build.clone(), name: "dev".into() }]);
    assert!(w.machine_settings.typing.as_ref().unwrap().saving);
    // Refused in the daemon's words: the text stays, to fix.
    w.on_named(&build, "dev", Err("another machine is already called \"dev\"".into()));
    let t = w.machine_settings.typing.clone().unwrap();
    assert_eq!((t.text.as_str(), t.saving), ("  dev ", false));
    let said = w.machine_settings.cards[&build].name.clone().unwrap();
    assert!(said.refused && said.text.in_english().contains("already called"));
    // Done: the field lets go, the card says so, and the name shows at once.
    w.card_key(Some("enter"), "");
    w.take_effects();
    w.on_named(&build, "dev", Ok(()));
    assert!(w.machine_settings.typing.is_none());
    assert_eq!(w.machine_settings.cards[&build].name, CardLine::done(messages::machines::renamed()));
    // The daemon's list says it.
    w.on_machines(vec![dialed("dev", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert_eq!(w.machines.get(&build).unwrap().name, "dev");
    // The same name sends nothing; a click elsewhere puts it back.
    w.type_in_card(&build, CardField::Name).unwrap();
    w.card_key(Some("enter"), "");
    assert!(w.take_effects().is_empty() && w.machine_settings.typing.is_none());
    w.type_in_card(&build, CardField::Name).unwrap();
    w.card_key(None, "zzz");
    w.leave_card_field();
    assert!(w.take_effects().is_empty());
    // This machine's own name isn't changed here.
    let local = w.machines.local_id().clone();
    assert!(w.type_in_card(&local, CardField::Name).unwrap_err().in_english().contains("config.toml"));
    // `machine.rename`: the same request.
    w.run(Command::RenameMachine, &["dev".into(), "ci".into()]).unwrap();
    assert_eq!(w.take_effects(), [Effect::NameMachine { machine: build, name: "ci".into() }]);
    assert!(w.run(Command::RenameMachine, &["dev".into()]).is_err());
}

#[test]
fn a_rename_shows_the_name_the_daemon_keeps_never_the_text_as_typed() {
    // The daemon cleans a name (`/` and `:` made `-`, unsafe characters
    // such as a bidi override dropped) and says it in its list.
    let (mut w, build, _) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.type_in_card(&build, CardField::Name).unwrap();
    for _ in 0.."build".len() {
        w.card_key(Some("backspace"), "");
    }
    w.card_key(None, "a/b");
    w.card_key(Some("enter"), "");
    w.take_effects();
    w.on_named(&build, "a/b", Ok(()));
    assert_eq!(w.machine_settings.cards[&build].name, CardLine::done(messages::machines::renamed()));
    assert_eq!(w.machines.get(&build).unwrap().name, "build", "not the text as typed");
    w.on_machines(vec![dialed("a-b", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert_eq!(w.machines.get(&build).unwrap().name, "a-b");
    // A list heard before the answer, cleaned: no "renamed elsewhere".
    w.type_in_card(&build, CardField::Name).unwrap();
    w.card_key(None, "\u{202E}");
    w.card_key(Some("enter"), "");
    assert_eq!(w.machine_settings.typing.as_ref().unwrap().text, "a-b\u{202E}");
    w.on_machines(vec![dialed("a-b2", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert_eq!(w.machine_settings.typing.as_ref().unwrap().elsewhere, None);
    w.on_named(&build, "a-b\u{202E}", Ok(()));
    assert!(w.machine_settings.typing.is_none());
    assert!(!w.machines.get(&build).unwrap().name.contains('\u{202E}'));
    // `machine.rename` takes the same answer: the name never written here.
    w.run(Command::RenameMachine, &["a-b2".into(), "evil\u{202E}".into()]).unwrap();
    w.on_named(&build, "evil\u{202E}", Ok(()));
    assert_eq!(w.machines.get(&build).unwrap().name, "a-b2");
}

#[test]
fn a_question_the_card_no_longer_offers_is_closed_doing_nothing() {
    // kai-box away: "Remove anyway…" asked; it reconnects before the answer.
    let (mut w, _, kai) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.ask_on_card(&kai, Question::RemoveAnyway).unwrap();
    w.take_effects();
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(3)));
    assert!(w.confirm_card_question().unwrap_err().in_english().contains("changed meanwhile"));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Forget { .. })), "nothing sent");
    assert_eq!(w.machine_settings.asking(), None);
}

#[test]
fn only_an_ssh_address_sent_from_a_card_is_answered_on_it() {
    let (mut w, build, _) = with_machines();
    let at = |a: &str| Some(SshAddress { address: a.into(), port: None });
    w.run(Command::SettingsMachines, &[]).unwrap();
    // The card has state (Copy), but sent nothing: the SSH address
    // card's answers are that card's, its refusal said in the footer.
    w.copied_fingerprint(&build);
    assert!(!w.on_card_ssh_set(&build, &at("alice@build"), &Ok(())));
    assert_eq!(w.machine_settings.cards[&build].ssh, None);
    w.on_ssh_set(&build, at("x"), Err("no machine is called \"build\"".into()));
    assert_eq!(w.message_says().as_deref(), Some("no machine is called \"build\""));
    // Sent from the card: answered on it, once.
    w.type_in_card(&build, CardField::Ssh).unwrap();
    w.card_key(None, "alice@build");
    w.card_key(Some("enter"), "");
    assert!(w.on_card_ssh_set(&build, &at("alice@build"), &Ok(())));
    assert_eq!(w.machine_settings.cards[&build].ssh, CardLine::done(messages::settings::saved()));
    assert!(!w.on_card_ssh_set(&build, &at("alice@build"), &Ok(())), "answered once");
}

#[test]
fn copied_clears_on_the_next_action_and_closing_the_tab_closes_its_question() {
    let (mut w, build, _) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.copied_fingerprint(&build);
    assert!(w.machine_settings.cards[&build].copied);
    w.ask_on_card(&build, Question::Remove).unwrap();
    assert!(!w.machine_settings.cards[&build].copied);
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(w.machine_settings.asking(), None, "gone with the tab");
    // A name field holds 256 characters at most.
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.type_in_card(&build, CardField::Name).unwrap();
    w.type_card_text(&"n".repeat(1000));
    assert_eq!(w.machine_settings.typing.as_ref().unwrap().text.chars().count(), MAX_NAME_TYPED);
}

#[test]
fn a_name_typed_while_renamed_elsewhere_is_kept_and_the_card_says_so() {
    let (mut w, build, _) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.type_in_card(&build, CardField::Name).unwrap();
    w.card_key(None, "-new");
    w.on_machines(vec![dialed("ci", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    let t = w.machine_settings.typing.clone().unwrap();
    assert_eq!((t.text.as_str(), t.elsewhere.as_deref()), ("build-new", Some("ci")));
    // Escape takes the new name.
    w.card_key(Some("escape"), "");
    assert_eq!(w.machines.get(&build).unwrap().name, "ci");
    // Its own rename heard before its answer is no news.
    w.type_in_card(&build, CardField::Name).unwrap();
    w.card_key(None, "2");
    w.card_key(Some("enter"), "");
    w.on_machines(vec![dialed("ci2", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert_eq!(w.machine_settings.typing.as_ref().unwrap().elsewhere, None);
    // A removed machine's card goes, its field with it.
    w.on_machines(vec![dialed("kai-box", 4, kai_gives())]);
    assert!(w.machine_settings.typing.is_none());
    assert!(!w.machine_settings.cards.contains_key(&build));
}

#[test]
fn an_ssh_address_keeps_its_port_while_it_is_the_same_and_clear_takes_it_away() {
    let (mut w, build, _) = with_machines();
    let at = |a: &str, port| Some(SshAddress { address: a.into(), port });
    w.machines.get_mut(&build).unwrap().ssh = at("alice@build", Some(2222));
    w.take_effects();
    w.type_in_card(&build, CardField::Ssh).unwrap();
    w.take_effects();
    // Refused here as the daemon would: nothing sent.
    for _ in 0.."alice@build".len() {
        w.card_key(Some("backspace"), "");
    }
    w.card_key(None, "-oProxyCommand=sh");
    w.card_key(Some("enter"), "");
    assert!(w.take_effects().is_empty());
    assert!(w.machine_settings.cards[&build].ssh.as_ref().unwrap().refused);
    w.card_key(Some("escape"), "");
    // Another address: its port goes.
    w.type_in_card(&build, CardField::Ssh).unwrap();
    w.take_effects();
    w.card_key(None, "2");
    w.card_key(Some("enter"), "");
    assert_eq!(w.take_effects(), [Effect::SetSsh { machine: build.clone(), ssh: at("alice@build2", None) }]);
    assert!(w.on_card_ssh_set(&build, &at("alice@build2", None), &Ok(())));
    assert!(w.machine_settings.typing.is_none());
    assert_eq!(w.machine_settings.cards[&build].ssh, CardLine::done(messages::settings::saved()));
    // Clear.
    w.clear_card_ssh(&build).unwrap();
    assert_eq!(w.take_effects(), [Effect::SetSsh { machine: build.clone(), ssh: None }]);
}

#[test]
fn removing_asks_on_the_card_closes_its_panes_and_forgets_it() {
    let (mut w, build, pane) = far_shell(5);
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.take_effects();
    w.ask_on_card(&build, Question::Remove).unwrap();
    let text = w.card_question(&build, Question::Remove).in_english().unwrap();
    assert_eq!(
        text,
        "Remove build? This home stops reaching it; its open pane here closes. Its sessions keep running there. \
             This home's chats of its sessions are deleted at once. To use it again, pair or connect it again."
    );
    assert!(w.machine_settings_keys(), "Escape cancels");
    assert_eq!(w.machine_settings.reveal.as_ref(), Some(&build), "brought into view");
    w.card_key(Some("escape"), "");
    assert_eq!(w.machine_settings.asking(), None);
    assert!(w.take_effects().is_empty());
    w.ask_on_card(&build, Question::Remove).unwrap();
    w.confirm_card_question().unwrap();
    assert!(!w.panes.contains_key(&pane), "its pane closed");
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Forget { machine: build.clone(), leave: vec![], forget: true }), "{effects:?}");
    // Refused: said on the card.
    w.on_not_forgotten(&build, "couldn't remove it: no".into());
    assert!(w.machine_settings.cards[&build].foot.as_ref().unwrap().refused);
    // Gone: its card goes.
    w.on_machines(vec![dialed("kai-box", 4, kai_gives())]);
    assert!(!w.machine_settings.cards.contains_key(&build));
}

#[test]
fn a_machine_that_only_shares_sessions_is_left_or_while_away_removed_anyway() {
    let (mut w, _, kai) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    // Not connected: leaving is refused, saying why; "Remove anyway…" is offered.
    assert_eq!(foot(w.machines.get(&kai).unwrap()), Foot::LeaveOrRemoveAnyway);
    assert!(w.ask_on_card(&kai, Question::Leave).unwrap_err().in_english().contains("isn't connected"));
    assert!(w.ask_on_card(&kai, Question::Remove).is_err());
    w.ask_on_card(&kai, Question::RemoveAnyway).unwrap();
    assert_eq!(
        w.card_question(&kai, Question::RemoveAnyway).in_english().unwrap(),
        "Stop reaching kai-box? Your access there stays until you leave from a connected machine or its owner \
             removes you. This home's chats of its sessions are deleted at once."
    );
    w.confirm_card_question().unwrap();
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Forget { machine: kai.clone(), leave: vec![], forget: true }), "{effects:?}");
    // Connected: Leave…, every session it shares left, then forgotten.
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(3)));
    assert_eq!(foot(w.machines.get(&kai).unwrap()), Foot::Leave);
    w.ask_on_card(&kai, Question::Leave).unwrap();
    assert_eq!(
        w.card_question(&kai, Question::Leave).in_english().unwrap(),
        "Leave pairing on kai-box? You stop watching; joining again needs a new invite. This home stops \
             reaching kai-box. This home's chats of its sessions are deleted at once."
    );
    w.confirm_card_question().unwrap();
    let effects = w.take_effects();
    let pair = SessionId::new("pair");
    assert!(effects.contains(&Effect::Forget { machine: kai, leave: vec![pair], forget: true }), "{effects:?}");
}

#[test]
fn a_card_updates_its_machine_in_a_terminal_of_its_own_and_says_how_it_went() {
    let (mut w, build, kai) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    let local = w.machines.local_id().clone();
    // Compared with this app's version.
    w.on_build(&local, Some(crate::model::machines::tests_support::build(app_version())), std::time::SystemTime::now());
    w.on_build(
        &build,
        Some(crate::model::machines::tests_support::build("0.0.9+aaaaaaa")),
        std::time::SystemTime::now(),
    );
    let card = |w: &T, m: &MachineId| {
        w.machine_settings_json(std::time::SystemTime::now())["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == m.as_str())
            .unwrap()["version"]
            .clone()
    };
    assert_eq!(card(&w, &build)["compared"], "behind");
    assert_eq!(card(&w, &build)["shown"], "0.0.9 (aaaaaaa)");
    // Not from here without an SSH address, nor one that only shares.
    assert!(w.update_machine(&build, Update::Match).unwrap_err().in_english().contains("SSH address"));
    assert_eq!(card(&w, &build)["offers"], serde_json::json!([]));
    assert!(w.update_machine(&kai, Update::To(None)).unwrap_err().in_english().contains("its owner updates it"));
    w.machines.get_mut(&build).unwrap().ssh = Some(SshAddress { address: "deploy@build".into(), port: Some(2222) });
    w.connect.yori = Some("/opt/yori".into());
    assert_eq!(card(&w, &build)["offers"], serde_json::json!(["match", "version"]));
    w.take_effects();

    // To match this machine: `yori connect` again, in a tab of its own.
    w.run(Command::MatchMachine, &["build".into()]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::Start { machine, what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    assert_eq!(machine, &local, "run on this machine");
    let argv = ["/opt/yori", "connect", "deploy@build", "--port", "2222", "--yes"].map(String::from);
    assert_eq!(what.command.as_deref(), Some(argv.as_slice()));
    w.effects = effects;
    let pane = started(&mut w);
    assert_eq!(card(&w, &build)["updating"], true);
    assert_eq!(card(&w, &build)["offers"], serde_json::json!([]), "one at a time");
    assert!(w.update_machine(&build, Update::To(None)).unwrap_err().in_english().contains("being updated already"));
    w.on_pane_event(pane, Event::Exited(Some(0)));
    assert_eq!(card(&w, &build)["said"]["text"], "Updated");
    assert!(w.layout.tab_of(pane).is_none(), "done: its tab closed");

    // A version, over SSH; one that fails keeps its tab, to read.
    w.type_in_card(&build, CardField::Version).unwrap();
    w.card_key(None, "0.2");
    w.card_key(Some("enter"), "");
    assert!(card(&w, &build)["said"]["text"].as_str().unwrap().contains("isn't a version"));
    w.type_in_card(&build, CardField::Version).unwrap();
    w.card_key(None, "v0.3.0");
    w.card_key(Some("enter"), "");
    let effects = w.take_effects();
    let Some(Effect::Start { what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    let argv = ["ssh", "-p", "2222", "--", "deploy@build", ".local/bin/yori", "update", "0.3.0"].map(String::from);
    assert_eq!(what.command.as_deref(), Some(argv.as_slice()));
    w.effects = effects;
    let pane = started(&mut w);
    w.on_pane_event(pane, Event::Exited(Some(1)));
    assert!(card(&w, &build)["said"]["refused"].as_bool().unwrap());
    assert!(w.layout.tab_of(pane).is_some(), "failed: its tab stays");

    // This machine: asked of its own daemon, the latest with no version,
    // never in a tab.
    let this = w.machine_settings_json(std::time::SystemTime::now())["this"]["version"].clone();
    assert_eq!(this["offers"], serde_json::json!(["version"]), "the same as this app");
    assert_eq!(this["compared"], "same");
    w.take_effects();
    w.run(Command::UpdateMachine, &["laptop".into()]).unwrap();
    assert_eq!(w.take_effects(), [Effect::UpdateMachine { machine: local, version: None }]);
}

#[test]
fn update_all_updates_this_machine_then_every_server_to_match_it() {
    let (mut w, build, _) = with_machines();
    let local = w.machines.local_id().clone();
    w.run(Command::SettingsMachines, &[]).unwrap();
    // Reached, with an SSH address: matched to this app, a local build
    // with no release to ask its daemon for, over SSH.
    let m = w.machines.get_mut(&build).unwrap();
    m.reach = Reach::online(std::time::Duration::from_millis(4));
    m.ssh = Some(SshAddress { address: "deploy@build".into(), port: None });
    w.connect.yori = Some("/opt/yori".into());
    w.take_effects();
    let started_command = |w: &mut T| -> (Vec<String>, PaneId) {
        let effects = w.take_effects();
        let Some(Effect::Start { what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
            panic!("{effects:?}")
        };
        let argv = what.command.clone().unwrap();
        w.effects = effects;
        (argv, started(w))
    };
    w.run(Command::UpdateAll, &[]).unwrap();
    let first = Effect::UpdateMachine { machine: local.clone(), version: None };
    assert_eq!(w.take_effects(), [first], "this machine first, to the latest, through its daemon");
    let app = w.machine_settings_json(std::time::SystemTime::now())["app"].clone();
    assert_eq!(app["updating"], true);
    assert_eq!(app["said"]["text"], "Updating this machine, then 1 server");
    assert!(w.update_all().unwrap_err().in_english().contains("being updated already"));
    // Done, on a local build: each server matches this app, in a tab of
    // its own.
    w.on_updated(&local, Ok("0.3.0+bbbbbbb.local".into()));
    let (argv, _) = started_command(&mut w);
    assert_eq!(argv, ["/opt/yori", "connect", "deploy@build", "--yes"].map(String::from));
    let app = w.machine_settings_json(std::time::SystemTime::now())["app"].clone();
    assert_eq!(app["updating"], false);
    assert!(app["said"]["text"].as_str().unwrap().contains("1 server updating"), "{app}");
}

#[test]
fn update_all_leaves_the_servers_when_this_machine_fails() {
    let (mut w, build, _) = with_machines();
    w.machines.get_mut(&build).unwrap().ssh = Some(SshAddress { address: "deploy@build".into(), port: None });
    let local = w.machines.local_id().clone();
    w.update_all().unwrap();
    w.on_updated(&local, Err("no such release".into()));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })), "no server touched");
    let said = w.machine_settings.all_said.clone().unwrap();
    assert!(said.refused && said.text.in_english().contains("the servers were left as they are"), "{said:?}");
}

/// A machine reached, whose daemon updates it when asked.
fn asks(w: &mut T, m: &MachineId) {
    let v = w.machines.get_mut(m).unwrap();
    if v.reach != Reach::Local {
        v.reach = Reach::online(std::time::Duration::from_millis(4));
    }
}

#[test]
fn a_machine_whose_daemon_can_be_asked_is_updated_through_it_with_no_tab_and_no_ssh() {
    let (mut w, build, _) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    asks(&mut w, &build);
    w.on_build(
        &build,
        Some(crate::model::machines::tests_support::build("0.1.0+aaaaaaa")),
        std::time::SystemTime::now(),
    );
    w.take_effects();
    // No SSH address needed.
    w.run(Command::UpdateMachine, &["build".into(), "0.2.0".into()]).unwrap();
    let effects = w.take_effects();
    assert_eq!(effects, [Effect::UpdateMachine { machine: build.clone(), version: Some("0.2.0".into()) }]);
    assert_eq!(w.machine_settings.cards[&build].updating, Some(Updating::Daemon));
    assert_eq!(w.machine_settings.cards[&build].update.as_ref().unwrap().text.in_english(), "Updating to 0.2.0…");
    assert!(w.update_machine(&build, Update::To(None)).unwrap_err().in_english().contains("being updated already"));
    // Its daemon restarts onto the new build: the new connection's welcome
    // says it, here before the update's report is read.
    let new = crate::model::machines::tests_support::build("0.2.0+a1b2c3d");
    w.on_build(&build, Some(new.clone()), std::time::SystemTime::now());
    w.on_updated(&build, Ok("0.2.0+a1b2c3d".into()));
    assert_eq!(
        w.machine_settings.cards[&build].update.as_ref().unwrap().text.in_english(),
        "Updated to 0.2.0 (a1b2c3d)"
    );
    assert_eq!(w.machines.get(&build).unwrap().build(), Some(&new), "the build its daemon said, kept");
    assert!(w.take_effects().is_empty(), "nothing asked of it");
    // A refusal from its daemon is said on its card.
    w.update_machine(&build, Update::To(None)).unwrap();
    w.on_updated(&build, Err("no such release".into()));
    let said = w.machine_settings.cards[&build].update.clone().unwrap();
    assert!(said.refused && said.text == "no such release".into());
    // Not reached, and no SSH address: not from here, saying why.
    w.machines.get_mut(&build).unwrap().reach = Reach::Connecting;
    assert!(w.update_machine(&build, Update::To(None)).unwrap_err().in_english().contains("isn't reached now"));
}

#[test]
fn update_all_asks_this_machines_daemon_then_the_servers_follow_its_release() {
    let (mut w, build, _) = with_machines();
    let local = w.machines.local_id().clone();
    asks(&mut w, &local);
    asks(&mut w, &build);
    w.take_effects();
    w.update_all().unwrap();
    assert_eq!(w.take_effects(), [Effect::UpdateMachine { machine: local.clone(), version: None }]);
    // This machine now runs 0.3.0: the servers go to it, not to this
    // app's version (the app runs the old build until reopened).
    w.on_updated(&local, Ok("0.3.0+bbbbbbb".into()));
    let effects = w.take_effects();
    assert!(
        effects.contains(&Effect::UpdateMachine { machine: build.clone(), version: Some("0.3.0".into()) }),
        "{effects:?}"
    );
    assert!(!w.updating_this_machine_for_all());
}

#[test]
fn a_card_s_switch_turns_its_machine_s_relay_through_its_client_and_says_how_it_went() {
    let (mut w, build, _) = with_machines();
    let m = w.machines.get_mut(&build).unwrap();
    m.reach = Reach::online(std::time::Duration::from_millis(4));
    m.relay = Some(Ok(yori_client::MachineRelay { shown: "relay.example.org".into(), on: false, relay_only: false }));
    w.take_effects();
    w.press_relay(&build).unwrap();
    assert_eq!(w.take_effects(), [Effect::SetRelay { machine: build.clone(), on: true }]);
    assert_eq!(w.machine_settings.cards[&build].relay, Some(RelayNote::Asking));
    // Pressed again while asked: nothing more is asked.
    w.press_relay(&build).unwrap();
    assert!(w.take_effects().is_empty());
    w.on_relay_set(&build, true, Ok(()));
    let said = CardLine { text: messages::machines::relay_turned_on(Theirs::name("build")).into(), refused: false };
    assert_eq!(w.machine_settings.cards[&build].relay, Some(RelayNote::Said(said)));
    // Refused, in the home's or the machine's words.
    w.on_relay_set(&build, false, Err("build refused".into()));
    let refused = CardLine { text: "build refused".into(), refused: true };
    assert_eq!(w.machine_settings.cards[&build].relay, Some(RelayNote::Said(refused)));
}

#[test]
fn a_machine_only_its_relay_reaches_warns_and_asks_nothing() {
    let (mut w, build, _) = with_machines();
    let m = w.machines.get_mut(&build).unwrap();
    m.reach = Reach::online(std::time::Duration::from_millis(4));
    m.relay = Some(Ok(yori_client::MachineRelay { shown: "relay.example.org".into(), on: true, relay_only: true }));
    w.take_effects();
    w.press_relay(&build).unwrap();
    assert!(w.take_effects().is_empty(), "nothing is asked");
    assert_eq!(w.machine_settings.relay_warning, Some(build.clone()));
    w.keep_relay_on();
    assert_eq!(w.machine_settings.relay_warning, None);
}

#[test]
fn a_switch_that_can_t_be_used_does_nothing() {
    let (mut w, build, kai) = with_machines();
    w.take_effects();
    // Told of no relay, and a member's: nothing asked.
    w.press_relay(&build).unwrap();
    w.press_relay(&kai).unwrap();
    assert!(w.take_effects().is_empty());
    assert!(w.machine_settings.cards.get(&build).is_none_or(|c| c.relay.is_none()));
}

#[test]
fn the_release_a_harness_build_is_tested_with_is_compared_alone() {
    let (mut w, build, _) = with_machines();
    let local = w.machines.local_id().clone();
    // The run's daemons: a released build of another commit than this app's.
    let released = "0.0.9+aaaaaaa";
    w.on_build(&local, Some(crate::model::machines::tests_support::build(released)), std::time::SystemTime::now());
    w.on_build(&build, Some(crate::model::machines::tests_support::build(released)), std::time::SystemTime::now());
    let json = |w: &T| w.machine_settings_json(std::time::SystemTime::now());
    assert_eq!(json(&w)["this"]["version"]["compared"], "behind", "this app's own version, before");
    assert_eq!(json(&w)["app"]["compared_as"], app_version());

    w.machine_settings.compared_as = test_app_release(Some(released.into()));
    assert_eq!(w.compared_as(), released, "a harness build reads it");
    let this = json(&w)["this"]["version"].clone();
    assert_eq!(this["compared"], "same");
    assert!(!w.offers_match(w.machines.get(&local).unwrap()), "nothing offered where the releases are the same");
    let app = json(&w)["app"].clone();
    assert_eq!((app["version"].as_str(), app["compared_as"].as_str()), (Some(app_version()), Some(released)));
    assert_eq!(app["shown"], version_shown(app_version()), "what it shows is its own");
    assert_eq!(test_app_release(Some("".into())), None);
    assert_eq!(test_app_release(None), None);
}

#[test]
fn a_card_says_the_files_its_daemon_didnt_read_as_told_and_as_last_seen_once_it_isnt_reached() {
    use yori_client::{FileLeftAlone, FilesNotRead, LeftAlone};
    let (mut w, build, _) = with_machines();
    w.run(Command::SettingsMachines, &[]).unwrap();
    asks(&mut w, &build);
    let files = |w: &T| {
        let json = w.machine_settings_json(std::time::SystemTime::now());
        let card = json["cards"].as_array().unwrap().iter().find(|c| c["id"] == build.as_str()).cloned().unwrap();
        card["version"]["files_not_read"].clone()
    };
    assert!(files(&w).is_null(), "not told");
    let left = FileLeftAlone { kind: "sessions".into(), why: LeftAlone::NewerMajor(2) };
    let told = FilesNotRead { left_alone: vec![left], set_aside: Vec::new() };
    // In the client's words, one line for each file.
    let lines = yori_client::files_not_read_lines(&told);
    w.on_files_not_read(&build, Some(told), std::time::SystemTime::now());
    assert_eq!(files(&w), serde_json::json!({"lines": lines, "as_last_seen": null}));
    // Its connection lost: not told now, the last lines kept, as last seen.
    w.on_files_not_read(&build, None, std::time::SystemTime::now());
    let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(5 * 60 + 10);
    w.machines.get_mut(&build).unwrap().reach =
        Reach::Offline { why: String::new(), silent: true, last_seen: Some(ago) };
    let heading = "As last seen 5 min ago:";
    assert_eq!(files(&w), serde_json::json!({"lines": lines, "as_last_seen": {"heading": heading}}));
    // Reached again: nothing until its daemon says them.
    asks(&mut w, &build);
    assert!(files(&w).is_null());
}

#[test]
fn this_machines_files_stay_as_last_seen_while_its_daemon_is_lost_until_it_tells_them_again() {
    use yori_client::{FileLeftAlone, FilesNotRead, LeftAlone};
    let (mut w, _, _) = with_machines();
    let local = w.machines.local_id().clone();
    let lost = std::time::SystemTime::now();
    let files = |w: &T| {
        w.machine_settings_json(lost + std::time::Duration::from_secs(3 * 60))["this"]["version"]["files_not_read"]
            .clone()
    };
    let left = FileLeftAlone { kind: "trust".into(), why: LeftAlone::NewerMajor(2) };
    let told = FilesNotRead { left_alone: vec![left], set_aside: Vec::new() };
    let lines = yori_client::files_not_read_lines(&told);
    w.on_files_not_read(&local, Some(told.clone()), lost);
    assert_eq!(files(&w), serde_json::json!({"lines": lines, "as_last_seen": null}));
    // Its daemon restarts or stops: its connection is lost, though this
    // machine's reach stays local.
    w.on_files_not_read(&local, None, lost);
    let heading = "As last seen 3 min ago:";
    assert_eq!(files(&w), serde_json::json!({"lines": lines, "as_last_seen": {"heading": heading}}));
    // Reached again: as told now.
    w.on_files_not_read(&local, Some(told), lost);
    assert_eq!(files(&w), serde_json::json!({"lines": lines, "as_last_seen": null}));
}

#[test]
fn a_card_keeps_the_build_last_said_while_its_machine_isnt_reached_and_never_one_a_new_connection_didnt_say() {
    let (mut w, build, _) = with_machines();
    asks(&mut w, &build);
    let at = std::time::SystemTime::now();
    let runs = |w: &T| {
        let json = w.machine_settings_json(at);
        let card = json["cards"].as_array().unwrap().iter().find(|c| c["id"] == build.as_str()).cloned().unwrap();
        card["version"]["runs"].clone()
    };
    w.on_build(&build, Some(crate::model::machines::tests_support::build("0.1.3+aaaaaaa")), at);
    assert_eq!(runs(&w), "0.1.3");
    // Its connection lost: the build it last said, while it isn't reached.
    w.on_build(&build, None, at);
    w.machines.get_mut(&build).unwrap().reach = Reach::Offline { why: String::new(), silent: true, last_seen: None };
    assert_eq!(runs(&w), "0.1.3");
    // Reached again on a connection whose welcome says no build: not known.
    asks(&mut w, &build);
    assert!(runs(&w).is_null(), "a stale build: {}", runs(&w));
}
