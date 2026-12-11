//! What a machine's client is told of its daemon: its build, as each
//! connection's welcome says it, and the files it didn't read; and, for
//! this machine's own client, its connection lost and made again. Told to
//! the window as each changes, until its task is aborted.

use super::Notify;
use super::notice::Notice;
use crate::model::machines::MachineId;
use yori_client::{BuildTold, Client, ConnectionTold, FilesNotReadTold};

/// Tell the window what `machine`'s daemon says of itself: now, then at
/// each change. Runs until its task is aborted, as the machine is let go or
/// the app closes: each watch holds the client's runtime, so it doesn't end
/// by itself while the task runs.
pub(super) fn daemon_told(client: &Client, machine: MachineId, notify: Notify) -> impl Future<Output = ()> + use<> {
    let (builds, files) = (client.build(), client.files_not_read());
    async move {
        tokio::join!(builds_of(builds, machine.clone(), notify.clone()), files_not_read_of(files, machine, notify));
    }
}

/// Say what `machine`'s client is told of its daemon's build: now, then
/// each change (a hand-over, a restart or an update reconnects, and the
/// new connection's welcome says the build).
async fn builds_of(mut builds: BuildTold, machine: MachineId, notify: Notify) {
    notify.send(Notice::Build { machine: machine.clone(), build: builds.now() }).await;
    while let Some(build) = builds.next().await {
        notify.send(Notice::Build { machine: machine.clone(), build }).await;
    }
}

/// Say what `machine`'s client is told of the files its daemon didn't
/// read: now, then each change, until the client shuts down.
async fn files_not_read_of(mut files: FilesNotReadTold, machine: MachineId, notify: Notify) {
    notify.send(Notice::FilesNotRead { machine: machine.clone(), told: files.now() }).await;
    while let Some(told) = files.next().await {
        notify.send(Notice::FilesNotRead { machine: machine.clone(), told }).await;
    }
}

/// Tell the window of this machine's client's connection to its daemon:
/// now, then each change (lost, and made again by the client itself after
/// the daemon restarts), until the client shuts down.
pub(super) async fn connection_of(mut told: ConnectionTold, notify: Notify) {
    notify.send(Notice::LocalConnection(told.now())).await;
    while let Some(connection) = told.next().await {
        notify.send(Notice::LocalConnection(connection)).await;
    }
}

#[cfg(test)]
mod tests;
