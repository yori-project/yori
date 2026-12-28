//! Ending a terminal for the model: checked by its daemon when it can
//! check an end, naming whom the person was asked about; a plain end to a
//! daemon that can't, as before checked ends; each answer as the model's
//! end outcome.

use super::answers::as_sent;
use crate::language::messages::refusals;
use crate::model::workspace::{EndOutcome, Onlooker, Who, onlooker_of};
use yori_client::{CheckedEnd, Client, Error, PersonId, TerminalId, Watcher};

/// End `terminal` through `client`, naming `others` (whom the person was
/// asked about), and say how it settled.
pub(super) async fn end_checked(client: &Client, terminal: &TerminalId, others: &[Onlooker]) -> EndOutcome {
    let named: Vec<PersonId> = others.iter().filter_map(|o| o.id).collect();
    match client.end_checked(terminal, &named).await {
        // Nothing left running there: the close goes on.
        Ok(CheckedEnd::Ended | CheckedEnd::AlreadyEnded | CheckedEnd::NotFound) => EndOutcome::Ended,
        Ok(CheckedEnd::Watched(watchers)) => EndOutcome::Watched(onlookers(client, terminal, watchers)),
        Ok(CheckedEnd::NotAllowed) => EndOutcome::Failed(refusals::cant_end().into()),
        Ok(CheckedEnd::Unreachable) => EndOutcome::Failed(refusals::cant_end_now().into()),
        Ok(CheckedEnd::NotChecked) => match client.end(terminal).await {
            Ok(()) => EndOutcome::Ended,
            Err(e) => not_ended(e),
        },
        Err(e) => not_ended(e),
    }
}

/// What an end that came back as `why` comes to: refused, or never answered,
/// so that it may have been done all the same.
fn not_ended(why: Error) -> EndOutcome {
    match why {
        Error::Disconnected | Error::Closed | Error::Busy | Error::NoAnswer(_) | Error::NotAnswered(_) => {
            EndOutcome::NotAnswered(as_sent(why))
        }
        _ => EndOutcome::Failed(as_sent(why)),
    }
}

/// A refusal's `watchers`, as the client's list (which already has them
/// all) says whose each is.
fn onlookers(client: &Client, terminal: &TerminalId, watchers: Vec<Watcher>) -> Vec<Onlooker> {
    let sessions = client.sessions_now();
    let listed = sessions.iter().flat_map(|s| s.terminals.iter()).find(|t| &t.id == terminal);
    watchers
        .into_iter()
        .map(|w| match listed {
            Some(t) => onlooker_of(t, w),
            // Gone from the list since: named as the refusal names them.
            None => Onlooker { name: w.name, who: Who::Person, id: Some(w.id) },
        })
        .collect()
}

#[cfg(test)]
mod tests;
