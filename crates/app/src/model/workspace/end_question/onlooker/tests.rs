use super::*;
use crate::model::machines::tests_support::fingerprint;
use crate::model::workspace::tests::terminal;
use yori_client::{MemberId, TerminalState};

/// A watcher `id` called `name`, on the device keyed `key` (`None`: the
/// machine's own socket), counted as `counted` by a daemon that checks ends.
fn watcher(id: u64, name: &str, key: Option<u8>, is_you: bool, counted: PersonId) -> Member {
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint: key.map(fingerprint),
        role: Role::Editor,
        is_you,
        counted_as: Some(Watcher { id: counted, name: name.into() }),
        this_connection: false,
    }
}

fn watched_by(watchers: Vec<Member>) -> Terminal {
    let mut t = terminal("t", TerminalState::Running).terminals.remove(0);
    t.watchers = watchers;
    t
}

fn said(on: &[Onlooker]) -> Vec<(&str, Who)> {
    on.iter().map(|o| (o.name.as_str(), o.who)).collect()
}

#[test]
fn your_own_connections_are_another_window_here_or_your_other_device() {
    let conn = |id| PersonId::Connection(MemberId::for_tests(id));
    let me = Member { this_connection: true, ..watcher(1, "desktop", Some(1), true, conn(1)) };
    let t = watched_by(vec![
        me,
        watcher(2, "desktop", Some(1), true, conn(2)),
        watcher(3, "laptop", Some(2), true, conn(3)),
        watcher(4, "kai", Some(7), false, PersonId::Member(fingerprint(7))),
        watcher(5, "studio", None, false, PersonId::Owners),
    ]);
    let on = onlookers_of(&t, "studio");
    assert_eq!(
        said(&on),
        [("desktop", Who::WindowHere), ("laptop", Who::YourDevice), ("kai", Who::Person), ("studio", Who::Person)]
    );
    assert_eq!(on[2].id, Some(PersonId::Member(fingerprint(7))), "named as its daemon counts them");
}

#[test]
fn a_daemon_that_cant_check_an_end_is_named_from_its_listing_with_no_ids() {
    let old = |id, name: &str, role, is_you| Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint: None,
        role,
        is_you,
        counted_as: None,
        this_connection: false,
    };
    let t = watched_by(vec![
        old(1, "me", Role::Owner, true),
        old(2, "kai", Role::Editor, false),
        old(3, "kai", Role::Editor, false),
        old(4, "alice", Role::Owner, false),
    ]);
    let on = onlookers_of(&t, "studio");
    assert_eq!(said(&on), [("kai", Who::Person), ("studio", Who::Person)]);
    assert!(on.iter().all(|o| o.id.is_none()));
}
