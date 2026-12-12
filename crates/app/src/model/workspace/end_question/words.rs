//! The words of a question about ending a terminal someone else is on, and
//! of a watcher's footer once one ended: every line closing a watched
//! pane says is made here, so a pane's, a tab's and End terminal's
//! questions name people the same way.

use super::onlooker::{Onlooker, Who};
use yori_client::Person;

/// A question's words: what it asks and its confirm button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// The line asked.
    pub text: String,
    /// The confirm button's label.
    pub confirm: String,
}

/// The confirm button when other people are named.
const FOR_EVERYONE: &str = "End for everyone";
/// The confirm button when only your own connections are named.
const THERE_TOO: &str = "End there too";
/// The confirm button once nobody else is on it, and End terminal's.
const END: &str = "End";
/// How a newcomer is marked once the person has been shown them.
const NEW: &str = " (new)";

/// The question for closing one pane: "kai is watching: end it for
/// everyone?". `marked` are named first, each marked new.
pub fn pane_question(named: &[Onlooker], marked: &[Onlooker]) -> Words {
    if named.is_empty() {
        return Words { text: "Nobody else is watching now: end it?".into(), confirm: END.into() };
    }
    let (end, confirm) = ending_words(named);
    Words { text: format!("{}: end it {end}?", watching(named, marked)), confirm: confirm.into() }
}

/// The question for closing a tab, `terminals` of whose terminals are
/// watched: "kai is watching 2 of this tab's terminals: end them for
/// everyone?".
pub fn tab_question(named: &[Onlooker], marked: &[Onlooker], terminals: usize) -> Words {
    if named.is_empty() {
        return Words {
            text: "Nobody else is watching this tab's terminals now: end them?".into(),
            confirm: END.into(),
        };
    }
    let (end, confirm) = ending_words(named);
    Words {
        text: format!("{} {terminals} of this tab's terminals: end them {end}?", watching(named, marked)),
        confirm: confirm.into(),
    }
}

/// End terminal's question about `what` in `session`: "End `cargo run`
/// in api? kai is watching: it ends for everyone.", or with nobody else
/// on it "… Its program is stopped.".
pub fn end_terminal_question(what: &str, session: &str, named: &[Onlooker], marked: &[Onlooker]) -> Words {
    let asked = format!("End `{what}` in {session}?");
    if named.is_empty() {
        return Words { text: format!("{asked} Its program is stopped."), confirm: END.into() };
    }
    let (end, _) = ending_words(named);
    Words { text: format!("{asked} {}: it ends {end}.", watching(named, marked)), confirm: END.into() }
}

/// Who is on it, said in a pane's bar when its end was refused under
/// another open question: "kai is watching".
pub fn watching_line(named: &[Onlooker]) -> String {
    watching(named, &[])
}

/// A watcher's footer once `what` in `session` was ended: by `by` ("kai
/// ended `cargo run` in api"; one of your own other devices, "your desktop
/// ended …"), or, its daemon not saying who, "`cargo run` in api ended".
pub fn ended_line(by: Option<&Person>, what: &str, session: &str) -> String {
    match by {
        Some(p) if p.is_you => format!("your {} ended `{what}` in {session}", p.name),
        Some(p) => format!("{} ended `{what}` in {session}", p.name),
        None => format!("`{what}` in {session} ended"),
    }
}

/// "kai is watching", "kai and sam are watching", "kai and 2 others are
/// watching"; `marked` first, each with " (new)", and all of them named.
fn watching(named: &[Onlooker], marked: &[Onlooker]) -> String {
    let first: Vec<&Onlooker> = marked.iter().filter(|m| named.contains(m)).collect();
    let rest: Vec<&Onlooker> = named.iter().filter(|n| !first.contains(n)).collect();
    let mut shown: Vec<String> = first.iter().map(|m| format!("{}{NEW}", called(m))).collect();
    let all = shown.len() + rest.len();
    // Two or fewer are all named; past that, the newcomers (else the
    // first) are, and the rest counted.
    let named_now = if all <= 2 { all } else { shown.len().max(1) };
    shown.extend(rest.iter().take(named_now - shown.len()).map(|o| called(o)));
    let others = all - shown.len();
    let subject = match others {
        0 => join_and(&shown),
        1 => format!("{} and 1 other", shown.join(", ")),
        n => format!("{} and {n} others", shown.join(", ")),
    };
    let verb = if all == 1 { "is" } else { "are" };
    format!("{subject} {verb} watching")
}

/// What an onlooker is called in a question.
fn called(o: &Onlooker) -> String {
    match o.who {
        Who::Person => o.name.clone(),
        Who::YourDevice => format!("your {}", o.name),
        Who::WindowHere => "another window here".into(),
    }
}

/// "a", "a and b", "a, b and c".
fn join_and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// How the end reaches them: "for everyone" with another person among
/// them, else "there too" (only your own connections).
fn ending_words(named: &[Onlooker]) -> (&'static str, &'static str) {
    if named.iter().any(|o| o.who == Who::Person) { ("for everyone", FOR_EVERYONE) } else { ("there too", THERE_TOO) }
}

#[cfg(test)]
mod tests;
