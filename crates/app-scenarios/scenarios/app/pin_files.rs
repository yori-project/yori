//! A pin's click shows its files.

use crate::prelude::*;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// S-149: a pin's click shows its files under it and a second hides them, a pin outside home too; a missing pin says why, from the daemon; a pin on a stopped machine says so; a pin is found in Jump anywhere.
// On build, ci under home (with a session in it from its quick action)
// and out beside home. Clicking ci shows its files under it, a file opens
// a viewer, a second click hides them; out lists the same, by `pin.files`
// and from Jump anywhere. ci removed: its click says the daemon's words
// and marks it missing; made again, it lists and the mark goes. Build's
// daemon stopped: a closed pin isn't opened, an open one keeps its rows;
// started again, what changed meanwhile shows. This machine's daemon
// restarted: the same. Quit and opened again: every pin closed.
#[scenario(id = "S-149", tags = ["app", "network", "restart"])]
async fn a_pins_click_shows_its_files(w: &mut World) -> Result<()> {
    let Cast { laptop, build, bob, lee, alice } = cast(w).await?;
    // Beside build's home (its `HOME`), not under it.
    let out = build.home().with_file_name("out").display().to_string();
    pins_ci_and_out(&alice, &build, &out).await?;
    shows_and_hides_ci(&alice).await?;
    shows_out_by_command(&alice, &out).await?;
    finds_out_in_jump_anywhere(&alice, &out).await?;
    ci_missing_then_back(&alice, &bob, &build).await?;
    build_stops_and_starts_again(&alice, &bob, &build).await?;
    this_machine_restarts(&alice, &lee, &laptop).await?;
    opened_again_with_every_pin_closed(&alice).await
}

/// Who and where: Alice's app on her laptop, paired with build; Bob on
/// build, Lee on the laptop, each making the folders the pins are of.
struct Cast {
    laptop: Machine,
    build: Machine,
    bob: Person,
    lee: Person,
    alice: Person,
}

/// The machines, the folders and Alice's app, open, build reached.
async fn cast(w: &mut World) -> Result<Cast> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let lee = w.person("lee").owner_on(&laptop).await?;
    makes_the_folders(&bob, &build, &lee, &laptop).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    Ok(Cast { laptop, build, bob, lee, alice })
}

/// ci (with `src` and `a.txt`) under build's home and out (with `o.txt`)
/// beside it; notes under the laptop's home.
async fn makes_the_folders(bob: &Person, build: &Machine, lee: &Person, laptop: &Machine) -> Result<()> {
    let script = "mkdir -p code/ci/src \"$HOME/../out\" && echo hi > code/ci/a.txt && echo o > \"$HOME/../out/o.txt\"";
    runs_shell(bob, build, script).await?;
    runs_shell(lee, laptop, "mkdir -p notes").await
}

/// Run `script` in `machine`'s shell as `person`; it must succeed.
async fn runs_shell(person: &Person, machine: &Machine, script: &str) -> Result<()> {
    let made = person.runs(machine, &["/bin/sh", "-c", script]).await?;
    person.sees_it_exit_with(&made, 0).await?;
    Ok(())
}

/// Pin ci (under home) and out (beside it) on build, and start a terminal
/// in ci from its quick action.
async fn pins_ci_and_out(alice: &Person, build: &Machine, out: &str) -> Result<()> {
    alice.pins(build, "code/ci").await?;
    alice.does("pin.add", &["build", out]).await?;
    // Its quick actions wait for build to keep it.
    alice.sees_that("sees build keep the pin ci", |s| pin(s, "build", "ci").is_some_and(|p| p["kept"] == true)).await?;
    alice.clicks("New terminal in ci on build").await?;
    alice.sees_that("sees a session under ci", ci_has_a_session).await
}

/// How many tabs are open once ci's terminal is: none of what follows
/// adds one but the viewer.
async fn tabs_open(alice: &Person) -> Result<usize> {
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    alice
        .sees_that("sees ci's terminal tab open", move |s| {
            counted.store(tabs(s), Ordering::SeqCst);
            tabs(s) > 0
        })
        .await?;
    Ok(count.load(Ordering::SeqCst))
}

/// The click shows ci's files under it and opens nothing; a file opens a
/// viewer; a second click hides them.
async fn shows_and_hides_ci(alice: &Person) -> Result<()> {
    let tabs_before = tabs_open(alice).await?;
    alice.clicks("Pin ci on build: show its files").await?;
    alice
        .sees_that("sees ci's files under it, by their absolute paths, below the pin", move |s| {
            ci_files_drawn(s) && tabs(s) == tabs_before
        })
        .await?;
    alice.sees_button("Pin ci on build: hide its files").await?;
    alice.clicks("File a.txt on build").await?;
    alice.sees_that("sees a.txt in a viewer by its absolute path", viewer_shows_a_txt).await?;
    alice.clicks("Pin ci on build: hide its files").await?;
    alice
        .sees_that("sees ci's files hidden, no tab opened by it", move |s| ci_closed(s) && tabs(s) == tabs_before + 1)
        .await
}

/// Outside home, by `pin.files`: the same.
async fn shows_out_by_command(alice: &Person, out: &str) -> Result<()> {
    alice.does("pin.files", &["build", out]).await?;
    alice.sees_that("sees out's files", |s| shows(s, "build", "out", "o.txt")).await?;
    alice.does("pin.files", &["build", out]).await
}

/// Jump anywhere lists out first for "out"; its pick shows its files.
async fn finds_out_in_jump_anywhere(alice: &Person, out: &str) -> Result<()> {
    alice.does("jump", &[]).await?;
    for key in ["o", "u", "t"] {
        alice.presses(key).await?;
    }
    alice.sees_that("finds out on build first in Jump anywhere", jump_finds_out_first).await?;
    alice.presses("Enter").await?;
    alice
        .sees_that("sees out's files from the pick", |s| s["jump"].is_null() && shows(s, "build", "out", "o.txt"))
        .await?;
    alice.does("pin.files", &["build", out]).await
}

/// ci removed: its click opens it, saying the daemon's words, and marks
/// it missing. Made again and opened again: listed, the mark gone.
async fn ci_missing_then_back(alice: &Person, bob: &Person, build: &Machine) -> Result<()> {
    runs_shell(bob, build, "rm -rf code/ci").await?;
    alice.clicks("Pin ci on build: show its files").await?;
    alice.sees_that("sees ci missing, its note the daemon's words", ci_missing_saying_why).await?;
    runs_shell(bob, build, "mkdir -p code/ci && echo b > code/ci/back.txt").await?;
    alice.clicks("Pin ci on build: hide its files").await?;
    alice.clicks("Pin ci on build: show its files").await?;
    alice.sees_that("sees ci listed again and no longer missing", ci_back).await
}

/// Build's daemon stops: out, closed, isn't opened; ci keeps its rows.
/// What changed meanwhile shows once build answers again.
async fn build_stops_and_starts_again(alice: &Person, bob: &Person, build: &Machine) -> Result<()> {
    runs_shell(bob, build, "echo l > code/ci/late.txt").await?;
    build.daemon_crashes().await?;
    alice.sees_machine(build, MachineState::Offline).await?;
    alice.clicks("Pin out on build: show its files").await?;
    alice.sees_that("is told build can't be listed, out stays closed, ci keeps its rows", out_refused_ci_kept).await?;
    build.daemon_starts_again().await?;
    alice.sees_machine(build, MachineState::Direct).await?;
    alice.sees_that("sees late.txt under ci", |s| shows(s, "build", "ci", "late.txt")).await
}

/// This machine's daemon restarts with a pin open: read again too.
async fn this_machine_restarts(alice: &Person, lee: &Person, laptop: &Machine) -> Result<()> {
    alice.pins(laptop, "notes").await?;
    alice.clicks("Pin notes on laptop: show its files").await?;
    alice.sees_that("sees notes open", |s| pin(s, "laptop", "notes").is_some_and(|p| p["open"] == true)).await?;
    runs_shell(lee, laptop, "echo n > notes/later.txt").await?;
    laptop.daemon_crashes().await?;
    laptop.daemon_starts_again().await?;
    alice.sees_that("sees later.txt under notes", |s| shows(s, "laptop", "notes", "later.txt")).await
}

/// Quit and opened again: every pin starts closed.
async fn opened_again_with_every_pin_closed(alice: &Person) -> Result<()> {
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_that("sees every pin closed", every_pin_closed).await
}

/// The pin `folder` (its name) of the machine called `machine`, as drawn.
fn pin<'s>(s: &'s Value, machine: &str, folder: &str) -> Option<&'s Value> {
    s["sidebar"]["pins"].as_array()?.iter().find(|p| p["machine_name"] == machine && p["folder"] == folder)
}

/// The rows of `pin`'s tree, as drawn.
fn pin_rows<'s>(s: &'s Value, pin: &Value) -> Vec<&'s Value> {
    let rows = s["sidebar"]["files"].as_array().map(|r| r.iter()).into_iter().flatten();
    rows.filter(|r| r["pin"] == pin["id"]).collect()
}

/// Whether `pin`'s tree draws an entry called `name`.
fn shows(s: &Value, machine: &str, folder: &str, name: &str) -> bool {
    pin(s, machine, folder).is_some_and(|p| pin_rows(s, p).iter().any(|r| r["name"] == name))
}

/// How many tabs are open.
fn tabs(s: &Value) -> usize {
    s["tabs"].as_array().map_or(0, Vec::len)
}

/// ci lists a session in its folder.
fn ci_has_a_session(s: &Value) -> bool {
    pin(s, "build", "ci").is_some_and(|p| p["sessions"].as_array().is_some_and(|u| !u.is_empty()))
}

/// ci is open, its folder `src` by its absolute path and its file `a.txt`
/// among its rows, every drawn row above its sessions' rows.
fn ci_files_drawn(s: &Value) -> bool {
    let Some(ci) = pin(s, "build", "ci") else { return false };
    let Some(sessions_top) = top_of_sessions_under(s, ci) else { return false };
    let rows = pin_rows(s, ci);
    let src = ci["path"].as_str().map(|f| format!("{f}/src"));
    ci["open"] == true
        && rows.iter().any(|r| r["name"] == "src" && r["path"].as_str() == src.as_deref())
        && rows.iter().any(|r| r["name"] == "a.txt" && r["kind"] == "file" && r["rect"].is_object())
        && rows.iter().all(|r| match (r["rect"]["y"].as_f64(), r["rect"]["height"].as_f64()) {
            (Some(y), Some(h)) => y + h <= sessions_top,
            _ => true,
        })
}

/// Where the highest row of the sessions drawn under `pin` starts, if any is.
fn top_of_sessions_under(s: &Value, pin: &Value) -> Option<f64> {
    let sessions = s["sidebar"]["sessions"].as_array()?;
    let under = sessions.iter().filter(|x| x["pins"].as_array().is_some_and(|p| p.contains(&pin["id"])));
    let rects = under.flat_map(|x| x["terminals"].as_array().into_iter().flatten().map(|t| &t["rect"]));
    rects.filter_map(|r| r["y"].as_f64()).reduce(f64::min)
}

/// The viewer shows ci's `a.txt`, by its absolute path.
fn viewer_shows_a_txt(s: &Value) -> bool {
    s["viewer"]["path"].as_str().is_some_and(|p| p.starts_with('/') && p.ends_with("/code/ci/a.txt"))
}

/// ci is closed and draws no rows.
fn ci_closed(s: &Value) -> bool {
    pin(s, "build", "ci").is_some_and(|p| p["open"] == false && pin_rows(s, p).is_empty())
}

/// Jump anywhere's first item is the pin out on build, by its absolute
/// folder.
fn jump_finds_out_first(s: &Value) -> bool {
    let first = s["jump"]["items"].as_array().and_then(|i| i.first());
    first.is_some_and(|i| {
        i["kind"] == "pin"
            && i["title"] == "out · build"
            && i["detail"].as_str().is_some_and(|d| d.starts_with("pin · /"))
    })
}

/// ci is marked missing and its note row has the daemon's words.
fn ci_missing_saying_why(s: &Value) -> bool {
    let says_why = |r: &&Value| r["kind"] == "note" && r["note"].as_str().is_some_and(|n| n.contains("nothing at"));
    pin(s, "build", "ci").is_some_and(|p| p["missing"] == true && pin_rows(s, p).iter().any(says_why))
}

/// ci lists again and is no longer missing.
fn ci_back(s: &Value) -> bool {
    shows(s, "build", "ci", "back.txt") && pin(s, "build", "ci").is_some_and(|p| p["missing"] == false)
}

/// The window says why build can't be listed, out stays closed and ci
/// keeps its rows.
fn out_refused_ci_kept(s: &Value) -> bool {
    s["message"].as_str().is_some_and(|m| m.contains("build"))
        && pin(s, "build", "out").is_some_and(|p| p["open"] == false)
        && shows(s, "build", "ci", "back.txt")
}

/// Every pin (ci, out and notes) is closed.
fn every_pin_closed(s: &Value) -> bool {
    s["sidebar"]["pins"].as_array().is_some_and(|p| p.len() >= 3 && p.iter().all(|p| p["open"] == false))
}
