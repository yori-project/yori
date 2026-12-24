//! A history entry's words: the app's English is what `yori history` prints.

use super::*;
use yori_client::history::words;
use yori_client::{ControlHow, ControlMove, InviteId, TerminalId};

fn someone(name: &str) -> Person {
    Person { name: name.into(), fingerprint: None, is_you: false, is_this_device: false }
}

fn kai() -> Person {
    someone("kai")
}

fn laptop() -> Person {
    someone("laptop")
}

fn id() -> TerminalId {
    TerminalId::new("#0000000000000001")
}

fn at() -> String {
    "api/1".into()
}

fn assert_as_the_daemons_command_prints(entries: Vec<Happened>) {
    for happened in entries {
        assert_eq!(line(&happened).in_english(), words::line(&happened), "{happened:?}");
    }
}

#[test]
fn each_entry_is_tagged_by_its_own_kind() {
    let tag = |happened: Happened| kind(&happened).in_english();
    assert_eq!(tag(Happened::Left { who: kai() }), "access");
    assert_eq!(tag(Happened::TerminalLost { terminal: id(), address: at() }), "terminal");
    assert_eq!(tag(Happened::Dropped { entries: 3 }), "session");
    assert_eq!(tag(Happened::SessionEnded), "session");
}

#[test]
fn people_and_key_codes_read_as_the_command_prints_them() {
    let invite = InviteId::for_tests(9);
    let role = |was, now, by| Happened::Role { who: kai(), was, now, by };
    let mut entries = vec![
        Happened::Joined { who: someone(""), role: Role::Viewer, invite: None },
        Happened::Left { who: kai() },
        role(Some(Role::Editor), Some(Role::Viewer), Some(laptop())),
        role(Some(Role::Editor), Some(Role::Viewer), None),
        role(Some(Role::Viewer), None, Some(laptop())),
        role(None, None, Some(laptop())),
        role(Some(Role::Viewer), None, Some(kai())),
        role(None, None, None),
    ];
    for role in [Role::Viewer, Role::Editor, Role::Owner] {
        entries.push(Happened::Joined { who: kai(), role, invite: Some(invite) });
        entries.push(Happened::InviteUsed { invite, by: kai(), role });
        entries.push(role_removed(role));
        for seconds in [45, 90, 600, 3600, 7200] {
            entries.push(Happened::InviteMade { invite, by: laptop(), role, seconds });
        }
    }
    for how in [
        InviteEnd::Revoked,
        InviteEnd::Expired,
        InviteEnd::Failed,
        InviteEnd::SessionEnded,
        InviteEnd::Used { by: "kai".into() },
        InviteEnd::Said("its machine stopped".into()),
        InviteEnd::Disconnected,
    ] {
        entries.push(Happened::InviteEnded { invite, how: how.clone(), by: None });
        entries.push(Happened::InviteEnded { invite, how, by: Some(laptop()) });
    }
    assert_as_the_daemons_command_prints(entries);
}

fn role_removed(role: Role) -> Happened {
    Happened::Role { who: kai(), was: Some(role), now: None, by: Some(laptop()) }
}

#[test]
fn terminals_and_helpers_read_as_the_command_prints_them() {
    let started = |by, command: &str| Happened::TerminalStarted {
        terminal: id(),
        address: at(),
        by,
        command: command.into(),
        conversation: None,
        folder: None,
    };
    let typed = |from_address, times| Happened::TypedInto {
        terminal: id(),
        address: at(),
        by: kai(),
        from: None,
        from_address,
        times,
        last: 0,
    };
    let mut entries = vec![
        started(Some(kai()), ""),
        started(Some(kai()), "cargo test"),
        started(None, "zsh"),
        Happened::TerminalLost { terminal: id(), address: at() },
        Happened::HelperStarted {
            terminal: id(),
            address: at(),
            parent: id(),
            parent_address: "api/2".into(),
            by: kai(),
        },
        Happened::TakenPrivate { terminal: id(), address: at(), to: "api-2/1".into(), by: kai() },
        Happened::SessionEnded,
    ];
    for by in [None, Some(kai())] {
        entries.push(Happened::TerminalRemoved { terminal: id(), address: at(), by: by.clone() });
        for code in [None, Some(0), Some(130)] {
            entries.push(Happened::TerminalEnded { terminal: id(), address: at(), code, by: by.clone() });
        }
    }
    for count in [1, 12] {
        entries.push(Happened::Dropped { entries: count });
        entries.push(Happened::TypingDropped { entries: count });
        entries.push(typed(Some("api/3".into()), count));
        entries.push(typed(None, count));
        entries.push(Happened::TerminalKept { terminal: id(), address: at(), keep: count == 1, by: kai() });
    }
    assert_as_the_daemons_command_prints(entries);
}

#[test]
fn control_reads_as_the_command_prints_it_whoever_drove_and_drives() {
    let ways = [
        ControlHow::Took,
        ControlHow::Handed { by: laptop() },
        ControlHow::Handed { by: someone("mia") },
        ControlHow::HandedBack,
        ControlHow::FirstKey,
        ControlHow::Attached,
        ControlHow::Released,
        ControlHow::DriverLeft,
        ControlHow::Lowered { by: Some(laptop()), by_an_owner: true },
        ControlHow::Lowered { by: None, by_an_owner: true },
        ControlHow::Lowered { by: None, by_an_owner: false },
        ControlHow::Ended,
        ControlHow::TakenPrivate { by: laptop() },
    ];
    let mut entries = Vec::new();
    for how in ways {
        for from in [None, Some(laptop())] {
            for to in [None, Some(kai())] {
                let moved = ControlMove { from: from.clone(), to, how: how.clone() };
                entries.push(Happened::Control { terminal: id(), address: at(), moved });
            }
        }
    }
    assert_as_the_daemons_command_prints(entries);
}
