//! The words of a question about ending a terminal someone else is on, and
//! of a watcher's footer once one ended: every line closing a watched
//! pane says is made here, so a pane's, a tab's and End terminal's
//! questions name people the same way.

use super::onlooker::{Onlooker, Who};
use crate::language::messages::ending;
use crate::language::messages::words::sentences;
use crate::language::{Message, Said, Theirs};
use yori_client::Person;

/// A question's words: what it asks and its confirm button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// The line asked.
    pub text: Said,
    /// The confirm button's label.
    pub confirm: Message,
}

impl Words {
    fn new(text: impl Into<Said>, confirm: Message) -> Words {
        Words { text: text.into(), confirm }
    }
}

/// The question for closing one pane: "kai is watching: end it for
/// everyone?". `marked` are named first, each marked new.
pub fn pane_question(named: &[Onlooker], marked: &[Onlooker]) -> Words {
    if named.is_empty() {
        return Words::new(ending::nobody_on_it(), ending::end());
    }
    let watching = watching(named, marked);
    match reaches(named) {
        Reach::Everyone => Words::new(ending::end_it_for_everyone(watching), ending::end_for_everyone()),
        Reach::YourOthers => Words::new(ending::end_it_there_too(watching), ending::end_there_too()),
    }
}

/// The question for closing a tab, `terminals` of whose terminals are
/// watched: "kai is watching 2 of this tab's terminals: end them for
/// everyone?".
pub fn tab_question(named: &[Onlooker], marked: &[Onlooker], terminals: usize) -> Words {
    let Some(names) = names(named, marked) else {
        return Words::new(ending::nobody_on_them(), ending::end());
    };
    let terminals = Theirs::number(terminals);
    let watching = match named {
        [_] => ending::is_watching_some(names, terminals),
        _ => ending::are_watching_some(names, terminals),
    };
    match reaches(named) {
        Reach::Everyone => Words::new(ending::end_them_for_everyone(watching), ending::end_for_everyone()),
        Reach::YourOthers => Words::new(ending::end_them_there_too(watching), ending::end_there_too()),
    }
}

/// End terminal's question about `what` in `session`: "End `cargo run`
/// in api? kai is watching: it ends for everyone.", or with nobody else
/// on it "… Its program is stopped.".
pub fn end_terminal_question(what: Said, session: Said, named: &[Onlooker], marked: &[Onlooker]) -> Words {
    let asked = ending::end_question(what, session);
    let then = match reaches(named) {
        _ if named.is_empty() => ending::program_stops(),
        Reach::Everyone => ending::ends_for_everyone(watching(named, marked)),
        Reach::YourOthers => ending::ends_there_too(watching(named, marked)),
    };
    Words::new(sentences(asked, then), ending::end())
}

/// Who is on it, said in a pane's bar when its end was refused under
/// another open question: "kai is watching".
pub fn watching_line(named: &[Onlooker]) -> Said {
    watching(named, &[])
}

/// A watcher's footer once `what` in `session` was ended: by `by` ("kai
/// ended `cargo run` in api"; one of your own other devices, "your desktop
/// ended …"), or, its daemon not saying who, "`cargo run` in api ended".
pub fn ended_line(by: Option<&Person>, what: Said, session: Said) -> Message {
    match by {
        Some(p) if p.is_you => ending::ended_by(ending::your_device(Theirs::name(&p.name)), what, session),
        Some(p) => ending::ended_by(Theirs::name(&p.name), what, session),
        None => ending::ended(what, session),
    }
}

/// "kai is watching", "kai and sam are watching", "kai and 2 others are
/// watching"; nothing with nobody named.
fn watching(named: &[Onlooker], marked: &[Onlooker]) -> Said {
    let names = names(named, marked).unwrap_or_else(|| Theirs::name("").into());
    match named {
        [_] => ending::is_watching(names).into(),
        _ => ending::are_watching(names).into(),
    }
}

/// Those named, `marked` first, each with " (new)", and all of them named:
/// "kai", "kai and sam", "kai and 2 others".
fn names(named: &[Onlooker], marked: &[Onlooker]) -> Option<Said> {
    let first: Vec<&Onlooker> = marked.iter().filter(|m| named.contains(m)).collect();
    let rest: Vec<&Onlooker> = named.iter().filter(|n| !first.contains(n)).collect();
    let mut shown: Vec<Said> = first.iter().map(|m| ending::newcomer(called(m)).into()).collect();
    let all = shown.len() + rest.len();
    // Two or fewer are all named; past that, the newcomers (else the
    // first) are, and the rest counted.
    let named_now = if all <= 2 { all } else { shown.len().max(1) };
    shown.extend(rest.iter().take(named_now - shown.len()).map(|o| called(o)));
    match all - shown.len() {
        0 => Said::list_all(shown),
        others => Said::list(shown).map(|names| ending::others(names, others as u64).into()),
    }
}

/// What an onlooker is called in a question.
fn called(o: &Onlooker) -> Said {
    match o.who {
        Who::Person => Theirs::name(&o.name).into(),
        Who::YourDevice => ending::your_device(Theirs::name(&o.name)).into(),
        Who::WindowHere => ending::window_here().into(),
    }
}

/// Whom an end reaches besides this window.
enum Reach {
    /// Another person among them.
    Everyone,
    /// Only your own other connections.
    YourOthers,
}

fn reaches(named: &[Onlooker]) -> Reach {
    match named.iter().any(|o| o.who == Who::Person) {
        true => Reach::Everyone,
        false => Reach::YourOthers,
    }
}

#[cfg(test)]
mod tests;
