//! What a worktrees tab asks of a machine's client: its
//! worktrees, listed by its daemon, and the removal of one. The daemon
//! there decides both (an Owner of the machine only, a main checkout
//! never), reads every fact itself and words its own refusals (D27):
//! nothing is guessed here.

use super::answers::as_sent;
use super::{Notice, Notify};
use crate::language::messages::refusals;
use crate::model::machines::MachineId;
use crate::model::worktrees::{NotRemoved, WorktreesEffect, WorktreesNotice};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use yori_client::{Client, Connection, ConnectionTold, Error, ListedWorktrees, MachineState, Options};

/// A successful refresh supersedes the previous list's pending size reply.
/// Keep at most one such reader per machine even if sizes never arrive.
#[derive(Default)]
pub(super) struct Refreshes {
    latest: HashMap<MachineId, watch::Sender<()>>,
}

impl Refreshes {
    pub(super) fn run(
        &mut self,
        effect: WorktreesEffect,
        of: impl FnOnce(&MachineId) -> Option<Arc<Client>>,
        options: Options,
        notify: Notify,
    ) -> JoinHandle<()> {
        let machine = match &effect {
            WorktreesEffect::List { machine } | WorktreesEffect::Remove { machine, .. } => machine,
        };
        let Some(client) = of(machine) else {
            let unanswered = effect.unanswered(refusals::machine_not_connected().into());
            return tokio::spawn(async move { notify.send(Notice::Worktrees(unanswered)).await });
        };
        match effect {
            WorktreesEffect::List { machine } => {
                self.latest.retain(|_, latest| latest.sender_count() > 1);
                let latest = self.latest.entry(machine.clone()).or_insert_with(|| watch::Sender::new(())).clone();
                let remote = (client.state().now() != MachineState::Local).then(|| machine.clone());
                let reader = Reader { options, remote, primary: client.connection() };
                tokio::spawn(reader.list(machine, latest, notify))
            }
            WorktreesEffect::Remove { machine, pane, path, removal } => tokio::spawn(async move {
                let result = client.remove_worktree(&path, removal).await.map_err(not_removed);
                notify.send(Notice::Worktrees(WorktreesNotice::Removed { machine, pane, path, result })).await;
            }),
        }
    }
}

/// The daemon serves requests in order on each connection. Keep slow Git
/// reads off the terminal connection, but never outlive that connection.
struct Reader {
    options: Options,
    remote: Option<MachineId>,
    primary: ConnectionTold,
}

impl Reader {
    async fn list(mut self, machine: MachineId, latest: watch::Sender<()>, notify: Notify) {
        let first = tokio::select! {
            biased;
            () = disconnected(&mut self.primary) => Err(Error::Disconnected),
            answer = read(self.options, self.remote) => answer,
        };
        let (_client, listed) = match first {
            Ok(answer) => answer,
            Err(e) => {
                let result = Err(as_sent(e));
                notify.send(Notice::Worktrees(WorktreesNotice::Listed { machine, result })).await;
                return;
            }
        };
        latest.send_replace(());
        let mut replaced = latest.subscribe();
        let result = Ok(listed.list);
        notify.send(Notice::Worktrees(WorktreesNotice::Listed { machine: machine.clone(), result })).await;
        let list = tokio::select! {
            biased;
            _ = self.primary.next() => None,
            _ = replaced.changed() => None,
            list = listed.measured.list() => list,
        };
        if let Some(list) = list {
            notify.send(Notice::Worktrees(WorktreesNotice::Measured { machine, list })).await;
        }
    }
}

async fn disconnected(primary: &mut ConnectionTold) {
    if primary.now() != Connection::Lost {
        primary.next().await;
    }
}

/// Keep the client alive for the daemon's optional second answer.
async fn read(mut options: Options, remote: Option<MachineId>) -> Result<(Client, ListedWorktrees), Error> {
    options.start_again = false;
    let client = match remote {
        Some(machine) => Client::connect_to_with(options, machine.as_str()).await?,
        None => Client::connect_with(options).await?,
    };
    let listed = client.worktrees().await?;
    Ok((client, listed))
}

/// Why a removal didn't happen: the machine's own answer (git's reason,
/// when git refuses), which alone may lead to Remove anyway; or that it
/// gave none to go on (never asked, never heard back).
fn not_removed(error: Error) -> NotRemoved {
    match error {
        Error::Refused(why) => NotRemoved::Refused(as_sent(why)),
        other => NotRemoved::Unanswered(as_sent(other)),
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
            NotRemoved::Refused(as_sent("contains modified files"))
        );
        // Never asked (a path the wire can't carry), or never heard back.
        for unasked in [Error::NotAnswered("not a path".into()), Error::Disconnected, Error::Closed] {
            assert!(matches!(said(unasked.clone()), NotRemoved::Unanswered(_)), "{unasked:?}");
        }
    }
}
