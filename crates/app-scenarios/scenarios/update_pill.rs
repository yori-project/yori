//! The app's update pill: a release noticed by this
//! machine's daemon shows beside the settings gear, one click updates
//! this machine and then every server, and the pill offers to reopen
//! the app once every machine has been tried.

use crate::prelude::*;

/// How long an update may take: a build is big to fetch, check and hand
/// over to (as `Machine::finishes_updating`).
const UPDATE_TIME: Duration = Duration::from_secs(120);

/// S-120: The update pill shows a newer release (a dot in the rail), one click updates this machine and a server saying how far it is, then the app reopens by itself; a server that can't be reached is counted as not updated, and a machine behind with no newer release shows "Update".
// Alice's app is on her laptop, which owns two
// servers, studio and build. Every machine runs the latest release's own
// yori, stamped as the release before it, and looks for releases at the
// run's release host, which serves that latest release as the runner
// fetched it: real builds, checked with the key built
// into them. Nothing is out: no pill. The host publishes the release: the
// pill says "Update <version>", and that a click updates this machine,
// then studio and build; with the sidebar collapsed, the rail's gear has
// the dot. Build's daemon dies, so a click can't update it: the pill
// names studio alone. She clicks: the pill says how far it is and can't
// be clicked; the laptop's daemon installs the release and restarts in
// place, then studio's does. Once both have ended the app asks to reopen
// by itself (counted: a harness build starts nothing and stays open), and
// the pill says "Reopen Yori", with "1 not updated" beside it, whose
// click shows Settings → App saying why build wasn't. A click on "Reopen
// Yori" is counted too. She reopens the app herself, and build comes
// back, still on the older release and reached again: with no newer
// release than her laptop runs, the pill says "Update".
#[scenario(id = "S-120", tags = ["app", "update", "restart", "network"])]
async fn the_update_pill_updates_every_machine_and_offers_to_reopen(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let build = w.machine("build").await?;
    // Before anyone joins (each restarts its daemon): the laptop checks
    // the run's release host, where studio fetches the release too.
    let host = w.run_release_host()?;
    laptop.sets_check_for_updates(true).await?;
    for machine in [&laptop, &studio, &build] {
        machine.runs_the_latest_release_stamped_older().await?;
    }
    w.pairs(&laptop, &studio).await?;
    w.pairs(&laptop, &build).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.does("settings.machines", &[]).await?;
    alice.sees_no_update_pill(&[&studio, &build]).await?;

    let out = host.publishes_the_latest_release().await?;
    let words = format!("Update {out}");
    let within = yori_proto::timers::get().release_check + CHECK_TIMEOUT;
    alice.sees_the_update_pill_offer(&words, Some(&out), &[&studio, &build]).within(within).await?;
    alice.does("sidebar.toggle", &[]).await?;
    alice.sees_the_update_dot_on_the_rail().await?;
    alice.does("sidebar.toggle", &[]).await?;

    build.daemon_crashes().await?;
    alice.sees_the_update_pill_offer(&words, Some(&out), &[&studio]).within(time_to_say_offline()).await?;
    alice.clicks_the_update_pill().await?;
    alice.sees_the_update_pill_updating(2).await?;
    laptop.is_updated_and_reached_again(&out).await?;
    studio.is_updated_and_reached_again(&out).await?;
    alice.sees_the_update_pill_say("reopen", "Reopen Yori").within(UPDATE_TIME).await?;
    alice.sees_reopens_counted(1).await?;
    alice.sees_machines_not_updated_beside_the_pill(1).await?;
    alice
        .sees_that("sees the laptop and studio run the release, in their cards", {
            let out = out.clone();
            move |s| runs_release(&s["settings"]["machines"]["this"], &out) && card_runs_release(s, "studio", &out)
        })
        .within(UPDATE_TIME)
        .await?;
    alice.clicks_not_updated_beside_the_pill().await?;
    alice.sees_settings_say_why_it_was_not_updated(1, &build).await?;
    alice.clicks_the_update_pill().await?;
    alice.sees_reopens_counted(2).await?;

    // Reopened by hand, as a shipped build does by itself. Build
    // is back, on the older release the laptop ran before.
    alice.quits_app().await?;
    build.daemon_starts_again().await?;
    let again = alice;
    again.opens_app().await?;
    again.sees_machine(&build, MachineState::Direct).await?;
    again.sees_the_update_pill_offer("Update", None, &[&studio, &build]).await?;
    Ok(())
}

/// How long the app may take to say a machine whose daemon died is
/// offline (as S-108): where the OS doesn't pass "port unreachable" on
/// (macOS), the idle timeout, then a handshake's time.
fn time_to_say_offline() -> Duration {
    let timers = yori_proto::timers::get();
    match cfg!(target_os = "linux") {
        true => timers.idle_timeout,
        false => timers.idle_timeout + timers.handshake_time + Duration::from_secs(10),
    }
}

/// Whether a machine's part of `settings.machines` says it runs `release`.
fn runs_release(machine: &serde_json::Value, release: &str) -> bool {
    machine["version"]["runs"].as_str().is_some_and(|runs| runs.split('+').next() == Some(release))
}

/// Whether the card of the machine called `name` says it runs `release`.
fn card_runs_release(s: &serde_json::Value, name: &str, release: &str) -> bool {
    let cards = s["settings"]["machines"]["cards"].as_array();
    cards.is_some_and(|cards| cards.iter().any(|c| c["name"] == name && runs_release(c, release)))
}
