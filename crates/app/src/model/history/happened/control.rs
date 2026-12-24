//! How control of a terminal moved, in words: who took it, handed it over
//! or back, or stopped driving, and why.

use super::person;
use crate::language::messages::{history, panes};
use crate::language::{Message, Theirs};
use yori_client::{ControlHow, ControlMove, Person};

/// How control of `terminal` moved.
pub(super) fn line(terminal: &Theirs, moved: &ControlMove) -> Message {
    let (from, to) = (moved.from.as_ref(), moved.to.as_ref());
    given(&moved.how, terminal, from, to)
        .or_else(|| stopped(&moved.how, terminal, from?))
        .unwrap_or_else(|| who_drives(terminal, to))
}

/// Control taken, handed over or back, or come to someone; `None` when
/// `how` is none of these, or doesn't fit who drove and who drives.
fn given(how: &ControlHow, terminal: &Theirs, from: Option<&Person>, to: Option<&Person>) -> Option<Message> {
    let terminal = terminal.clone();
    Some(match (how, from, to) {
        (ControlHow::Took, Some(from), Some(to)) => history::took_from(person(to), terminal, person(from)),
        (ControlHow::Took, None, Some(to)) => history::took(person(to), terminal),
        (ControlHow::Handed { by }, Some(from), Some(to)) if from.name != by.name => {
            history::handed_from(person(by), terminal, person(from), person(to))
        }
        (ControlHow::Handed { by }, _, Some(to)) => history::handed(person(by), terminal, person(to)),
        (ControlHow::HandedBack, Some(from), Some(to)) => history::handed_back(person(from), terminal, person(to)),
        (ControlHow::HandedBack, Some(from), None) => history::handed_back_to_nobody(person(from), terminal),
        (ControlHow::FirstKey, _, Some(to)) => history::took_by_keys(person(to), terminal),
        _ => return None,
    })
}

/// `from` stopped driving, and why; `None` when `how` isn't that.
fn stopped(how: &ControlHow, terminal: &Theirs, from: &Person) -> Option<Message> {
    let (from, terminal) = (person(from), terminal.clone());
    Some(match how {
        ControlHow::Released => history::stopped_driving(from, terminal),
        ControlHow::DriverLeft => history::driver_left(from, terminal),
        ControlHow::Lowered { by: Some(by), .. } => history::driver_lowered_by(from, terminal, person(by)),
        ControlHow::Lowered { by: None, by_an_owner: true } => {
            history::driver_lowered_by(from, terminal, panes::an_owner())
        }
        ControlHow::Lowered { by: None, by_an_owner: false } => history::driver_lowered(from, terminal),
        ControlHow::Ended => history::driver_ended(from, terminal),
        ControlHow::TakenPrivate { by } => history::driver_taken_private(from, terminal, person(by)),
        _ => return None,
    })
}

/// Who drives `terminal` now, `to`, or nobody.
fn who_drives(terminal: &Theirs, to: Option<&Person>) -> Message {
    match to {
        Some(to) => history::drives(person(to), terminal.clone()),
        None => history::nobody_drives(terminal.clone()),
    }
}
