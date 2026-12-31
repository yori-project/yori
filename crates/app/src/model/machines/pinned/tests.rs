use super::super::tests_support::fingerprint;
use super::*;
use yori_client::{Gives, Machine};

/// A home on "laptop" that dials machines of these names, each by its number,
/// `true` for its own.
fn machines(dialed: &[(&str, u8, bool)]) -> Machines {
    let mut machines = Machines::new("laptop".into());
    machines.set_local(MachineId::of(&fingerprint(1)), "laptop".into());
    let machine = |&(name, n, own): &(&str, u8, bool)| Machine {
        name: name.into(),
        fingerprint: fingerprint(n),
        addresses: vec![],
        gives: if own { Gives::Owner } else { Gives::Sessions(vec![]) },
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    };
    machines.set_dialed(dialed.iter().map(machine).collect());
    machines
}

fn id(n: u8) -> String {
    MachineId::of(&fingerprint(n)).as_str().to_string()
}

fn why(machines: &Machines, who: &str) -> String {
    machines.pinned(who).unwrap_err().in_english()
}

#[test]
fn a_machine_is_named_by_its_id_or_its_whole_name() {
    let machines = machines(&[("build", 3, true)]);
    for who in ["build", &id(3)] {
        assert_eq!(machines.pinned(who).unwrap().id.as_str(), id(3));
    }
    assert_eq!(machines.pinned("laptop").unwrap().id.as_str(), id(1), "this one too");
    for near in ["Build", "buil", "", "local", &id(3)[..12]] {
        assert!(why(&machines, near).contains("no machine is called"), "{near:?}");
    }
}

#[test]
fn an_id_wins_over_another_machine_named_like_it() {
    let named_like_build = id(3);
    let machines = machines(&[(&named_like_build, 4, true), ("build", 3, true)]);
    assert_eq!(machines.pinned(&id(3)).unwrap().name, "build");
}

#[test]
fn a_name_two_have_is_none_and_a_machine_only_shared_is_never_run_on() {
    let machines = machines(&[("build", 3, true), ("build", 5, true), ("kai-box", 4, false), ("laptop", 6, false)]);
    assert_eq!(why(&machines, "build"), "2 machines are called `build`: choose one of them in Settings");
    assert_eq!(machines.pinned(&id(5)).unwrap().id.as_str(), id(5));
    for who in ["kai-box", &id(4)] {
        assert_eq!(why(&machines, who), "can't start a terminal on shared machine `kai-box`");
    }
    assert_eq!(machines.pinned("laptop").unwrap().id.as_str(), id(1), "its own, whoever else shares one");
}

#[test]
fn before_the_machines_are_listed_one_not_there_may_still_come() {
    let machines = Machines::new("laptop".into());
    assert!(why(&machines, "build").contains("aren't listed yet"));
    assert!(why(&machines, "local").contains("aren't listed yet"), "never the id of a machine with no key yet");
}

#[test]
fn a_home_with_no_daemon_never_runs_one_on_itself() {
    let mut machines = machines(&[("build", 3, true)]);
    machines.remote_only = true;
    assert!(machines.pinned("laptop").is_err() && machines.pinned("build").is_ok());
}
