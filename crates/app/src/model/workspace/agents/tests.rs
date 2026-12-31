use super::super::ssh::EditorState::Ready;
use super::super::tests::connected_one;
use super::*;
use crate::model::catalog::{Catalog, Installed, parse};
use crate::model::commands::Command;
use yori_client::{Program, StartTerminal};

/// Neutral stand-ins (D12): three agents and two editors, in this order.
const STAND_IN: &str = r##"
[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "yori-fake-agent-b"
name = "yori-fake-agent-b"
kind = "agent"
match = ["yori-fake-agent-b"]
detect = "yori-fake-agent-b"
start = ["yori-fake-agent-b"]
mark = { letters = "B", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "yori-fake-agent-c"
name = "yori-fake-agent-c"
kind = "agent"
match = ["yori-fake-agent-c"]
detect = "yori-fake-agent-c"
start = ["yori-fake-agent-c"]
mark = { letters = "C", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "yori-fake-editor"
name = "yori-fake-editor"
kind = "editor"
match = ["yori-fake-editor"]
detect = "yori-fake-editor"
start = ["yori-fake-editor", "{folder}"]
remote = ["yori-fake-editor", "--remote", "{ssh}", "--port={port}", "{folder}"]
mark = { letters = "E", background = "#5AA9FF", foreground = "#0B1A2B" }

[[program]]
id = "yori-fake-editor-b"
name = "yori-fake-editor-b"
kind = "editor"
match = ["yori-fake-editor-b"]
detect = "yori-fake-editor-b"
start = ["yori-fake-editor-b", "{folder}"]
mark = { letters = "F", background = "#5AA9FF", foreground = "#0B1A2B" }
"##;

/// The stand-ins as the whole catalog.
pub(in super::super) fn with_stand_in(w: &mut Workspace) {
    w.catalog = Catalog::of(parse(STAND_IN).unwrap()).0;
}

fn found(w: &mut Workspace) {
    let local = w.machines.local_id().clone();
    let mut i = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    i.paths.insert("yori-fake-agent".into(), "/s/bin/yori-fake-agent".into());
    w.installs.reached(&local);
    w.installs.take_asks();
    w.on_looked(&local, Ok(i));
}

#[test]
fn a_pin_offers_the_most_used_installed_agent_and_the_editor_installed_here() {
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    w.take_effects();
    let local = w.machines.local_id().clone();
    assert_eq!(w.most_used_agent(&local), None, "nothing known: no button");
    let mut i = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    for name in ["yori-fake-agent-b", "yori-fake-agent-c", "yori-fake-editor", "yori-fake-editor-b"] {
        i.paths.insert(name.into(), format!("/b/{name}"));
    }
    w.on_looked(&local, Ok(i));
    // Before any start, the first installed in catalog order.
    assert_eq!(w.most_used_agent(&local).map(|e| e.id.as_str()), Some("yori-fake-agent-b"));
    w.started_agent(&local, "yori-fake-agent-c");
    assert_eq!(w.most_used_agent(&local).map(|e| e.id.as_str()), Some("yori-fake-agent-c"));
    // Kept in `window-state.json`, this device's own.
    assert_eq!(w.saved().window.agent_starts[local.as_str()]["yori-fake-agent-c"], 1);
    // The editor: with no setting, the catalog's first; installed, here.
    assert_eq!(w.editor, None);
    assert_eq!(w.pin_editor(&local).map(|(e, s)| (e.id.as_str(), s)), Some(("yori-fake-editor", Ready)));
    w.open_in_editor(&local, vec!["/src/api".into()]).unwrap();
    let effects = w.take_effects();
    assert_eq!(
        effects,
        [Effect::Open {
            argv: ["/bin/sh", "-l", "-c", crate::model::catalog::POSIX_RUN, "sh", "/b/yori-fake-editor", "/src/api"]
                .map(String::from)
                .to_vec(),
            path: "/src/api".into(),
        }]
    );
    // A machine this home doesn't dial: no button.
    let other = MachineId::new("ffff");
    assert!(w.pin_editor(&other).is_none());
    // The setting's editor, when it names one.
    w.editor = Some("yori-fake-editor-b".into());
    assert_eq!(w.pin_editor(&local).map(|(e, _)| e.id.as_str()), Some("yori-fake-editor-b"));
    w.editor = Some("not-an-editor".into());
    assert!(w.pin_editor(&local).is_none());
    let why = w.open_in_editor(&local, vec!["/x".into()]).unwrap_err().in_english();
    assert!(why.contains("isn't an editor in the catalog"), "{why}");
}

#[test]
fn a_pin_offers_the_favourite_agent_where_its_installed_else_the_most_used() {
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    let local = w.machines.local_id().clone();
    w.agent = Some("yori-fake-agent-c".into());
    assert_eq!(w.pin_agent(&local), None, "nothing known: no button");
    let mut i = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    for name in ["yori-fake-agent", "yori-fake-agent-b"] {
        i.paths.insert(name.into(), format!("/b/{name}"));
    }
    w.on_looked(&local, Ok(i.clone()));
    w.started_agent(&local, "yori-fake-agent-b");
    // Favourite isn't installed here: falls back to most-used and says why in tooltip.
    let fallback = w.pin_agent(&local).unwrap().clone();
    assert_eq!(fallback.id, "yori-fake-agent-b");
    assert_eq!(
        w.pin_agent_tip(&fallback, "api", "build").in_english(),
        "Start yori-fake-agent-b in api on build: yori-fake-agent-c isn't installed there"
    );
    i.paths.insert("yori-fake-agent-c".into(), "/b/yori-fake-agent-c".into());
    w.on_looked(&local, Ok(i));
    let fav = w.pin_agent(&local).unwrap().clone();
    assert_eq!(fav.id, "yori-fake-agent-c");
    assert_eq!(w.pin_agent_tip(&fav, "api", "build").in_english(), "Start yori-fake-agent-c in api on build");
    assert_eq!(w.most_used_agent(&local).map(|e| e.id.as_str()), Some("yori-fake-agent-b"));
    for id in ["yori-fake-editor", "gone"] {
        w.agent = Some(id.into());
        assert_eq!(w.pin_agent(&local).map(|e| e.id.as_str()), Some("yori-fake-agent-b"), "{id}");
    }
    w.agent = None;
    assert_eq!(w.pin_agent(&local).map(|e| e.id.as_str()), Some("yori-fake-agent-b"));
    assert_eq!(w.favourite_agent_value("yori-fake-agent-c").as_deref(), Ok("yori-fake-agent-c"));
    assert_eq!(w.favourite_agent_value("most-used").as_deref(), Ok(""));
    assert!(w.favourite_agent_value("yori-fake-editor").is_err());
    assert!(w.favourite_agent_value("nope").unwrap_err().in_english().contains("no agent called `nope`"));
    assert!(Command::FavouriteAgent.needs_argument());
    assert_eq!(Command::from_id("agent.favourite"), Some(Command::FavouriteAgent));
}

#[test]
fn this_machine_is_looked_at_once_connected() {
    let (mut w, _) = connected_one();
    w.take_effects();
    let looks = w.looks.clone();
    assert_eq!(looks.len(), 1, "{looks:?}");
    let Effect::Look { machine, exec } = &looks[0] else { unreachable!() };
    assert_eq!(machine, w.machines.local_id());
    for e in w.catalog.entries() {
        if let Some(detect) = &e.detect {
            assert!(exec.argv.contains(detect), "every detectable entry's detect name: {detect}");
        }
    }
}

#[test]
fn a_terminal_running_a_catalog_agent_is_one_and_stays_one_once_it_has_exited() {
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    let local = w.machines.local_id().clone();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let t = &mut sessions[0].terminals[0];
    t.program = Some(Program { name: "yori-fake-agent".into(), script: None });
    let id = t.id.clone();
    Workspace::on_sessions(&mut w, sessions.clone());
    let listed = |w: &Workspace| w.listed(&local, &id).cloned().unwrap();
    assert_eq!(w.agent_of(&local, &listed(&w)).map(|e| e.id.as_str()), Some("yori-fake-agent"));
    // It exits: the daemon lists no program; still the agent, exited.
    sessions[0].terminals[0].program = None;
    sessions[0].terminals[0].state = TerminalState::Exited { code: Some(130), ended_by: None };
    Workspace::on_sessions(&mut w, sessions.clone());
    assert_eq!(w.agent_of(&local, &listed(&w)).map(|e| e.id.as_str()), Some("yori-fake-agent"));
    // A terminal where the shell came back isn't an agent any more.
    sessions[0].terminals[0].state = TerminalState::Running;
    sessions[0].terminals[0].program = Some(Program { name: "zsh".into(), script: None });
    Workspace::on_sessions(&mut w, sessions.clone());
    assert!(w.agent_of(&local, &listed(&w)).is_none());
    // An editor in a terminal isn't an agent.
    sessions[0].terminals[0].program = Some(Program { name: "yori-fake-editor".into(), script: None });
    Workspace::on_sessions(&mut w, sessions);
    assert!(w.agent_of(&local, &listed(&w)).is_none());
}

fn with_fake_tools(w: &mut Workspace) {
    let extra = r##"
[[program]]
id = "fake-node"
name = "Fake Node"
kind = "tool"
match = ["fake-node"]
icon = "yori.svg"
mark = { letters = "FN", background = "#5FA04E", foreground = "#071806" }

[[program]]
id = "fake-ts"
name = "Fake TS"
kind = "tool"
match = ["fake-tsc"]
match_ext = ["fakets"]
icon = "yori.svg"
mark = { letters = "FT", background = "#3178C6", foreground = "#FFFFFF" }

[[program]]
id = "fake-no-icon"
name = "Fake No Icon"
kind = "tool"
match = ["fake-no-icon"]
mark = { letters = "NI", background = "#888888", foreground = "#111111" }
"##;
    let mut entries = w.catalog.entries().to_vec();
    entries.extend(catalog::parse(extra).unwrap());
    w.catalog = catalog::Catalog::of(entries).0;
}

#[test]
fn a_running_tool_shows_in_pane_bar_tabs_and_sidebar_but_never_as_an_agent() {
    let (mut w, _) = connected_one();
    with_fake_tools(&mut w);
    let local = w.machines.local_id().clone();
    let pane_id = w.layout.stored_focus().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let tid = sessions[0].terminals[0].id.clone();

    sessions[0].terminals[0].program = Some(Program { name: "fake-node".into(), script: Some("app.js".into()) });
    Workspace::on_sessions(&mut w, sessions.clone());
    let t = w.listed(&local, &tid).cloned().unwrap();
    assert!(w.agent_of(&local, &t).is_none());
    assert_eq!(w.program_of(&local, &t).map(|e| e.id.as_str()), Some("fake-node"));
    assert!(
        matches!(crate::model::panebar::icon(&w, &w.panes[&pane_id]), crate::model::panebar::Icon::Mark { ref id, .. } if id == "fake-node")
    );
    let look = crate::model::sidebar::session_look(&w, w.machines.get(&local).unwrap(), &w.local_sessions()[0]);
    assert_eq!(look.agent.as_ref().map(|(id, _)| id.as_str()), Some("fake-node"));
    assert_eq!(look.more, 0);

    sessions[0].terminals[0].program = Some(Program { name: "fake-node".into(), script: Some("app.fakets".into()) });
    Workspace::on_sessions(&mut w, sessions);
    let t = w.listed(&local, &tid).cloned().unwrap();
    assert_eq!(w.program_of(&local, &t).map(|e| e.id.as_str()), Some("fake-ts"));
}

#[test]
fn a_tool_without_an_icon_or_after_exit_reverts_to_the_terminal_icon() {
    let (mut w, _) = connected_one();
    with_fake_tools(&mut w);
    let local = w.machines.local_id().clone();
    let pane_id = w.layout.stored_focus().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let tid = sessions[0].terminals[0].id.clone();

    sessions[0].terminals[0].program = Some(Program { name: "fake-no-icon".into(), script: None });
    Workspace::on_sessions(&mut w, sessions.clone());
    let t = w.listed(&local, &tid).cloned().unwrap();
    assert!(w.program_of(&local, &t).is_none());
    assert_eq!(crate::model::panebar::icon(&w, &w.panes[&pane_id]), crate::model::panebar::Icon::Terminal);

    sessions[0].terminals[0].program = Some(Program { name: "fake-node".into(), script: None });
    Workspace::on_sessions(&mut w, sessions.clone());
    sessions[0].terminals[0].program = None;
    sessions[0].terminals[0].state = TerminalState::Exited { code: Some(0), ended_by: None };
    Workspace::on_sessions(&mut w, sessions);
    let t = w.listed(&local, &tid).cloned().unwrap();
    assert!(w.program_of(&local, &t).is_none());
}

#[test]
fn the_new_tab_menu_lists_a_terminal_then_the_installed_agents_and_starts_the_one_picked() {
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    w.run(Command::NewTabMenu, &[]).unwrap();
    let machine = w.win().new_tab_menu.as_ref().unwrap().machine.clone();
    assert_eq!(w.new_tab_items(&machine), [MenuItem::Terminal], "nothing known yet: only a terminal");
    found(&mut w);
    let items = w.new_tab_items(&machine);
    assert_eq!(
        items.iter().map(|item| item.label().in_english()).collect::<Vec<_>>(),
        ["New terminal tab", "Agent yori-fake-agent"]
    );
    w.new_tab_menu_step(2);
    w.take_effects();
    w.new_tab_menu_pick(None).unwrap();
    assert!(w.win().new_tab_menu.is_none());
    let effects = w.take_effects();
    let Some(Effect::Start { what: StartTerminal { command: Some(argv), .. }, .. }) =
        effects.iter().find(|e| matches!(e, Effect::Start { .. }))
    else {
        panic!("{effects:?}")
    };
    assert_eq!(argv, &["/bin/sh", "-l", "-c", crate::model::catalog::POSIX_RUN, "sh", "/s/bin/yori-fake-agent"]);
    // Toggling closes it; an agent not installed is refused, saying so.
    w.run(Command::NewTabMenu, &[]).unwrap();
    w.run(Command::NewTabMenu, &[]).unwrap();
    assert!(w.win().new_tab_menu.is_none());
    let err = w.run(Command::StartAgent, &["yori-fake-agent-b".into()]).unwrap_err().in_english();
    assert!(err.contains("yori-fake-agent-b isn't installed on"), "{err}");
    assert!(
        w.run(Command::StartAgent, &["yori-fake-editor".into()]).unwrap_err().in_english().contains("no agent called")
    );
}

#[test]
fn regression_agent_menu_does_not_follow_focus_to_another_session() {
    let (mut w, first) = connected_one();
    w.run(Command::NewSession, &[]).unwrap();
    super::super::tests::started(&mut w);
    with_stand_in(&mut w);
    found(&mut w);
    w.run(Command::NewTabMenu, &[]).unwrap();
    w.focus(first);
    w.take_effects();
    assert!(w.new_tab_menu_pick_digit(1).is_err());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
}

#[test]
fn inline_agent_digit_keeps_its_number_and_checks_its_group() {
    let (mut w, _) = connected_one();
    let layout = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes","id":"left"},{"type":"panes","id":"middle"},{"type":"panes","id":"right"}
    ]}}"#;
    super::super::layouts::tests::show(&mut w, layout);
    with_stand_in(&mut w);
    found(&mut w);
    let before = w.layout.active().unwrap().id;
    let button = w.outside().spot("middle").unwrap().content;
    w.open_block_menu("middle".into(), button).unwrap();
    w.focus_group(&"right".into());
    w.take_effects();
    assert!(w.new_tab_menu_pick_digit(1).is_err());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
    w.open_block_menu("middle".into(), button).unwrap();
    w.new_tab_menu_pick_digit(1).unwrap();
    let pane = super::super::tests::started(&mut w);
    assert_eq!(w.tab_shown_by(&"left".into()), Some(before));
    assert_eq!(w.tab_shown_by(&"middle".into()), Some(w.layout.tab_of(pane).unwrap().id));
    assert!(w.tab_shown_by(&"right".into()).is_none());
}
