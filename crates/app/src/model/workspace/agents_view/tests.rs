use super::super::tests::{T, connected, started};
use super::*;
use crate::language::InEnglish as _;
use crate::model::agents_view::Order;
use crate::model::commands::Command;
use bytes::Bytes;
use yori_client::{
    Agent, AgentNeeds, AgentState, Event, Member, MemberId, Person, Role, Session, Size, Terminal, TerminalState,
};

fn member(id: u64, name: &str, you: bool) -> Member {
    let fingerprint = yori_client::Fingerprint::parse(&format!("{:016x}", 0xc000 + id));
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint,
        role: Role::Editor,
        is_you: you,
        counted_as: None,
        this_connection: false,
    }
}

/// A session `id` of one terminal, `id/bot`, whose program (outside
/// the catalog) reports `state`, `driver` driving it, started by `by`.
fn reporting(id: &str, state: AgentState, driver: Option<Member>, by: Person) -> Session {
    let agent = Agent {
        state,
        needs: (state == AgentState::Blocked).then_some(AgentNeeds::Permission),
        app: Some("bot".into()),
        title: Some(format!("{id} at work")),
        msg: Some(format!("{id} asks to run the migration")),
        progress: None,
        turn: 1,
        held_when_heard: std::time::Duration::from_secs(150),
        heard: std::time::Instant::now(),
        seen: 0,
        asked_at: None,
        moved_since_asked: false,
    };
    Session {
        id: SessionId::new(id),
        name: id.into(),
        terminals: vec![Terminal {
            id: TerminalId::new(format!("{id}/bot")),
            session: SessionId::new(id),
            name: "bot".into(),
            folder: None,
            command: "bot".into(),
            title: None,
            size: Size::new(80, 24),
            state: TerminalState::Running,
            watchers: driver.iter().cloned().collect(),
            driver,
            keep: false,
            program: None,
            started_by: Some(by),
            agent: Some(agent),
            parent: None,
            conversation: None,
            ports: Vec::new(),
            mic_ready: false,
        }],
        structure: Default::default(),
        role: Role::Owner,
        shared: true,
    }
}

fn you() -> Person {
    Person { name: "me".into(), fingerprint: None, is_you: true, is_this_device: false }
}

fn kai() -> Person {
    Person { name: "kai".into(), fingerprint: None, is_you: false, is_this_device: false }
}

#[test]
fn the_agents_view_opens_once_isnt_split_or_kept_and_closes_like_a_pane() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.run(Command::AgentsView, &[]).unwrap();
    let pane = w.agents_view.pane.unwrap();
    assert!(w.agents_view_shown());
    assert_eq!(w.layout.tabs().len(), 2);
    assert_eq!(w.tab_title(w.layout.active().unwrap().id).in_english(), "Agents");
    assert!(w.run(Command::SplitRight, &[]).unwrap_err().in_english().contains("can't be split"));
    assert_eq!((w.saved().groups.len(), w.saved().selected), (1, None), "not kept in window-state.json");
    // In no session's group: the window's own, at the strip's end.
    assert!(w.groups().last().is_some_and(|g| g.place.is_none() && g.label.is_none()), "after every group");
    // Nothing is looked at there: it isn't a terminal.
    assert_eq!(w.looked_at(), None);
    // Opened again: the same tab, selected.
    w.run(Command::SelectTab(1), &[]).unwrap();
    assert!(!w.agents_view_shown());
    w.run(Command::AgentsView, &[]).unwrap();
    assert_eq!((w.agents_view.pane, w.layout.tabs().len()), (Some(pane), 2));
    assert!(w.agents_view_shown());
    // Beside settings: the Agents view, then settings, both after every group.
    w.run(Command::Settings, &[]).unwrap();
    let tabs: Vec<String> = w.layout.tabs().iter().map(|t| w.tab_title(t.id).in_english()).collect();
    assert_eq!(&tabs[1..], ["Agents", "Settings"]);
    w.run(Command::AgentsView, &[]).unwrap();
    // Closed like a pane (⌘W): nothing to leave or end.
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!((w.agents_view.pane, w.agents_view.tab), (None, None));
    assert_eq!(w.layout.tabs().len(), 2);
    assert!(w.take_effects().iter().all(|e| !matches!(e, Effect::Detach { .. } | Effect::Leave { .. })));
    // A window not shown doesn't count it shown (its "2m" stands still).
    w.run(Command::AgentsView, &[]).unwrap();
    w.win_mut().window_shown = false;
    assert!(!w.agents_view_shown());
}

#[test]
fn its_choices_are_kept_in_layout_json() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    assert_eq!((w.agents_view.order, w.agents_view.mine_only), (Order::Urgency, false));
    w.layout_changed = false;
    w.set_agents_order(Order::Machine);
    assert!(w.layout_changed);
    w.toggle_mine_only();
    let saved = w.saved();
    assert_eq!((saved.window.agents_order(), saved.window.agents_mine_only), (Order::Machine, true));
    let again = connected(Some(saved), vec![]);
    assert_eq!((again.agents_view.order, again.agents_view.mine_only), (Order::Machine, true));
    // The view itself isn't kept: the next launch opens without it.
    assert_eq!(again.agents_view.pane, None);
}

#[test]
fn it_lists_the_one_list_with_who_and_mine_only() {
    let kai_drives = Some(member(2, "kai", false));
    let mut w = connected(
        None,
        vec![
            reporting("api", AgentState::Working, None, you()),
            reporting("web", AgentState::Blocked, kai_drives, kai()),
        ],
    );
    started(&mut w);
    let l = w.agents_listing();
    let groups: Vec<String> = l.groups.iter().map(|g| g.title().in_english()).collect();
    assert_eq!(groups, ["Needs you", "Working"]);
    let asks = &l.groups[0].rows[0];
    assert_eq!(asks.agent.line.in_english(), "web asks to run the migration", "its message while it needs you");
    assert_eq!(
        (asks.who.clone().in_english(), asks.age.clone().in_english()),
        (Some("kai’s agent · kai drives".into()), Some("2m".into()))
    );
    assert_eq!(asks.button, Button::Take, "an Owner here takes (D26)");
    assert_eq!(l.groups[1].rows[0].who.clone().in_english().as_deref(), Some("started by you"));
    w.toggle_mine_only();
    let l = w.agents_listing();
    assert_eq!(l.groups.iter().map(|g| g.rows.len()).sum::<usize>(), 1);
    assert_eq!(l.groups[0].rows[0].agent.session.as_str(), "api");
}

/// The pane that shows `t`, if any.
fn pane_of(w: &T, t: &str) -> Option<PaneId> {
    w.panes.values().find(|p| p.terminal.as_ref().is_some_and(|x| x.as_str() == t)).map(|p| p.id)
}

#[test]
fn take_opens_its_pane_then_takes_once_it_is_attached() {
    let mut w = connected(None, vec![reporting("web", AgentState::Blocked, Some(member(2, "kai", false)), kai())]);
    started(&mut w);
    let (machine, session, terminal) =
        (w.machines.local_id().clone(), SessionId::new("web"), TerminalId::new("web/bot"));
    w.run(Command::AgentsView, &[]).unwrap();
    assert_eq!(pane_of(&w, "web/bot"), None, "no pane of it yet");
    w.agents_view_go(&machine, &session, &terminal, true).unwrap();
    let pane = pane_of(&w, "web/bot").expect("its tab opened");
    assert_eq!(w.layout.stored_focus(), Some(pane), "gone to its pane, focused");
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Attach { pane: p, .. } if *p == pane)), "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Take { .. })), "not before it is attached: {effects:?}");
    // Attached: it takes, as the pane bar's "take" does, once.
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    let effects = w.take_effects();
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Take { pane: p } if *p == pane)).count(), 1);
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Take { .. })), "once");
    // Its pane there already, attached: at once. Driving already: nothing.
    w.run(Command::AgentsView, &[]).unwrap();
    w.agents_view_go(&machine, &session, &terminal, true).unwrap();
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Take { pane: p } if *p == pane)));
    w.on_pane_event(pane, Event::Driver(Some(member(1, "me", true))));
    w.take_effects();
    w.agents_view_go(&machine, &session, &terminal, true).unwrap();
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Take { .. } | Effect::Ask { .. })));
    // The row itself (not its button) only goes there.
    w.on_pane_event(pane, Event::Driver(Some(member(2, "kai", false))));
    w.run(Command::AgentsView, &[]).unwrap();
    w.take_effects();
    w.agents_view_go(&machine, &session, &terminal, false).unwrap();
    assert_eq!(w.layout.stored_focus(), Some(pane));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Take { .. } | Effect::Ask { .. })));
    // One no longer listed says so.
    let gone = TerminalId::new("web/gone");
    assert_eq!(
        w.agents_view_go(&machine, &session, &gone, true).in_english(),
        Err("that agent is no longer listed".into())
    );
}

#[test]
fn answer_review_and_open_only_go_to_the_pane() {
    let mut w = connected(None, vec![reporting("api", AgentState::Blocked, None, you())]);
    started(&mut w);
    let l = w.agents_listing();
    assert_eq!(l.groups[0].rows[0].button, Button::Answer, "nobody drives: you may answer");
    let (machine, session, terminal) =
        (w.machines.local_id().clone(), SessionId::new("api"), TerminalId::new("api/bot"));
    w.agents_view_go(&machine, &session, &terminal, true).unwrap();
    let pane = pane_of(&w, "api/bot").unwrap();
    w.take_effects();
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert_eq!(w.layout.stored_focus(), Some(pane));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Take { .. } | Effect::Ask { .. })));
}

fn helper_agent(id: &str, parent: &str, state: AgentState, term_state: TerminalState) -> Terminal {
    let agent = Agent {
        state,
        needs: (state == AgentState::Blocked).then_some(AgentNeeds::Permission),
        app: Some("bot".into()),
        title: Some(format!("{id} task")),
        msg: Some(format!("{id} needs approval")),
        progress: None,
        turn: 1,
        held_when_heard: std::time::Duration::from_secs(30),
        heard: std::time::Instant::now(),
        seen: 0,
        asked_at: None,
        moved_since_asked: false,
    };
    Terminal {
        id: TerminalId::new(id),
        session: SessionId::new("api"),
        name: id.into(),
        folder: None,
        command: "bot".into(),
        title: None,
        size: Size::new(80, 24),
        state: term_state,
        watchers: Vec::new(),
        driver: None,
        keep: false,
        program: None,
        started_by: Some(you()),
        agent: Some(agent),
        parent: Some(TerminalId::new(parent)),
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    }
}

#[test]
fn tucked_helpers_stay_out_of_agents_unless_needing_you_or_open() {
    let mut session = reporting("api", AgentState::Working, None, you());
    session.terminals.push(helper_agent("api/working", "api/bot", AgentState::Working, TerminalState::Running));
    session.terminals.push(helper_agent(
        "api/exited",
        "api/bot",
        AgentState::Done,
        TerminalState::Exited { code: Some(0), ended_by: None },
    ));
    session.terminals.push(helper_agent("api/asking", "api/bot", AgentState::Blocked, TerminalState::Running));
    session.terminals.push(helper_agent("api/orphan", "api/gone", AgentState::Working, TerminalState::Running));

    let mut w = connected(None, vec![session]);
    started(&mut w);

    let listed_ids = |w: &T| -> Vec<String> {
        w.agents_listing().groups.into_iter().flat_map(|g| g.rows).map(|r| r.agent.terminal.as_str().into()).collect()
    };
    let sidebar_ids = |w: &T| -> Vec<String> {
        crate::model::sidebar::agents(w).into_iter().map(|a| a.terminal.as_str().into()).collect()
    };

    // Parent, NeedsYou helper, and orphaned helper are shown; tucked working/exited helpers are hidden.
    assert_eq!(listed_ids(&w), vec!["api/asking", "api/bot", "api/orphan"]);
    assert_eq!(sidebar_ids(&w), vec!["api/bot", "api/asking", "api/orphan"]);

    // Opening a tucked running helper in a tab surfaces it in Agents; closing its tab tucks and hides it again.
    let local = w.machines.local_id().clone();
    w.open_terminal(local.as_str(), "api", "api/working").unwrap();
    assert!(listed_ids(&w).contains(&"api/working".to_string()));
    let helper_pane = w.layout.stored_focus().unwrap();
    let helper_tab = w.layout.tab_of(helper_pane).unwrap().id;
    let _ = w.take_effects();
    w.close_tab(helper_tab).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::EndChecked { .. } | Effect::Remove { .. })));
    assert!(!listed_ids(&w).contains(&"api/working".to_string()));

    // Opening an exited helper in a tab surfaces it; closing its tab removes it and hides it.
    w.open_terminal(local.as_str(), "api", "api/exited").unwrap();
    assert!(listed_ids(&w).contains(&"api/exited".to_string()));
    let exited_pane = w.layout.stored_focus().unwrap();
    let exited_tab = w.layout.tab_of(exited_pane).unwrap().id;
    let _ = w.take_effects();
    w.close_tab(exited_tab).unwrap();
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Remove { terminal, .. } if terminal.as_str() == "api/exited")));
    assert!(!listed_ids(&w).contains(&"api/exited".to_string()));
}
