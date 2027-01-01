use super::tests::workspace_with;
use super::{ActionRow, PressedAt};
use crate::language::{Languages, Tag};
use crate::model::catalog::Installed;
use crate::model::files::InTree;
use crate::model::layout::PaneId;
use crate::model::quick_actions::{Change, Placed, QuickActions, Surface, Surfaces, parse};
use crate::model::snippets::{Snippet, SnippetTarget, Targeting};
use crate::model::workspace::quick_actions::QuickOp;
use crate::model::workspace::{Effect, Workspace};

fn live_shell_pane(w: &mut Workspace) -> PaneId {
    let local = w.machines.local_id().clone();
    let term = yori_client::Terminal {
        id: yori_client::TerminalId::new("t1"),
        session: yori_client::SessionId::new("s1"),
        name: "zsh".into(),
        command: "/bin/zsh".into(),
        title: None,
        size: yori_client::Size::new(80, 24),
        folder: Some("/tmp".into()),
        state: yori_client::TerminalState::Running,
        driver: None,
        watchers: Vec::new(),
        keep: false,
        program: Some(yori_client::Program { name: "zsh".into(), script: None }),
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    };
    let session = yori_client::Session {
        id: yori_client::SessionId::new("s1"),
        name: "main".into(),
        terminals: vec![term],
        role: yori_client::Role::Owner,
        shared: false,
        structure: yori_client::Structure::default(),
    };
    w.on_sessions(vec![session]);
    w.open_terminal(local.as_str(), "s1", "t1").unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.panes.get_mut(&pane).unwrap().status = crate::model::pane::Status::Live;
    pane
}

#[test]
fn pending_ops_drain_before_waiting_quit_fires() {
    let toml = "\
[[action]]
id = \"a\"
label = \"A\"
kind = \"panel\"
panel = \"settings\"

[[action]]
id = \"b\"
label = \"B\"
kind = \"panel\"
panel = \"agents\"

[surfaces]
pane_bar = [\"a\", \"b\"]
";
    let mut w = workspace_with(toml);
    let (a, b) = (Placed::Action("a".into()), Placed::Action("b".into()));
    let off = |placed| QuickOp::Show { placed, surface: Surface::PaneBar, on: false };
    w.quick_action_op(off(a));
    w.quick_action_op(off(b));
    assert!(!w.may_quit(), "quit must wait while write and queued op are pending");
    assert!(w.quick_actions.take_change().is_some());

    // First write completes: second queued op starts and quit still waits.
    let after_first = parse(&toml.replace("[\"a\", \"b\"]", "[\"b\"]"), &Surfaces::default()).unwrap();
    w.quick_actions.file = QuickActions { actions: after_first.actions, surfaces: after_first.surfaces };
    w.on_quick_actions_changed(Ok(()));
    assert!(w.quick_actions.is_writing(), "second queued op must start before quit");
    assert_eq!(w.take_quit(), None, "quit must not fire before queued op finishes");
    let Some(Change::Edit(edited)) = w.quick_actions.take_change() else { panic!("expected an edit") };
    assert!(edited.to.surfaces.list(Surface::PaneBar).is_empty());

    // Second write completes: now quit proceeds.
    let after_second = parse(&toml.replace("[\"a\", \"b\"]", "[]"), &Surfaces::default()).unwrap();
    w.quick_actions.file = QuickActions { actions: after_second.actions, surfaces: after_second.surfaces };
    w.on_quick_actions_changed(Ok(()));
    assert_eq!(w.take_quit(), Some(true));
}

#[test]
fn targeted_snippets_honour_machine_agent_prompt_and_send_rules() {
    let toml = "\
[[action]]
id = \"agent_qa\"
label = \"Review\"
kind = \"snippet\"
snippet = \"review\"
in_pane = \"new-tab\"

[[action]]
id = \"send_qa\"
label = \"Send review\"
kind = \"snippet\"
snippet = \"review\"
in_pane = \"send\"

[[action]]
id = \"remote_qa\"
label = \"On build\"
kind = \"snippet\"
snippet = \"build_only\"
in_pane = \"new-tab\"

[surfaces]
pane_bar = [\"agent_qa\", \"send_qa\", \"remote_qa\"]
";
    let mut w = workspace_with(toml);
    let local = w.machines.local_id().clone();
    w.snippets.list.push(Snippet {
        handle: "review".into(),
        name: "Review".into(),
        command: "review this diff carefully".into(),
        targeting: Targeting::new(None, SnippetTarget::Agent("claude-code".into()), true),
    });
    w.snippets.list.push(Snippet {
        handle: "build_only".into(),
        name: "Build only".into(),
        command: "cargo test".into(),
        targeting: Targeting::new(Some("build".into()), SnippetTarget::Shell, false),
    });
    let paths = std::collections::BTreeMap::from([("claude".into(), "/usr/local/bin/claude".into())]);
    w.on_looked(&local, Ok(Installed { paths, shell: Some("/bin/zsh".into()) }));
    let pane = live_shell_pane(&mut w);

    let bar = w.quick_buttons(Surface::PaneBar, &PressedAt::PaneBar(pane));
    let send_btn = bar.iter().find(|b| b.placed == Placed::Action("send_qa".into())).unwrap();
    assert!(send_btn.dimmed.as_ref().is_some_and(|d| d.why.contains("new tab")), "{send_btn:?}");
    let remote_btn = bar.iter().find(|b| b.placed == Placed::Action("remote_qa".into())).unwrap();
    assert!(remote_btn.dimmed.is_some(), "machine-pinned snippet must dim on another machine: {remote_btn:?}");

    w.effects.clear();
    w.run_quick_action(&Placed::Action("agent_qa".into()), &PressedAt::PaneBar(pane)).unwrap();
    let started_cmd = w
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::Start { what, .. } => what.command.clone(),
            _ => None,
        })
        .expect("expected Effect::Start");
    assert!(started_cmd.iter().any(|a| a.contains("claude")), "must launch agent, not shell: {started_cmd:?}");
    assert!(started_cmd.iter().any(|a| a == "review this diff carefully"), "prompt missing: {started_cmd:?}");
}

#[test]
fn default_sidebar_tooltips_translate_in_japanese() {
    let mut w = workspace_with("");
    w.languages = std::sync::Arc::new(Languages::choose(&Tag::parse("ja").unwrap(), &[]).unwrap());
    let local = w.machines.local_id().clone();
    let row = ActionRow::Entry { at: InTree { machine: local, path: "api".into(), pin: None }, folder: true };
    let buttons = w.quick_buttons(Surface::Folder, &PressedAt::Row(row));
    let tips: Vec<String> = buttons.iter().map(|b| w.languages.show(&b.tip).text().to_owned()).collect();
    assert!(tips.iter().any(|t| t.contains("パスをコピー")), "Copy path tooltip should be Japanese: {tips:?}");
    assert!(tips.iter().any(|t| t.contains("新しいターミナル")), "New terminal tooltip should be Japanese: {tips:?}");
    assert!(tips.iter().any(|t| t.contains("ピン留め")), "Pin tooltip should be Japanese: {tips:?}");
}

#[test]
fn top_bar_and_direct_inline_group_members_resolve_and_run() {
    let toml = "\
[[action]]
id = \"agents\"
label = \"Agents\"
kind = \"group\"
items = [\"agent:claude-code\", \"panel:settings\"]

[surfaces]
top_bar = [\"agents\"]
";
    let mut w = workspace_with(toml);
    let local = w.machines.local_id().clone();
    let paths = std::collections::BTreeMap::from([("claude".into(), "/usr/local/bin/claude".into())]);
    w.on_looked(&local, Ok(Installed { paths, shell: Some("/bin/zsh".into()) }));
    let _pane = live_shell_pane(&mut w);

    let top = w.quick_buttons(Surface::TopBar, &PressedAt::TopBar);
    assert_eq!(top.len(), 1);
    assert_eq!(top[0].name, "Agents");
    assert!(top[0].does.is_group());

    let members = w.group_buttons("agents", &PressedAt::TopBar);
    assert_eq!(members.len(), 2);
    assert_eq!(members[0].name, "Claude Code");
    assert_eq!(members[1].name, "Settings");

    w.effects.clear();
    w.run_quick_action(&Placed::Agent("claude-code".into()), &PressedAt::TopBar).unwrap();
    let started = w.effects.iter().any(|e| matches!(e, Effect::Start { what, .. } if what.command.as_ref().is_some_and(|c| c.iter().any(|a| a.contains("claude")))));
    assert!(started, "direct agent:claude-code item should launch Claude Code from TopBar");
}

fn workspace_with_top_bar_snippets() -> Workspace {
    let toml = "\
[[action]]
id = \"snips\"
label = \"\"
kind = \"group\"
items = [\"snippet:shell_cmd\", \"snippet:new_tab_cmd\", \"snippet:agent_prompt\"]

[surfaces]
top_bar = [\"snips\", \"snippet:shell_cmd\"]
";
    let mut w = workspace_with(toml);
    let local = w.machines.local_id().clone();
    w.snippets.list.push(Snippet {
        handle: "shell_cmd".into(),
        name: "Tests".into(),
        command: "cargo test".into(),
        targeting: Targeting::default(),
    });
    w.snippets.list.push(Snippet {
        handle: "new_tab_cmd".into(),
        name: "Logs".into(),
        command: "tail -f app.log".into(),
        targeting: Targeting::new(None, SnippetTarget::Shell, true),
    });
    w.snippets.list.push(Snippet {
        handle: "agent_prompt".into(),
        name: "Review".into(),
        command: "review diff".into(),
        targeting: Targeting::new(None, SnippetTarget::Agent("claude-code".into()), false),
    });
    let paths = std::collections::BTreeMap::from([("claude".into(), "/usr/local/bin/claude".into())]);
    w.on_looked(&local, Ok(Installed { paths, shell: Some("/bin/zsh".into()) }));
    w.on_sessions(Vec::new());
    w
}

#[test]
fn top_bar_snippets_are_runnable_without_focused_terminal() {
    let mut w = workspace_with_top_bar_snippets();
    let top = w.quick_buttons(Surface::TopBar, &PressedAt::TopBar);
    assert_eq!(top[0].name, "");
    assert_eq!(top[1].dimmed, None, "direct snippet on TopBar must not dim without focused terminal");
    let members = w.group_buttons("snips", &PressedAt::TopBar);
    assert_eq!(members.len(), 3);
    for m in &members {
        assert_eq!(m.dimmed, None, "top-bar group snippet '{}' should be runnable: {:?}", m.name, m.dimmed);
    }
    w.effects.clear();
    w.run_quick_action(&Placed::Snippet("shell_cmd".into()), &PressedAt::TopBar).unwrap();
    assert!(
        w.effects.iter().any(|e| matches!(e, Effect::Start { what, .. } if what.command.as_ref().is_some_and(|c| c.iter().any(|a| a.contains("cargo test"))))),
        "expected new terminal running cargo test: {:?}",
        w.effects
    );
}

#[test]
fn top_bar_targeted_snippets_run_on_live_shell_pane() {
    let mut w = workspace_with_top_bar_snippets();
    let pane = live_shell_pane(&mut w);
    let members = w.group_buttons("snips", &PressedAt::TopBar);
    for m in &members {
        assert_eq!(
            m.dimmed, None,
            "top-bar group snippet '{}' should stay runnable on shell pane: {:?}",
            m.name, m.dimmed
        );
    }
    w.effects.clear();
    w.run_quick_action(&Placed::Snippet("shell_cmd".into()), &PressedAt::TopBar).unwrap();
    assert!(
        w.effects.iter().any(|e| matches!(e, Effect::Input { pane: p, .. } if *p == pane)),
        "expected shell_cmd to send into focused shell pane"
    );
    w.effects.clear();
    w.run_quick_action(&Placed::Snippet("agent_prompt".into()), &PressedAt::TopBar).unwrap();
    assert!(
        w.effects.iter().any(|e| matches!(e, Effect::Start { what, .. } if what.command.as_ref().is_some_and(|c| c.iter().any(|a| a.contains("claude"))))),
        "expected agent_prompt to launch Claude Code in a new tab"
    );
}

#[test]
fn machine_row_quick_actions_default_and_run_on_that_machine() {
    let toml = "\
[[action]]
id = \"ops\"
label = \"\"
kind = \"group\"
items = [\"snippet:check\", \"panel:worktrees\"]

[surfaces.sidebar]
machine = [\"panel:folders\", \"builtin:new-terminal\", \"ops\"]
";
    let mut w = workspace_with(toml);
    let local = w.machines.local_id().clone();
    w.snippets.list.push(Snippet {
        handle: "check".into(),
        name: "Check".into(),
        command: "just check".into(),
        targeting: Targeting::default(),
    });
    w.on_looked(&local, Ok(Installed { paths: Default::default(), shell: Some("/bin/zsh".into()) }));
    w.on_sessions(Vec::new());

    let at = PressedAt::Row(ActionRow::Machine { machine: local.clone() });
    let buttons = w.quick_buttons(Surface::Machine, &at);
    assert_eq!(buttons.len(), 3);
    assert_eq!(w.languages.show(&buttons[0].tip).text(), "Show folders on macbook");
    assert_eq!(w.languages.show(&buttons[1].tip).text(), "New terminal on This machine");
    assert!(buttons[2].does.is_group());

    let members = w.group_buttons("ops", &at);
    assert_eq!(members.len(), 2);
    assert_eq!(members[0].dimmed, None, "machine row snippet must be runnable without home listed");

    w.effects.clear();
    w.run_quick_action(&Placed::Snippet("check".into()), &at).unwrap();
    assert!(
        w.effects.iter().any(|e| matches!(e, Effect::Start { machine, what, .. } if *machine == local && what.command.as_ref().is_some_and(|c| c.iter().any(|a| a.contains("just check"))))),
        "expected snippet to start a new session on that machine: {:?}",
        w.effects
    );
}

#[test]
fn regression_a_quick_action_cannot_run_on_a_different_machine_to_its_menu() {
    use crate::model::commands::Command;
    use crate::model::machines::Reach;
    use crate::model::workspace::tests::{started, with_machines};
    let (mut w, build, _) = with_machines();
    w.run(Command::NewSession, &[]).unwrap();
    started(&mut w);
    w.on_machine_reach(&build, Reach::online(Default::default()));
    w.on_machine_connected(&build);
    w.on_machine_sessions(&build, vec![]);
    super::super::agents::tests::with_stand_in(&mut w);
    let mut installed = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    installed.paths.insert("yori-fake-agent".into(), "/bin/yori-fake-agent".into());
    w.on_looked(&build, Ok(installed));
    w.take_effects();
    let at = PressedAt::NewTabMenu(build);
    let action = Placed::Agent("yori-fake-agent".into());
    assert!(w.run_quick_action(&action, &at).is_err());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
}

#[test]
fn split_down_is_dimmed_when_a_terminal_block_is_focused() {
    use crate::model::machines::Place;
    use crate::model::quick_actions::Builtin;
    use crate::model::workspace::{
        layouts::tests::show,
        quick_actions::NewTabRowKind,
        tests::{connected, local, structured},
    };
    use yori_client::{SessionId, TerminalId};

    let toml = "\
[surfaces]
new_tab_menu = [\"builtin:split-down\"]
pane_bar = [\"builtin:split-down\"]
";
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"]])]);
    let loaded = parse(toml, &Surfaces::default()).unwrap();
    w.quick_actions.file = QuickActions { actions: loaded.actions, surfaces: loaded.surfaces };
    let tab = w.keyboard_pane().unwrap();
    let both = r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"terminal","id":"pin","shows":"chosen"}]}}"#;
    show(&mut w, both);
    w.choose(&"pin".into(), (Place::new(local(), SessionId::new("pair")), TerminalId::new("b"))).unwrap();
    let block = w.panes_in_blocks(w.win())[0].1;
    w.focus(block);
    assert!(w.chose_a_block());

    let menu = w.new_tab_rows(&local());
    let split_row = menu
        .iter()
        .find(
            |row| matches!(&row.kind, NewTabRowKind::QuickAction(b) if b.placed == Placed::Builtin(Builtin::SplitDown)),
        )
        .expect("Split down row in + menu");
    assert!(split_row.dimmed.is_some(), "Split down in + menu must dim for focused terminal block: {split_row:?}");
    assert!(split_row.key.is_empty(), "Dimmed Split down must not get a shortcut key: {split_row:?}");
    assert!(w.run_quick_action(&Placed::Builtin(Builtin::SplitDown), &PressedAt::NewTabMenu(local())).is_err());

    let bar = w.quick_buttons(Surface::PaneBar, &PressedAt::PaneBar(block));
    let bar_split = bar.iter().find(|b| b.placed == Placed::Builtin(Builtin::SplitDown)).unwrap();
    assert!(bar_split.dimmed.is_some(), "Split down in terminal block pane bar must dim: {bar_split:?}");

    w.focus(tab);
    let menu = w.new_tab_rows(&local());
    let split_row = menu
        .iter()
        .find(
            |row| matches!(&row.kind, NewTabRowKind::QuickAction(b) if b.placed == Placed::Builtin(Builtin::SplitDown)),
        )
        .expect("Split down row in + menu");
    assert_eq!(split_row.dimmed, None, "Split down should re-enable once a tab pane is focused: {split_row:?}");
    assert_eq!(split_row.key, "1");
}
