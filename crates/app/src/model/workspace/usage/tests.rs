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
    let mut g = Gathering::new(4);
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
    let mut g = Gathering::new(1);
    turn(&mut w, &mut g, now);
    g.answered(&this, Some(ID));
    let gathered = turn(&mut w, &mut g, now).1.expect("nothing left to wait for");
    assert_eq!(gathered.machines[1], machine(build.as_str(), None, None));
}

#[test]
fn a_machine_still_dialed_and_an_answer_that_never_comes_are_waited_for_a_minute() {
    let (mut w, build, _) = with_machines();
    let now = Instant::now();
    let mut g = Gathering::new(1);
    let end = now + GATHER_WITHIN;
    assert_eq!(turn(&mut w, &mut g, now).1, None);
    assert_eq!(turn(&mut w, &mut g, end - Duration::from_millis(1)).1, None);
    assert_eq!(g.until(), Some(end));
    let gathered = turn(&mut w, &mut g, end).1.expect("its time is up");
    assert_eq!(gathered.machines, [machine("local", None, Some(0)), machine(build.as_str(), None, None)]);
}

#[test]
fn nothing_is_gathered_before_the_list_of_machines_is_read_however_long_that_takes() {
    let (mut w, build, _) = with_machines();
    w.machines.listed = false;
    w.on_unavailable("the daemon is starting".into());
    let start = Instant::now();
    let mut g = Gathering::new(1);
    for later in [Duration::ZERO, GATHER_WITHIN, 60 * GATHER_WITHIN] {
        assert_eq!(turn(&mut w, &mut g, start + later), (vec![], None));
        assert_eq!(g.until(), None);
    }
    // The daemon connects and lists them: gathered as ever, a minute from then.
    let now = start + 61 * GATHER_WITHIN;
    let this = w.machines.local_id().clone();
    w.on_connected();
    w.on_machines(vec![dialed("build", 3, Gives::Owner)]);
    w.on_machine_reach(&build, offline());
    assert_eq!(turn(&mut w, &mut g, now), (vec![this.clone()], None));
    assert_eq!(g.until(), Some(now + GATHER_WITHIN));
    g.answered(&this, Some(ID));
    let gathered = turn(&mut w, &mut g, now).1.unwrap();
    assert_eq!(gathered.machines, [machine("local", Some(ID), Some(0)), machine(build.as_str(), None, None)]);
}

#[test]
fn this_machine_is_left_out_while_its_daemon_is_unavailable() {
    let (mut w, build, _) = with_machines();
    w.on_unavailable("the daemon went away".into());
    let mut g = Gathering::new(1);
    let (asked, gathered) = turn(&mut w, &mut g, Instant::now());
    assert_eq!(asked, []);
    // Not all there are, so what this machine told before isn't forgotten.
    let machines = vec![machine(build.as_str(), None, None)];
    assert_eq!(gathered, Some(Gathered { round: 1, machines, complete: false }));
}

#[test]
fn an_app_with_no_daemon_of_its_own_counts_only_the_machines_it_owns() {
    let (mut w, build, _) = with_machines();
    w.machines.remote_only = true;
    w.on_connected_mode(true);
    w.on_machines(vec![dialed("build", 3, Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    w.on_machine_reach(&build, offline());
    let now = Instant::now();
    let mut g = Gathering::new(1);
    let (asked, gathered) = turn(&mut w, &mut g, now);
    assert_eq!(asked, []);
    assert_eq!(gathered.unwrap().machines, [machine(build.as_str(), None, None)]);
}
