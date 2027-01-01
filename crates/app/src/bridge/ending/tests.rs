use super::*;
use crate::bridge::played_daemon::{Connection, play, released};
use std::time::Duration;
use yori_client::Options;
use yori_proto::{ClientMsg, capability};

const WAIT: Duration = Duration::from_secs(10);

/// What a daemon that lacks `lacks` hears from an end naming kai.
async fn heard_from_an_end(lacks: &'static [&'static str]) -> (EndOutcome, Vec<ClientMsg>) {
    let played = play(vec![Connection {
        build: released("aaaaaaa"),
        files: None,
        forwards: Vec::new(),
        lacks,
        sessions: Vec::new(),
        then: Vec::new(),
    }]);
    let mut options = Options::new(&played.home);
    // Never a real daemon started in its place.
    options.start_again = false;
    let client = tokio::time::timeout(WAIT, Client::connect_with(options)).await.unwrap().unwrap();
    let kai = Onlooker { name: "kai".into(), who: Who::Person, id: Some(PersonId::Owners) };
    let outcome = tokio::time::timeout(WAIT, end_checked(&client, &TerminalId::new("t1"), &[kai])).await.unwrap();
    let heard = played.heard.lock().unwrap().clone();
    (outcome, heard)
}

fn kills(heard: &[ClientMsg]) -> usize {
    heard.iter().filter(|m| matches!(m, ClientMsg::Kill { .. })).count()
}

fn checked(heard: &[ClientMsg]) -> usize {
    heard.iter().filter(|m| matches!(m, ClientMsg::EndChecked { .. })).count()
}

#[tokio::test]
async fn a_daemon_that_cant_check_an_end_is_sent_a_plain_end_and_never_a_checked_one() {
    let (outcome, heard) = heard_from_an_end(&[capability::CHECKED_END]).await;
    assert_eq!((kills(&heard), checked(&heard)), (1, 0), "{heard:?}");
    // The played daemon refuses what it hears: said, as an end that failed.
    assert!(matches!(outcome, EndOutcome::Failed(_)), "{outcome:?}");
}

#[tokio::test]
async fn a_daemon_that_checks_ends_is_sent_the_checked_end_naming_them_and_never_a_plain_one() {
    let (outcome, heard) = heard_from_an_end(&[]).await;
    assert_eq!((kills(&heard), checked(&heard)), (0, 1), "{heard:?}");
    let named = heard.iter().find_map(|m| match m {
        ClientMsg::EndChecked { others, .. } => Some(others.clone()),
        _ => None,
    });
    assert_eq!(named, Some(vec![yori_proto::PersonId::Owners]));
    assert!(matches!(outcome, EndOutcome::Failed(_)), "{outcome:?}");
}

#[test]
fn an_end_never_answered_is_told_from_one_refused() {
    for lost in [Error::Disconnected, Error::Closed, Error::Busy, Error::NotAnswered("no".into())] {
        assert!(matches!(not_ended(lost), EndOutcome::NotAnswered(_)));
    }
    assert!(matches!(not_ended(Error::Refused("no".into())), EndOutcome::Failed(_)));
}
