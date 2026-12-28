use super::super::tests::{T, connected_one, terminal, with_machines};
use super::*;
use crate::language::InEnglish;
use crate::model::commands::Command;
use crate::model::history::PAGE;
use crate::model::machines::Reach;
use yori_client::{Happened, HistoryEntry, HistoryPage, Role, TerminalState};

fn histories(effects: Vec<Effect>) -> Vec<HistoryEffect> {
    effects
        .into_iter()
        .filter_map(|e| match e {
            Effect::History(h) => Some(h),
            _ => None,
        })
        .collect()
}

fn entry(n: u64) -> HistoryEntry {
    let who = yori_client::Person { name: "kai".into(), fingerprint: None, is_you: false, is_this_device: false };
    HistoryEntry {
        number: n,
        at: 1_794_373_327_000 + n * 1000,
        what: Happened::Joined { who, role: Role::Editor, invite: None },
    }
}

/// This machine's session open in a pane, and its history tab opened.
fn opened() -> (T, PaneId, PaneId, u64) {
    let (mut w, pane) = connected_one();
    w.run(Command::SessionHistory, &[]).unwrap();
    let tab = w.layout.stored_focus().unwrap();
    assert_ne!(tab, pane);
    let asked = histories(w.take_effects());
    let local = w.machines.local_id().clone();
    let session = w.panes[&pane].session.clone().unwrap();
    let [HistoryEffect::Hear { machine }, HistoryEffect::Read { ask, machine: m2, session: s, before: None, .. }] =
        asked.as_slice()
    else {
        panic!("{asked:?}")
    };
    assert_eq!((machine, m2, s), (&local, &local, &session), "heard first, then read");
    (w, pane, tab, *ask)
}

#[test]
fn someone_no_longer_there_never_takes_the_colour_of_someone_who_is() {
    let fp = |n: u64| Fingerprint::parse(&format!("{n:016x}")).unwrap();
    // 3 and 11 both pick 3 (of 8): 11 is here, 3 has left.
    let present = vec![(fp(11), "laptop".to_string())];
    let colours = colours_for(&present, [fp(3), fp(11), fp(4)]);
    assert_eq!(colours[&fp(11)], super::super::super::presence::colours([fp(11)])[&fp(11)], "as presence draws them");
    let mut all: Vec<usize> = colours.values().copied().collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 3, "{colours:?}");
}

#[test]
fn the_history_opens_as_a_tab_in_its_sessions_group_once_and_closing_it_stops_hearing() {
    let (mut w, pane, tab, ask) = opened();
    let t = w.layout.tab_of(tab).unwrap().id;
    let name = w.tab_title(w.layout.tab_of(pane).unwrap().id);
    let title = w.tab_title(t).in_english();
    assert!(title.ends_with(" · history"), "{title}");
    let groups = w.groups();
    assert_eq!(groups.len(), 1, "in the pane's session's group: {groups:?}");
    assert_eq!(groups[0].tabs.len(), 2);
    assert!(!name.in_english().is_empty());
    // Never in the structure, nor `window-state.json`.
    assert!(!serde_json::to_string(&w.saved()).unwrap().contains("history"), "{:?}", w.saved());
    // Opening it again goes to it.
    w.focus(pane);
    w.run(Command::SessionHistory, &[]).unwrap();
    assert_eq!(w.layout.stored_focus(), Some(tab));
    assert!(histories(w.take_effects()).is_empty(), "nothing read again");
    assert_eq!(w.history.len(), 1);
    // The read comes back; closing the tab stops hearing its machine.
    w.on_history(HistoryNotice::Read {
        pane: tab,
        ask,
        result: Ok(HistoryPage { entries: vec![entry(1)], more: false }),
    });
    assert_eq!(w.history[&tab].newest_first().len(), 1);
    w.close_pane(tab).unwrap();
    let local = w.machines.local_id().clone();
    assert_eq!(histories(w.take_effects()), [HistoryEffect::Unhear { machine: local }]);
    assert!(w.history.is_empty() && w.layout.tabs().len() == 1);
}

#[test]
fn live_entries_reach_the_tab_of_their_session_and_read_again_reads_the_newest() {
    let (mut w, pane, tab, ask) = opened();
    let local = w.machines.local_id().clone();
    let session = w.panes[&pane].session.clone().unwrap();
    let page: Vec<HistoryEntry> = (1..=PAGE as u64).map(entry).collect();
    w.on_history(HistoryNotice::Read { pane: tab, ask, result: Ok(HistoryPage { entries: page, more: true }) });
    let news = |session: &SessionId, n: u64| HistoryNotice::News {
        machine: local.clone(),
        news: HistoryNews::Entry { session: session.clone(), entry: Box::new(entry(n)) },
    };
    w.on_history(news(&SessionId::new("another"), 500));
    w.on_history(HistoryNotice::News {
        machine: MachineId::new("elsewhere"),
        news: HistoryNews::Entry { session: session.clone(), entry: Box::new(entry(600)) },
    });
    assert_eq!(w.history[&tab].newest_first()[0].number, PAGE as u64, "neither is this tab's");
    w.on_history(news(&session, 201));
    assert_eq!(w.history[&tab].newest_first()[0].number, 201, "at the top");
    // "Show earlier": before the oldest shown.
    w.history_earlier(tab).unwrap();
    let [HistoryEffect::Read { before: Some(1), .. }] = histories(w.take_effects()).as_slice() else { panic!() };
    // A reconnect: read the newest again, and nothing polls meanwhile.
    w.on_history(HistoryNotice::News { machine: local.clone(), news: HistoryNews::ReadAgain });
    let again = histories(w.take_effects());
    let [HistoryEffect::Read { ask, before: None, .. }] = again.as_slice() else { panic!("{again:?}") };
    w.on_history(HistoryNotice::Read {
        pane: tab,
        ask: *ask,
        result: Ok(HistoryPage { entries: (10..=202).map(entry).collect(), more: true }),
    });
    let v = &w.history[&tab];
    assert_eq!((v.newest_first()[0].number, v.newest_first().len()), (202, 193));
    assert!(!v.loading());
    assert!(histories(w.take_effects()).is_empty());
}

#[test]
fn a_machine_reached_again_is_heard_through_its_new_client_and_read_again() {
    let (mut w, _, tab, ask) = opened();
    w.on_history(HistoryNotice::Read { pane: tab, ask, result: Err("that machine isn't connected".into()) });
    let local = w.machines.local_id().clone();
    w.on_connected();
    let asked = histories(w.take_effects());
    assert!(
        matches!(asked.as_slice(), [HistoryEffect::Hear { machine }, HistoryEffect::Read { pane, .. }] if *machine == local && *pane == tab),
        "{asked:?}"
    );
}

#[test]
fn a_member_is_not_offered_the_history_and_is_told_why_without_asking() {
    // Kai-box shares `pair` with this home.
    let (mut w, build, kai) = with_machines();
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&kai, vec![terminal("pair", TerminalState::Running)]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    w.take_effects();
    let offered =
        |w: &T| w.jump_items().iter().any(|i| i.target == crate::model::jump::Target::Command(Command::SessionHistory));
    assert!(!offered(&w), "not offered for kai-box's session");
    let why = "only an owner of kai-box reads its sessions' history".to_string();
    assert_eq!(w.run(Command::SessionHistory, &[]).in_english(), Err(why.clone()));
    assert!(w.history.is_empty() && w.take_effects().is_empty(), "nothing is asked of kai-box");
    let pane = w.layout.stored_focus().unwrap();
    assert_eq!(w.panes[&pane].announcement().map(|a| a.says.whole().in_english()), Some(why), "said whole in the pane");
    // An Owner of build is offered it.
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    assert!(offered(&w));
    w.run(Command::SessionHistory, &[]).unwrap();
    assert!(
        histories(w.take_effects())
            .iter()
            .any(|e| matches!(e, HistoryEffect::Read { machine, .. } if *machine == build))
    );
}
