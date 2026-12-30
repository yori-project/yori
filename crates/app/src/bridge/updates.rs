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

/// How long an identical pre-update `last_update()` record is skipped in case
/// a daemon replaces `update.json` asynchronously after accepting `Update`.
const STALE_GRACE: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
enum PollOutcome {
    Pending,
    Updated(String),
    Failed(Said),
}

/// Decide whether `report` ends the update we just started without comparing
/// host and remote wall clocks (a VM or remote server's clock may lag behind).
fn poll_outcome(
    previous: Option<&yori_client::UpdateReport>,
    report: &yori_client::UpdateReport,
    elapsed: std::time::Duration,
) -> PollOutcome {
    if elapsed < STALE_GRACE && previous == Some(report) {
        return PollOutcome::Pending;
    }
    match &report.ended {
        None => PollOutcome::Pending,
        Some(yori_client::UpdateEnd::Updated { version }) => PollOutcome::Updated(version.clone()),
        Some(yori_client::UpdateEnd::Failed { why }) => PollOutcome::Failed(as_sent(why.clone())),
    }
}

/// Ask `client`'s daemon to update its machine to `version`, then ask how
/// it went every 2 s (through the restart it makes, which its client rides
/// out) until it has ended: the version it runs then, or why not.
pub(super) async fn follow_update(client: &Client, version: Option<String>) -> Result<String, Said> {
    let previous = client.last_update().await.ok().flatten();
    client.update(version).await.map_err(as_sent)?;
    let started = tokio::time::Instant::now();
    let deadline = started + UPDATE_WAIT;
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        if tokio::time::Instant::now() > deadline {
            let minutes = Theirs::number(UPDATE_WAIT.as_secs() / 60);
            return Err(refusals::update_unheard(minutes, Theirs::path("update.log")).into());
        }
        // Gone while it restarts: asked again once it's back.
        let Ok(Some(report)) = client.last_update().await else { continue };
        match poll_outcome(previous.as_ref(), &report, started.elapsed()) {
            PollOutcome::Pending => {}
            PollOutcome::Updated(version) => return Ok(version),
            PollOutcome::Failed(why) => return Err(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use yori_client::{UpdateEnd, UpdateReport};

    fn report(started: u64, ended: Option<UpdateEnd>) -> UpdateReport {
        UpdateReport { asked: Some("0.2.5".into()), started, ended }
    }

    #[test]
    fn first_update_accepts_report_even_with_far_behind_remote_clock() {
        let skewed_remote = report(1_000, Some(UpdateEnd::Failed { why: "trial install".into() }));
        assert!(matches!(poll_outcome(None, &skewed_remote, Duration::from_secs(2)), PollOutcome::Failed(_)));

        let skewed_ok = report(1_000, Some(UpdateEnd::Updated { version: "0.2.5+abc".into() }));
        assert_eq!(poll_outcome(None, &skewed_ok, Duration::from_secs(2)), PollOutcome::Updated("0.2.5+abc".into()));
    }

    #[test]
    fn skips_identical_previous_report_briefly_then_accepts_new_or_after_grace() {
        let prev = report(1_000, Some(UpdateEnd::Failed { why: "old".into() }));
        assert_eq!(poll_outcome(Some(&prev), &prev, Duration::from_secs(2)), PollOutcome::Pending);
        assert!(matches!(poll_outcome(Some(&prev), &prev, STALE_GRACE), PollOutcome::Failed(_)));

        let fresh = report(1_005, Some(UpdateEnd::Updated { version: "0.2.6+def".into() }));
        assert_eq!(poll_outcome(Some(&prev), &fresh, Duration::from_secs(2)), PollOutcome::Updated("0.2.6+def".into()));
    }

    #[test]
    fn in_progress_report_stays_pending() {
        let running = report(1_000, None);
        assert_eq!(poll_outcome(None, &running, Duration::from_secs(30)), PollOutcome::Pending);
    }
}
