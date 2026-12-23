//! Tests of which machines a usage report counts, and how long it waits
//! for them.

use super::super::tests::{T, dialed, kai_gives, terminal, with_machines};
use super::*;
use yori_client::{Gives, TerminalState};

const ID: UsageId = UsageId([7; UsageId::BYTES]);

fn machine(key: &str, told: Option<UsageId>, sessions: Option<usize>) -> OwnedMachine {
    OwnedMachine { key: key.into(), told, sessions }
}

/// The machines asked their usage ID in this turn, and what it gathered.
fn turn(w: &mut T, gathering: &mut Gathering, now: Instant) -> (Vec<MachineId>, Option<Gathered>) {
    w.take_effects();
    let gathered = gathering.turn(w, now);
    let asked = w.take_effects().into_iter().filter_map(|effect| match effect {
        Effect::UsageId { machine } => Some(machine),
        _ => None,
    });
    (asked.collect(), gathered)
}

fn reached(w: &mut T, machine: &MachineId) {
    w.on_machine_reach(machine, Reach::online(Duration::from_millis(1)));
}

fn offline() -> Reach {
    Reach::Offline { why: "no answer".into(), silent: true, last_seen: None }
}

#[test]
fn each_owned_machine_reached_is_asked_and_a_shared_one_never() {
    let (mut w, build, kai) = with_machines();
    let now = Instant::now();
    let this = w.machines.local_id().clone();
    reached(&mut w, &kai);
    w.on_machine_sessions(&kai, vec![terminal("pair", TerminalState::Running)]);
    let mut g = Gathering::new(4, now);
    assert_eq!(turn(&mut w, &mut g, now), (vec![this.clone()], None), "build is still being dialed");
    g.answered(&this, Some(ID));
    assert_eq!(turn(&mut w, &mut g, now), (vec![], None));
    reached(&mut w, &build);
    assert_eq!(turn(&mut w, &mut g, now), (vec![], None), "its sessions aren't listed yet");
    w.on_machine_sessions(&build, vec![terminal("a", TerminalState::Running), terminal("b", TerminalState::Running)]);
    assert_eq!(turn(&mut w, &mut g, now), (vec![build.clone()], None));
    g.answered(&build, None);
    let machines = vec![machine("local", Some(ID), Some(0)), machine(build.as_str(), None, Some(2))];
    assert_eq!(turn(&mut w, &mut g, now).1, Some(Gathered { round: 4, machines, complete: true }));
}

#[test]
fn a_machine_that_cant_be_reached_is_counted_at_once_without_its_sessions() {
    let (mut w, build, _) = with_machines();
    let now = Instant::now();
    let this = w.machines.local_id().clone();
    w.on_machine_reach(&build, offline());
    let mut g = Gathering::new(1, now);
    turn(&mut w, &mut g, now);
    g.answered(&this, Some(ID));
    let gathered = turn(&mut w, &mut g, now).1.expect("nothing left to wait for");
    assert_eq!(gathered.machines[1], machine(build.as_str(), None, None));
}

#[test]
fn a_machine_still_dialed_and_an_answer_that_never_comes_are_waited_for_a_minute() {
    let (mut w, build, _) = with_machines();
    let now = Instant::now();
    let mut g = Gathering::new(1, now);
    let end = now + GATHER_WITHIN;
    assert_eq!(turn(&mut w, &mut g, end - Duration::from_millis(1)).1, None);
    assert_eq!(g.until(), end);
    let gathered = turn(&mut w, &mut g, end).1.expect("its time is up");
    assert_eq!(gathered.machines, [machine("local", None, Some(0)), machine(build.as_str(), None, None)]);
}

#[test]
fn the_list_of_machines_is_waited_for_and_said_incomplete_without_it() {
    let (mut w, build, _) = with_machines();
    w.machines.listed = false;
    w.on_machine_reach(&build, offline());
    let now = Instant::now();
    let this = w.machines.local_id().clone();
    let mut g = Gathering::new(1, now);
    turn(&mut w, &mut g, now);
    g.answered(&this, None);
    assert_eq!(turn(&mut w, &mut g, now).1, None);
    assert!(!turn(&mut w, &mut g, now + GATHER_WITHIN).1.unwrap().complete);
}

#[test]
fn with_no_daemon_nothing_is_waited_for() {
    let (mut w, _, _) = with_machines();
    w.on_unavailable("yori isn't installed".into());
    let now = Instant::now();
    let mut g = Gathering::new(1, now);
    let (asked, gathered) = turn(&mut w, &mut g, now);
    assert_eq!(asked, []);
    assert!(gathered.unwrap().machines.iter().all(|m| m.sessions.is_none() && m.told.is_none()));
}

#[test]
fn an_app_with_no_daemon_of_its_own_counts_only_the_machines_it_owns() {
    let (mut w, build, _) = with_machines();
    w.machines.remote_only = true;
    w.on_connected_mode(true);
    w.on_machines(vec![dialed("build", 3, Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    w.on_machine_reach(&build, offline());
    let now = Instant::now();
    let mut g = Gathering::new(1, now);
    let (asked, gathered) = turn(&mut w, &mut g, now);
    assert_eq!(asked, []);
    assert_eq!(gathered.unwrap().machines, [machine(build.as_str(), None, None)]);
}
