//! What a machine that can't be reached says: when it was last
//! seen, offline when its daemon dies, and never offline across a restart.

use super::machine_settings::card;
use crate::prelude::*;

/// S-107: a machine reached before everything restarted says when: its row, its card and `yori machines`.
// Alice's app reaches build; Bob's `yori
// machines --json` lists it online, reached a moment ago. Her app quits,
// both daemons restart onto new builds, and build's daemon dies. Her app,
// opened again, has never reached build in this run, yet its row and its
// card in Settings say "offline · seen just now" from what the laptop's
// daemon kept; `yori machines` says it too, and its `--json` has the age.
#[scenario(id = "S-107", tags = ["app", "cli", "network", "restart"])]
async fn a_machine_reached_before_everything_restarted_says_when(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let bob = w.person("bob").cli().owner_on(&laptop).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    // Reached: the laptop's daemon keeps when, and lists how long ago.
    bob.sees_in_the_machines_list(&build, "online, reached a moment ago", |m| {
        m.is_some_and(|m| m["online"] == true && m["seen_ago_s"].as_u64().is_some_and(|ago| ago < 60))
    })
    .await?;

    alice.quits_app().await?;
    laptop.restarts_onto_a_new_build().await?;
    build.restarts_onto_a_new_build().await?;
    build.daemon_crashes().await?;

    // Opened again: this run never reaches build, and says when it was.
    // Nothing listens there now, and on Linux build's machine says so
    // ("port unreachable"), so the first
    // dial fails as it is made and the row says offline with it. Where
    // the OS doesn't pass that on (macOS), the dial goes unanswered for
    // as long as a handshake may take (`handshake_time` in the timer
    // table) first, which this wait allows for: a step's own would race
    // it.
    alice.opens_app().await?;
    let handshake = yori_proto::timers::get().handshake_time;
    alice.sees_machine(&build, MachineState::Offline).within(handshake + Duration::from_secs(10)).await?;
    alice
        .sees_that("sees build's row say offline · seen just now", |s| {
            machine_in_sidebar(s, "build").is_some_and(|m| seen_lately(&m["meta"]))
        })
        .await?;
    alice.does("settings.machines", &[]).await?;
    alice
        .sees_that("sees build's card in Settings say the same", |s| {
            card(s, "build").is_some_and(|c| seen_lately(&c["meta"]))
        })
        .await?;
    bob.sees_machines_list(&build, "offline · seen").await?;
    bob.sees_in_the_machines_list(&build, "offline, last reached by this home within the hour", |m| {
        m.is_some_and(|m| m["online"] == false && m["seen_ago_s"].as_u64().is_some_and(|ago| ago < 3600))
    })
    .await?;
    Ok(())
}

/// S-108: a connected machine whose daemon dies says offline once the next packet is refused, and online again.
// Alice's app shows build online. Build's
// daemon is killed: the machine is up, and answers what the app next
// sends it (a keepalive at the latest) "port unreachable". On Linux the
// connection ends on that and the redial fails on it, so the row says
// offline before the idle timeout has passed, where it used to say "not
// answering" until then and offline only a handshake's time later. The
// daemon starts again, and the row says online.
#[scenario(id = "S-108", tags = ["app", "network"])]
async fn a_connected_machine_whose_daemon_dies_says_offline(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;

    build.daemon_crashes().await?;
    let timers = yori_proto::timers::get();
    // Where the OS doesn't pass "port unreachable" on (macOS) the timers
    // still decide: the idle timeout, then a handshake's time.
    let within = match cfg!(target_os = "linux") {
        true => timers.idle_timeout,
        false => timers.idle_timeout + timers.handshake_time + Duration::from_secs(10),
    };
    alice.sees_machine(&build, MachineState::Offline).within(within).await?;
    alice
        .sees_that("sees build's row say offline · seen just now", |s| {
            machine_in_sidebar(s, "build").is_some_and(|m| seen_lately(&m["meta"]))
        })
        .await?;

    build.daemon_starts_again().await?;
    alice.sees_machine(&build, MachineState::Direct).within(Duration::from_secs(15)).await?;
    Ok(())
}

/// S-109: a machine whose daemon restarts is never said to be offline in another machine's app while it may still be restarting.
// Issue #186: Alice's app shows build
// online. Build's daemon restarts onto a new build (`yori restart`): it
// closes her connection saying it is restarting, and for a moment nothing
// listens there, so a dial is refused at once (Linux). Her app dials
// again through that, saying "connecting…", and its row doesn't say
// offline for as long as a handshake may take from then (it never does,
// unless the restart itself takes longer); a terminal Bob starts on build
// after the restart is listed in her sidebar, so she is connected to the
// new daemon.
#[scenario(id = "S-109", tags = ["app", "network", "restart"])]
async fn a_machine_whose_daemon_restarts_is_never_said_to_be_offline(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;

    let watch = alice.watches_machine(&build)?;
    build.restarts_onto_a_new_build().await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let after = bob.start(&build, "after", Program::Shell).await?;
    alice.sees_machine(&build, MachineState::Direct).within(Duration::from_secs(15)).await?;
    alice.sees_session_listed(&after).within(Duration::from_secs(15)).await?;
    // Not while a restart may still be under way: a handshake's time from
    // when the daemon said so (the timer table's). A machine loaded
    // enough to take longer over the restart than that says offline then,
    // as the rule has it, and no sooner.
    let window = yori_proto::timers::get().handshake_time;
    watch.never_saw_sooner_than(MachineState::Offline, window).await?;
    Ok(())
}

/// The machine row called `name` in the sidebar, as `state` says it.
fn machine_in_sidebar<'a>(s: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    s["sidebar"]["machines"].as_array()?.iter().find(|m| m["name"] == name)
}

/// What a machine row or card says of one this home last reached a
/// moment ago: "offline · seen just now", or minutes on a slow run; never
/// "offline" alone, which would mean no time was kept.
fn seen_lately(meta: &serde_json::Value) -> bool {
    meta.as_str().is_some_and(|m| {
        m == "offline · seen just now" || (m.starts_with("offline · seen ") && m.ends_with(" min ago"))
    })
}
