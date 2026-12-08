//! What a worktrees tab asks of a machine's client: its
//! worktrees, listed by its daemon, and the removal of one. The daemon
//! there decides both (an Owner of the machine only, a main checkout
//! never), reads every fact itself and words its own refusals (D27):
//! nothing is guessed here.

use super::{Notice, Notify};
use crate::model::machines::MachineId;
use crate::model::worktrees::{NotRemoved, WorktreesEffect, WorktreesNotice};
use std::sync::Arc;
use tokio::task::JoinHandle;
use yori_client::{Client, Error};

/// Carry out `effect`, with `of` the client of a machine (none while it
/// isn't connected: the tab is told so).
pub(super) fn run(
    effect: WorktreesEffect,
    of: impl Fn(&MachineId) -> Option<Arc<Client>>,
    notify: &Notify,
    tasks: &mut Vec<JoinHandle<()>>,
) {
    let notify = notify.clone();
    let machine = match &effect {
        WorktreesEffect::List { machine } | WorktreesEffect::Remove { machine, .. } => machine,
    };
    let Some(client) = of(machine) else {
        let unanswered = effect.unanswered("that machine isn't connected".to_string());
        tasks.push(tokio::spawn(async move { notify.send(Notice::Worktrees(unanswered)).await }));
        return;
    };
    tasks.push(tokio::spawn(async move {
        let answer = match effect {
            WorktreesEffect::List { machine } => return list(&client, machine, &notify).await,
            WorktreesEffect::Remove { machine, pane, path, removal } => {
                let result = client.remove_worktree(&path, removal).await.map_err(not_removed);
                WorktreesNotice::Removed { machine, pane, path, result }
            }
        };
        notify.send(Notice::Worktrees(answer)).await;
    }));
}

/// Ask `client` for `machine`'s worktrees and tell the tab its answer;
/// then, when that lacked a size, the list its daemon sends by itself
/// once it has measured them. Nothing is asked twice and nothing here
/// waits a set time: the second list comes when the daemon sends it, or
/// never if the connection ends first (D27).
async fn list(client: &Client, machine: MachineId, notify: &Notify) {
    let (result, measured) = match client.worktrees().await {
        Ok(listed) => (Ok(listed.list), Some(listed.measured)),
        Err(e) => (Err(e.to_string()), None),
    };
    notify.send(Notice::Worktrees(WorktreesNotice::Listed { machine: machine.clone(), result })).await;
    let Some(measured) = measured else { return };
    if let Some(list) = measured.list().await {
        notify.send(Notice::Worktrees(WorktreesNotice::Measured { machine, list })).await;
    }
}

/// Why a removal didn't happen: the machine's own answer (git's reason,
/// when git refuses), which alone may lead to Remove anyway; or that it
/// gave none to go on (never asked, never heard back).
fn not_removed(error: Error) -> NotRemoved {
    match error {
        Error::Refused(why) => NotRemoved::Refused(why),
        other => NotRemoved::Unanswered(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_daemons_own_refusal_reads_as_one() {
        let said = |error| not_removed(error);
        assert_eq!(
            said(Error::Refused("contains modified files".into())),
            NotRemoved::Refused("contains modified files".into())
        );
        // Never asked (too old, a path the wire can't carry), or never heard back.
        for unasked in [Error::NotAnswered("too old".into()), Error::Disconnected, Error::Closed] {
            assert!(matches!(said(unasked.clone()), NotRemoved::Unanswered(_)), "{unasked:?}");
        }
    }
}
