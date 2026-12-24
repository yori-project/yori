//! What this machine's daemon tells by itself, as the client thread
//! carries it: the latest release it noticed, told to the
//! model as the daemon tells it (once it is reached, and again whenever it
//! changes: the daemon checks for releases, nothing is asked or timed for
//! that here), and its home relay and whether it goes direct; and an update
//! asked of a machine's daemon, followed until it has ended.

use super::answers::as_sent;
use super::{Notice, Notify};
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use std::sync::Arc;
use yori_client::Client;

/// Say what `client`'s daemon tells of the latest release, now and each
/// time it changes, until the client has shut down.
pub(super) async fn latest_release_of(client: Arc<Client>, notify: Notify) {
    let mut latest = client.latest_release();
    let mut told = latest.now();
    loop {
        notify.send(Notice::LatestRelease(told)).await;
        match latest.next().await {
            Some(next) => told = next,
            None => return,
        }
    }
}

/// Say this machine's home relay, as its daemon told `client` before
/// answering anything, and whether this machine goes
/// direct, now and each time its daemon says otherwise, until the client
/// has shut down. Nothing is asked or timed for either here.
pub(super) async fn this_machine_s_relay(client: Arc<Client>, notify: Notify) {
    // As a person reads it; one whose address doesn't read is named as
    // nothing, never guessed.
    let relay = client.home_relay().and_then(|told| match told {
        Ok(home) => yori_client::read_key_address(&home.address).ok().map(Ok),
        Err(why) => Some(Err(why)),
    });
    notify.send(Notice::ThisRelay(relay)).await;
    let mut direct_paths = client.direct_paths();
    let mut told = direct_paths.now();
    loop {
        notify.send(Notice::DirectPaths(told)).await;
        match direct_paths.next().await {
            Some(next) => told = next,
            None => return,
        }
    }
}

/// The longest an update asked of a daemon is followed.
const UPDATE_WAIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// Ask `client`'s daemon to update its machine to `version`, then ask how
/// it went every 2 s (through the restart it makes, which its client rides
/// out) until it has ended: the version it runs then, or why not.
pub(super) async fn follow_update(client: &Client, version: Option<String>) -> Result<String, Said> {
    let asked = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    client.update(version).await.map_err(as_sent)?;
    let deadline = tokio::time::Instant::now() + UPDATE_WAIT;
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        if tokio::time::Instant::now() > deadline {
            let minutes = Theirs::number(UPDATE_WAIT.as_secs() / 60);
            return Err(refusals::update_unheard(minutes, Theirs::path("update.log")).into());
        }
        // Gone while it restarts: asked again once it's back.
        let Ok(Some(report)) = client.last_update().await else { continue };
        if report.started + 60 < asked {
            continue;
        }
        match report.ended {
            None => {}
            Some(yori_client::UpdateEnd::Updated { version }) => return Ok(version),
            Some(yori_client::UpdateEnd::Failed { why }) => return Err(as_sent(why)),
        }
    }
}
