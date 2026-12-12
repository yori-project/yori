//! Ending a terminal for the model: checked by its daemon when it can
//! check an end, naming whom the person was asked about; a plain end to a
//! daemon that can't, as before checked ends; each answer as the model's
//! end outcome.

use crate::model::workspace::{EndOutcome, Onlooker, Who, onlooker_of};
use yori_client::{CheckedEnd, Client, PersonId, TerminalId, Watcher};

/// End `terminal` through `client`, naming `others` (whom the person was
/// asked about), and say how it settled.
pub(super) async fn end_checked(client: &Client, terminal: &TerminalId, others: &[Onlooker]) -> EndOutcome {
    let named: Vec<PersonId> = others.iter().filter_map(|o| o.id).collect();
    match client.end_checked(terminal, &named).await {
        // Nothing left running there: the close goes on.
        Ok(CheckedEnd::Ended | CheckedEnd::AlreadyEnded | CheckedEnd::NotFound) => EndOutcome::Ended,
        Ok(CheckedEnd::Watched(watchers)) => EndOutcome::Watched(onlookers(client, terminal, watchers)),
        Ok(CheckedEnd::NotAllowed) => EndOutcome::Failed(NOT_ALLOWED.into()),
        Ok(CheckedEnd::Unreachable) => EndOutcome::Failed(UNREACHABLE.into()),
        Ok(CheckedEnd::NotChecked) => match client.end(terminal).await {
            Ok(()) => EndOutcome::Ended,
            Err(e) => EndOutcome::Failed(e.to_string()),
        },
        Err(e) => EndOutcome::Failed(e.to_string()),
    }
}

/// Why an end this person may not make did nothing.
const NOT_ALLOWED: &str = "only an owner, or the editor who started it, can end it";
/// Why an end its machine couldn't pass on did nothing.
const UNREACHABLE: &str = "its program can't be reached now: nothing ended";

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
