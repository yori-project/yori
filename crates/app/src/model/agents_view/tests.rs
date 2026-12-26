//! The Agents view's tests: its grouping, order, words and buttons.

use super::*;
use crate::language::InEnglish as _;
use crate::model::catalog::Mark;
use yori_client::{Member, MemberId, Person, SessionId, TerminalId, TerminalState};

fn member(id: u64, name: &str, you: bool) -> Member {
    let fingerprint = yori_client::Fingerprint::parse(&format!("{:016x}", 0xb000 + id));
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

fn person(name: &str, you: bool) -> Person {
    Person { name: name.into(), fingerprint: None, is_you: you, is_this_device: false }
}

/// An agent called `t` on machine `m` in `state`, held `secs`, started by you.
fn agent(m: &str, t: &str, state: State, secs: Option<u64>) -> Listed {
    Listed {
        machine: MachineId::new(m),
        machine_name: m.into(),
        local: m == "box",
        session: SessionId::new("api"),
        session_name: "api".into(),
        terminal: TerminalId::new(t),
        address: format!("api/{t}"),
        program: Some("yori-fake-agent".into()),
        name: Theirs::name("yori-fake-agent").into(),
        mark: Mark::generic(),
        state,
        terminal_state: if state == State::Exited {
            TerminalState::Exited { code: Some(0), ended_by: None }
        } else {
            TerminalState::Running
        },
        needs: None,
        line: Theirs::name(format!("line {t}")).into(),
        held: secs.map(Duration::from_secs),
        reports: true,
        started_by: Some(person("me", true)),
        helper_of: None,
        parent_runs: false,
        driver: None,
        watchers: Vec::new(),
        role: Some(Role::Owner),
    }
}

fn names(l: &Listing) -> Vec<(String, Vec<String>)> {
    l.groups
        .iter()
        .map(|g| (g.title().in_english(), g.rows.iter().map(|r| r.agent.terminal.as_str().to_string()).collect()))
        .collect()
}

fn mix() -> Vec<Listed> {
    vec![
        agent("box", "idle", State::Idle, Some(30)),
        agent("box", "work-new", State::Working, Some(60)),
        agent("studio", "work-old", State::Working, Some(600)),
        agent("box", "done", State::Exited, None),
        agent("studio", "asks", State::NeedsYou, Some(120)),
        agent("box", "finished", State::Finished, Some(5)),
        agent("box", "asks-long", State::NeedsYou, Some(900)),
    ]
}

#[test]
fn by_urgency_groups_by_state_most_urgent_first_longest_first_in_each() {
    let l = listing(mix(), Order::Urgency, false);
    assert_eq!(
        names(&l),
        [
            ("Needs you".into(), vec!["asks-long".into(), "asks".into()]),
            ("Finished".into(), vec!["finished".into()]),
            ("Working".into(), vec!["work-old".into(), "work-new".into()]),
            ("Idle".into(), vec!["idle".into()]),
            ("Exited".into(), vec!["done".into()]),
        ]
    );
    assert_eq!(l.empty, None);
    // A group only when it has rows.
    let l = listing(vec![agent("box", "w", State::Working, Some(1))], Order::Urgency, false);
    assert_eq!(names(&l), [("Working".to_string(), vec!["w".to_string()])]);
}

#[test]
fn by_machine_keeps_the_sidebars_machine_order_most_urgent_first_inside() {
    let l = listing(mix(), Order::Machine, false);
    assert_eq!(
        names(&l),
        [
            (
                "box".into(),
                vec!["asks-long".into(), "finished".into(), "work-new".into(), "idle".into(), "done".into()]
            ),
            ("studio".into(), vec!["asks".into(), "work-old".into()]),
        ]
    );
    assert!(matches!(&l.groups[1].heading, Heading::Machine(m, _) if m.as_str() == "studio"));
}

#[test]
fn mine_only_keeps_your_agents_and_says_so_when_it_hides_every_one() {
    let mut agents = mix();
    agents[4].started_by = Some(person("kai", false));
    agents[1].started_by = None;
    let l = listing(agents.clone(), Order::Urgency, true);
    let all: Vec<String> = l.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.agent.terminal.to_string())).collect();
    assert!(!all.contains(&"asks".to_string()) && !all.contains(&"work-new".to_string()), "{all:?}");
    assert_eq!(all.len(), 5);
    let theirs: Vec<Listed> = agents.into_iter().filter(|a| !a.mine()).collect();
    assert_eq!(listing(theirs.clone(), Order::Urgency, true).empty, Some(agents::none_yours()));
    assert_eq!(listing(theirs, Order::Urgency, false).empty, None);
}

#[test]
fn with_no_agent_it_says_so() {
    for mine in [false, true] {
        for order in [Order::Urgency, Order::Machine] {
            let l = listing(Vec::new(), order, mine);
            assert_eq!((l.groups.len(), l.empty), (0, Some(agents::none())), "{order:?} {mine}");
        }
    }
}

#[test]
fn each_button_by_state_driver_and_role() {
    let kai = member(2, "kai", false);
    let me = member(1, "me", true);
    let case = |state, driver: Option<&Member>, role| {
        let mut a = agent("box", "t", state, Some(1));
        a.driver = driver.cloned();
        a.role = role;
        button(&a)
    };
    // Needs you: you may drive it now (nobody does, or you do).
    assert_eq!(case(State::NeedsYou, None, Some(Role::Owner)), Button::Answer);
    assert_eq!(case(State::NeedsYou, Some(&me), Some(Role::Editor)), Button::Answer);
    // Someone else drives: an Owner takes, an Editor asks (D26).
    assert_eq!(case(State::NeedsYou, Some(&kai), Some(Role::Owner)), Button::Take);
    assert_eq!(case(State::NeedsYou, Some(&kai), Some(Role::Editor)), Button::AskToDrive);
    // A Viewer only opens it, whoever drives.
    assert_eq!(case(State::NeedsYou, None, Some(Role::Viewer)), Button::Open);
    assert_eq!(case(State::NeedsYou, Some(&kai), Some(Role::Viewer)), Button::Open);
    assert_eq!(case(State::Finished, Some(&kai), Some(Role::Editor)), Button::Review);
    for state in [State::Working, State::Idle, State::Exited] {
        assert_eq!(case(state, None, Some(Role::Owner)), Button::Open, "{state:?}");
    }
    let labels = Button::ALL.map(|b| b.label().in_english());
    assert_eq!(labels, ["Answer", "Ask to drive", "Take", "Review", "Open"]);
}

#[test]
fn who_says_who_started_it_who_drives_and_who_else_watches() {
    let (me, kai, mia, zoe) =
        (member(1, "me", true), member(2, "kai", false), member(3, "mia", false), member(4, "zoe", false));
    let mut a = agent("box", "t", State::Working, Some(1));
    assert_eq!(who(&a).in_english().unwrap(), "started by you");
    a.driver = Some(me.clone());
    a.watchers = vec![me.clone(), kai.clone(), mia.clone()];
    assert_eq!(who(&a).in_english().unwrap(), "started by you · you drive · kai, mia watching");
    a.started_by = Some(person("kai", false));
    a.driver = Some(kai.clone());
    a.watchers = vec![kai.clone(), me.clone()];
    assert_eq!(who(&a).in_english().unwrap(), "kai’s agent · kai drives");
    a.driver = None;
    a.watchers = vec![kai.clone(), kai.clone()];
    assert_eq!(who(&a).in_english().unwrap(), "kai’s agent · kai watching", "one person once");
    a.watchers = vec![kai, mia, zoe, member(5, "lea", false)];
    assert_eq!(who(&a).in_english().unwrap(), "kai’s agent · kai, mia +2 watching");
    a.started_by = None;
    a.watchers.clear();
    assert_eq!(who(&a), None, "nothing known");
    // A helper says whose: its parent's line.
    a.started_by = Some(person("me", true));
    a.helper_of = Some("refactor auth".into());
    a.driver = Some(me);
    assert_eq!(who(&a).in_english().unwrap(), "helper of refactor auth · you drive");
}

#[test]
fn age_moves_on_by_the_minute() {
    let s = Duration::from_secs;
    for (secs, says) in [
        (0, "<1m"),
        (59, "<1m"),
        (60, "1m"),
        (125, "2m"),
        (3599, "59m"),
        (3600, "1h"),
        (3900, "1h 5m"),
        (86_399, "23h 59m"),
        (86_400, "1d"),
        (3 * 86_400 + 50, "3d"),
    ] {
        assert_eq!(age(s(secs)).in_english(), says, "{secs}s");
    }
    assert_eq!(until_next_age(Duration::from_millis(125_250)), Duration::from_millis(54_750));
    assert_eq!(until_next_age(s(120)), s(60));
    // An exited agent says no age; one whose time isn't known neither.
    let rows = listing(mix(), Order::Urgency, false);
    let row = |t: &str| rows.groups.iter().flat_map(|g| &g.rows).find(|r| r.agent.terminal.as_str() == t).unwrap();
    assert_eq!(row("done").age, None);
    assert_eq!(row("asks").age.clone().in_english().as_deref(), Some("2m"));
}

#[test]
fn a_narrow_row_drops_who_then_how_long() {
    let fixed = 10.0 + GAP + 16.0 + 10.0 + GAP + 100.0;
    let wide = fixed + LINE_MIN + WHO_MIN + GAP + AGE_W + GAP;
    assert_eq!(dropped(wide, fixed, WHO_MIN), Dropped::default());
    assert_eq!(dropped(wide - 1.0, fixed, WHO_MIN), Dropped { who: true, age: false });
    let no_who = fixed + LINE_MIN + AGE_W + GAP;
    assert_eq!(dropped(no_who, fixed, WHO_MIN), Dropped { who: true, age: false });
    assert_eq!(dropped(no_who - 1.0, fixed, WHO_MIN), Dropped { who: true, age: true });
    assert_eq!(dropped(0.0, fixed, WHO_MIN), Dropped { who: true, age: true });
}

#[test]
fn orders_read_back_from_their_words() {
    for o in [Order::Urgency, Order::Machine] {
        assert_eq!(Order::from_word(o.word()), Some(o));
    }
    assert_eq!(Order::from_word("sideways"), None);
    assert_eq!(Order::default(), Order::Urgency);
}
