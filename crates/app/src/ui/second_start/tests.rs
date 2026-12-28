//! What a second start comes to, by what the running app says.

use super::*;
use std::cell::Cell;

/// What a start comes to when the folder is free from the `free`th try on,
/// and the running app says each of `says` in turn, then the last again; and
/// how often it was asked.
fn settled(free: usize, says: &[Answer], wait: Duration) -> (&'static str, usize) {
    let folder = std::env::temp_dir().join(format!("yori-app-no-such-folder-{}", std::process::id()));
    let (tried, asked) = (Cell::new(0), Cell::new(0));
    let lock = || {
        tried.set(tried.get() + 1);
        // A folder that isn't there can't be locked by anyone.
        (tried.get() > free).then(|| StateLock::take(&folder).unwrap())
    };
    let ask = || {
        asked.set(asked.get() + 1);
        says[(asked.get() - 1).min(says.len() - 1)]
    };
    let what = match settle(lock, ask, wait) {
        Start::Opens(_) => "opens",
        Start::IsRunning => "is running",
        Start::NotAnswering => "not answering",
    };
    (what, asked.get())
}

const LONG: Duration = Duration::from_secs(60);
const NEVER: usize = usize::MAX;

#[test]
fn with_no_app_running_it_opens_at_once() {
    assert_eq!(settled(0, &[Answer::Nobody], LONG), ("opens", 1));
}

#[test]
fn a_running_app_that_came_forward_ends_it_at_once() {
    assert_eq!(settled(NEVER, &[Answer::Raised], LONG), ("is running", 1));
    // Where the folder can't be locked, or by a version from before the lock.
    assert_eq!(settled(0, &[Answer::Raised], LONG), ("is running", 1));
}

#[test]
fn one_that_says_nothing_isnt_waited_for_again() {
    assert_eq!(settled(NEVER, &[Answer::None], LONG), ("not answering", 1));
}

#[test]
fn one_that_is_closing_is_waited_for_and_then_it_opens() {
    let closes = [Answer::Closing, Answer::Closing, Answer::Nobody];
    assert_eq!(settled(4, &closes, LONG), ("opens", 5));
    // Free already, but the app that had it isn't done.
    assert_eq!(settled(0, &closes, LONG), ("opens", 3));
}

#[test]
fn one_that_is_starting_is_asked_until_it_can_answer() {
    assert_eq!(settled(NEVER, &[Answer::Nobody, Answer::Nobody, Answer::Raised], LONG), ("is running", 3));
}

#[test]
fn one_that_never_ends_is_waited_for_only_so_long() {
    for says in [Answer::Closing, Answer::Nobody] {
        assert_eq!(settled(NEVER, &[says], Duration::ZERO), ("not answering", 1));
    }
}

#[cfg(unix)]
#[test]
fn a_reply_says_running_closing_or_nothing() {
    use super::system::answer_of;
    use std::io::ErrorKind;
    let closing = automation::closing().to_string();
    let older = automation::error("no request called Some(\"raise\")").to_string();
    let said = [("{\"ok\":true}", Answer::Raised), (&closing, Answer::Closing), (&older, Answer::None)];
    for (reply, answer) in said.into_iter().chain([("", Answer::Closing), ("what?", Answer::None)]) {
        assert_eq!(answer_of(Ok(reply.into())), answer, "{reply}");
    }
    assert_eq!(answer_of(Err(ErrorKind::WouldBlock.into())), Answer::None);
    assert_eq!(answer_of(Err(ErrorKind::ConnectionReset.into())), Answer::Closing);
}
