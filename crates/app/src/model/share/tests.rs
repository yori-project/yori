//! Tests of the Share dialog's words and its list of people with access.

use super::*;
use yori_client::{GivenSession, TrustedMember};

fn fp(n: u8) -> Fingerprint {
    Fingerprint::parse(&format!("{n:02x}").repeat(8)).unwrap()
}

#[test]
fn the_words_people_compare_and_read() {
    assert_eq!(shown_digits("482913"), "482 · 913");
    assert_eq!(join_line("otter-lamp-49-river", "studio.example"), "yori join otter-lamp-49-river --at studio.example");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let left = |expires| Said::from(ends_in(expires, now)).in_english();
    assert_eq!(left(now + Duration::from_secs(450)), "ends in 8 min");
    assert_eq!(left(now + Duration::from_secs(40)), "ends in 40 s");
    assert_eq!(left(now), "ended");
    assert_eq!(Works::OneHour.duration(), Duration::from_secs(3600));
    assert_eq!(Said::from(super::super::role_words::they_can(Role::Viewer)).in_english(), "Watch only");
    let q = Question {
        ask: 1,
        join: JoinId::for_tests(2),
        name: "kai".into(),
        fingerprint: fp(0x4f),
        digits: "482913".into(),
        role: Role::Editor,
        shown_at: None,
        deferred: false,
    };
    assert!(!q.answerable(Instant::now()), "not until it is shown");
    assert_eq!(
        Said::from(q.text("api")).in_english(),
        "kai (4f4f…4f4f) wants to join api as an editor. Does their screen show 482 · 913?"
    );
}

#[test]
fn people_with_access_are_you_then_owners_then_members_of_this_session_then_its_invites() {
    let machine = MachineId::new(fp(1).to_string().replace(' ', ""));
    let session = SessionId::new("#0000000000000007");
    let share = Share::new(machine.clone(), "studio".into(), session.clone(), "api".into());
    let given = |s: &str, role| GivenSession { session: SessionId::new(s), name: None, role };
    let access = Access {
        trusted: Trusted {
            devices: vec![],
            members: vec![
                TrustedMember {
                    name: "kai".into(),
                    fingerprint: fp(2),
                    since: SystemTime::UNIX_EPOCH,
                    sessions: vec![given("#0000000000000007", Role::Editor)],
                },
                TrustedMember {
                    name: "mia".into(),
                    fingerprint: fp(3),
                    since: SystemTime::UNIX_EPOCH,
                    sessions: vec![given("#0000000000000009", Role::Editor)],
                },
            ],
        },
        invites: vec![],
    };
    let rows = people(&share, Some(&access), &MachineId::of(&fp(9)), None, SystemTime::UNIX_EPOCH);
    let names: Vec<(String, Kind)> = rows.iter().map(|r| (r.called().in_english(), r.kind)).collect();
    assert_eq!(names, [("You".into(), Kind::You), ("kai".into(), Kind::Member)], "mia has no role in api");
    assert_eq!(rows[0].sub.in_english(), "owner · studio");
    assert_eq!(rows[1].sub.in_english(), format!("editor · not here · key {}", fp(2).short()));
    assert_eq!(rows[1].initials, "K");
}
