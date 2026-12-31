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

#[derive(Debug, PartialEq, Eq)]
enum PollOutcome {
    Pending,
    Updated(String),
    Failed(Said),
}

/// Decide whether `report` ends the update we just started without comparing
/// host and remote wall clocks (a VM or remote server's clock may lag behind).
/// An unchanged pre-update report is never accepted as the new update's result.
fn poll_outcome(previous: &mut Option<yori_client::UpdateReport>, report: &yori_client::UpdateReport) -> PollOutcome {
    if previous.as_ref() == Some(report) {
        return PollOutcome::Pending;
    }
    *previous = None;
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
    let mut previous = client.last_update().await.map_err(as_sent)?;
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
        match poll_outcome(&mut previous, &report) {
            PollOutcome::Pending => {}
            PollOutcome::Updated(version) => return Ok(version),
            PollOutcome::Failed(why) => return Err(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_client::{UpdateEnd, UpdateReport};

    fn report(started: u64, ended: Option<UpdateEnd>) -> UpdateReport {
        UpdateReport { asked: Some("0.2.5".into()), started, ended }
    }

    #[test]
    fn first_update_accepts_report_even_with_far_behind_remote_clock() {
        let mut prev = None;
        let skewed_remote = report(1_000, Some(UpdateEnd::Failed { why: "trial install".into() }));
        assert!(matches!(poll_outcome(&mut prev, &skewed_remote), PollOutcome::Failed(_)));

        let mut prev = None;
        let skewed_ok = report(1_000, Some(UpdateEnd::Updated { version: "0.2.5+abc".into() }));
        assert_eq!(poll_outcome(&mut prev, &skewed_ok), PollOutcome::Updated("0.2.5+abc".into()));
    }

    #[test]
    fn never_accepts_unchanged_previous_report_and_accepts_fresh_report() {
        let old = report(1_000, Some(UpdateEnd::Updated { version: "0.2.4+old".into() }));
        let mut prev = Some(old.clone());
        assert_eq!(poll_outcome(&mut prev, &old), PollOutcome::Pending);
        assert_eq!(poll_outcome(&mut prev, &old), PollOutcome::Pending);

        let running = report(1_001, None);
        assert_eq!(poll_outcome(&mut prev, &running), PollOutcome::Pending);
        assert!(prev.is_none());

        let fresh = report(1_001, Some(UpdateEnd::Updated { version: "0.2.6+def".into() }));
        assert_eq!(poll_outcome(&mut prev, &fresh), PollOutcome::Updated("0.2.6+def".into()));
    }

    #[test]
    fn accepts_immediate_fresh_result_with_skewed_clock() {
        let old = report(900, Some(UpdateEnd::Failed { why: "old".into() }));
        let mut prev = Some(old);
        let fresh = report(905, Some(UpdateEnd::Updated { version: "0.2.6+def".into() }));
        assert_eq!(poll_outcome(&mut prev, &fresh), PollOutcome::Updated("0.2.6+def".into()));
    }
}
