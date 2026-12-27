//! What a machine's client is told of its daemon: its build, as each
//! connection's welcome says it, and the files it didn't read; and, for
//! this machine's own client, its connection lost and made again. Told to
//! the window as each changes, until its task is aborted.

use super::Notify;
use super::notice::Notice;
use crate::model::machines::MachineId;
use yori_client::{BuildTold, Client, ConnectionTold, FilesNotReadTold, HomeRelayTold};

/// Tell the window what `machine`'s daemon says of itself: now, then at
/// each change. Runs until its task is aborted, as the machine is let go or
/// the app closes: each watch holds the client's runtime, so it doesn't end
/// by itself while the task runs.
pub(super) fn daemon_told(
    client: std::sync::Arc<Client>,
    machine: MachineId,
    notify: Notify,
) -> impl Future<Output = ()> + use<> {
    let (builds, files, home_relay) = (client.build(), client.files_not_read(), client.home_relay_watch());
    async move {
        tokio::join!(
            opens_of(&client, machine.clone(), notify.clone()),
            builds_of(builds, machine.clone(), notify.clone()),
            files_not_read_of(files, machine.clone(), notify.clone()),
            home_relay_of(home_relay, machine, notify),
        );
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

/// Say what `machine`'s client is told of its daemon's home relay: now (when
/// already known), then each change, until the client shuts down.
async fn home_relay_of(mut relays: HomeRelayTold, machine: MachineId, notify: Notify) {
    if let Some(relay) = relays.now() {
        notify.send(Notice::HomeRelay { machine: machine.clone(), relay: Some(relay) }).await;
    }
    while let Some(relay) = relays.next().await {
        notify.send(Notice::HomeRelay { machine: machine.clone(), relay }).await;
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

/// The client checks capability on each link, including after handover.
/// Only the daemon can grant a subscription to this device.
async fn opens_of(client: &Client, machine: MachineId, notify: Notify) {
    let mut actions = match client.app_actions().await {
        Ok(stream) => stream,
        Err(error) => {
            tracing::warn!("app actions unavailable: {error}");
            return;
        }
    };
    while let Some(asked) = actions.next().await {
        notify.send(Notice::OpenAsked(machine.clone(), asked)).await;
    }
}

#[cfg(test)]
mod tests;
