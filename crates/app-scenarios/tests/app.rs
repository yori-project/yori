//! App people: someone using the real app through
//! its automation socket, on the run's own display server, among the
//! run's machines and its network. These prove the actor works on its
//! own, as they did before any story S-050…S-059 could run (each waited
//! for a later task of part 2):
//!
//! - an app person at studio opens, from the sidebar, a session someone
//!   started on studio from the laptop's command line, through the run's
//!   link only; each sees what the other types, across the link; the app
//!   takes control, splits, and quits cleanly;
//! - a run that fails keeps the app person's `shot.png`, last `state` and
//!   log in its report;
//! - one person's apps on two devices are two apps, each driven on its own;
//! - an app whose machine's daemon is gone can't start one of its own;
//! - the stories' machines: git never reads the host's settings, and a
//!   machine `without("git")` has none.
//!
//! And the sidebar's part of the stories, written while every story
//! also waited for another task: an app person on the
//! laptop sees every machine with its state, opens a session on another
//! across the link and stars a machine, where ⌘N then starts a session;
//! and sees a session shared with them, watches it, and sees it go when
//! their access is removed.
//!
//! A killed run leaves no app or display server behind: `tests/watchdog.rs`.
//!
//! On Linux these run in `cargo test` (so `just check`), on the run's own
//! Xvfb. On the Mac an app's window opens on the logged-in display, so they
//! run only with `YORI_TEST_APP_WINDOWS=1` (`just app-actor`), and say they
//! were skipped otherwise.

use crate::run_with;
use std::path::{Path, PathBuf};
use std::time::Duration;
use yori_app_scenarios::prelude::*;
use yori_scenario::{Program, RunOptions, Scenario, ScenarioFuture, World};

/// Whether app windows may open here: always on Linux (the run's own
/// Xvfb); on the Mac only when asked, since they open on your display.
pub(crate) fn app_windows() -> bool {
    if cfg!(target_os = "macos") && std::env::var_os("YORI_TEST_APP_WINDOWS").is_none_or(|v| v != "1") {
        eprintln!("skipped: on the Mac app windows open on your display; set YORI_TEST_APP_WINDOWS=1 (just app-actor)");
        return false;
    }
    true
}

pub(crate) fn report_root(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("yori-app-tests-{}-{name}", std::process::id()))
}

/// Longer than a scenario's 60 s: starting the display server, daemons and
/// apps on a loaded machine may take most of that alone.
pub(crate) fn options(root: &Path) -> RunOptions {
    RunOptions { timeout: Duration::from_secs(180), report_root: Some(root.to_path_buf()), before_cleanup: None }
}

fn across_the_link(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let studio = w.machine("studio").await?;
        // As a pairing leaves them (`w.pairs`): studio lets
        // the laptop in, and the laptop dials studio through the run's
        // link only.
        w.pairs(&laptop, &studio).await?;
        let link = w.net().between(&laptop, &studio)?;
        let alice = w.person("alice").cli().owner_on(&laptop).await?;
        let t = alice.starts_on(&studio, Program::Shell).await?;
        alice.drives(&t).await?;
        alice.types(&t, "echo from-the-laptop-$((40+2))\r").await?;
        alice.sees(&t, "from-the-laptop-42").await?;

        // Carol opens Yori at studio: its sidebar lists the session Alice
        // started there from the laptop, and opening it shows what Alice
        // typed, which crossed the link.
        let carol = w.person("carol").on(&studio).app().await?;
        carol.opens_app().await?;
        carol.sees_session_listed(&t).await?;
        carol.opens_session(&t).await?;
        carol.sees(&t, "from-the-laptop-42").await?;
        // Studio's own app and the laptop, its device, are its owners: one
        // person, so her pane drives with Alice's window (D26).
        carol.drives(&t).await?;

        // Taking is nothing to do then; what she types reaches the shell,
        // and Alice sees it at the laptop, across the link.
        carol.takes(&t).await?;
        carol.drives(&t).await?;
        carol.types(&t, "echo from-the-app-$((6*7))\r").await?;
        carol.sees(&t, "from-the-app-42").await?;
        alice.sees(&t, "from-the-app-42").await?;
        alice.drives(&t).await?;

        // A split runs a second terminal in the same session.
        let second = carol.splits(&t).await?;
        carol.sees_panes(2).await?;
        carol.types(&second, "echo in-the-split-$((2+3))\r").await?;
        carol.sees(&second, "in-the-split-5").await?;

        // The traffic went through the link, and the app closes cleanly.
        anyhow::ensure!(link.counts(&laptop)?.delivered > 0, "nothing the laptop sent crossed the link");
        carol.quits_app().await?;
        Ok(())
    })
}

static ACROSS_THE_LINK: Scenario = Scenario {
    id: "S-979",
    name: "across_the_link",
    tags: &["app"],
    story: "an app person opens a session started across the run's link",
    run: across_the_link,
};

#[test]
fn an_app_person_opens_a_session_started_from_another_machine_and_both_see_each_others_typing() {
    if !app_windows() {
        return;
    }
    let root = report_root("across");
    let o = run_with(&ACROSS_THE_LINK, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
    let carol = o.transcript.people.iter().find(|p| p.name == "carol").expect("carol is in the transcript");
    assert_eq!(carol.client, yori_scenario::ClientKind::App);
    assert!(o.story.contains("carol (owner on studio, in the app)"), "{}", o.story);
    assert!(o.story.contains("carol opens Yori on studio"), "{}", o.story);
}

fn never_told(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let carol = w.person("carol").on(&laptop).app().await?;
        carol.opens_app().await?;
        carol.sees_message("something it never says").within(Duration::from_millis(300)).await?;
        Ok(())
    })
}

static NEVER_TOLD: Scenario = Scenario {
    id: "S-978",
    name: "never_told",
    tags: &["app"],
    story: "an app person waits for what the app never says",
    run: never_told,
};

#[test]
fn a_failed_run_keeps_the_app_persons_shot_and_last_state() {
    if !app_windows() {
        return;
    }
    let root = report_root("failed");
    let o = run_with(&NEVER_TOLD, options(&root));
    assert!(!o.passed);
    let failure = o.failure.clone().unwrap_or_default();
    assert!(failure.contains("expected: carol is told \"something it never says\""), "{failure}");
    assert!(failure.contains("the app showed:"), "what the app showed is in the message: {failure}");
    let dir = o.report_dir.clone().expect("the failure has a report");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("report.json")).unwrap()).unwrap();
    let carol = &report["people"][0];
    assert_eq!(carol["client"], "app", "{report:#}");
    let shot = dir.join(carol["shot"].as_str().unwrap_or_else(|| panic!("no shot in {report:#}")));
    let png = std::fs::read(&shot).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{} isn't a PNG", shot.display());
    let state = dir.join(carol["state"].as_str().unwrap_or_else(|| panic!("no state in {report:#}")));
    let state: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(state).unwrap()).unwrap();
    assert_eq!(state["daemon"]["state"], "connected", "{state:#}");
    assert!(carol["app_log"].is_string(), "{report:#}");
    let _ = std::fs::remove_dir_all(&root);
}

fn two_devices(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let desktop = w.machine("desktop").await?;
        let bob = w.person("bob").owner_on(&laptop).await?;
        let on_laptop = bob.start(&laptop, "here", Program::Shell).await?;
        let dana = w.person("dana").owner_on(&desktop).await?;
        let on_desktop = dana.start(&desktop, "there", Program::Shell).await?;

        // Alice opens Yori on both of her devices: two apps, each its own.
        let laptop_app = w.person("alice").on(&laptop).app().await?;
        let desktop_app = w.person("alice").on(&desktop).app().await?;
        laptop_app.opens_app().await?;
        desktop_app.opens_app().await?;
        anyhow::ensure!(laptop_app.app_pid() != desktop_app.app_pid(), "both are one app");
        laptop_app.sees_session_listed(&on_laptop).await?;
        desktop_app.sees_session_listed(&on_desktop).await?;

        // Each step goes to its own app: what she types on each device
        // reaches that device's terminal.
        laptop_app.opens_session(&on_laptop).await?;
        desktop_app.opens_session(&on_desktop).await?;
        laptop_app.takes(&on_laptop).await?;
        desktop_app.takes(&on_desktop).await?;
        // Each app passes keys on only once it hears she drives.
        laptop_app.drives(&on_laptop).await?;
        desktop_app.drives(&on_desktop).await?;
        laptop_app.types(&on_laptop, "echo on-the-laptop-$((1+1))\r").await?;
        desktop_app.types(&on_desktop, "echo on-the-desktop-$((2+2))\r").await?;
        bob.attach(&on_laptop).await?;
        bob.sees(&on_laptop, "on-the-laptop-2").await?;
        dana.attach(&on_desktop).await?;
        dana.sees(&on_desktop, "on-the-desktop-4").await?;
        laptop_app.quits_app().await?;
        // The other is still open, and still hers.
        desktop_app.types(&on_desktop, "echo still-there-$((3+3))\r").await?;
        dana.sees(&on_desktop, "still-there-6").await?;
        desktop_app.quits_app().await?;
        Ok(())
    })
}

static TWO_DEVICES: Scenario = Scenario {
    id: "S-977",
    name: "two_devices",
    tags: &["app"],
    story: "one person's apps on two devices are two apps",
    run: two_devices,
};

#[test]
fn one_persons_apps_on_two_devices_are_driven_each_on_its_own() {
    if !app_windows() {
        return;
    }
    let root = report_root("devices");
    let o = run_with(&TWO_DEVICES, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn no_daemon_of_its_own(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let carol = w.person("carol").on(&laptop).app().await?;
        carol.opens_app().await?;
        // The laptop's daemon dies. The app tries to start one, with the
        // `yori` it was given, which refuses (and says so beside itself).
        laptop.daemon_crashes().await?;
        let asked = w.root().join("app_carol_laptop/yori.asked");
        let started = std::time::Instant::now();
        while !asked.is_file() {
            anyhow::ensure!(started.elapsed() < Duration::from_secs(60), "the app never tried to start a daemon");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        carol.sees_that("still has its window", |s| s["window"].is_object()).await?;
        let socket = laptop.home().join("daemon.sock");
        anyhow::ensure!(
            std::os::unix::net::UnixStream::connect(&socket).is_err(),
            "a daemon answers at {} that the harness didn't start",
            socket.display()
        );
        Ok(())
    })
}

static NO_DAEMON: Scenario = Scenario {
    id: "S-976",
    name: "no_daemon_of_its_own",
    tags: &["app"],
    story: "an app can't start a daemon of its own",
    run: no_daemon_of_its_own,
};

#[test]
fn an_app_whose_daemon_is_gone_starts_none_of_its_own() {
    if !app_windows() {
        return;
    }
    let root = report_root("nodaemon");
    let o = run_with(&NO_DAEMON, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn stories_machines(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let lab = w.machine("lab").without("git").await?;
        let bob = w.person("bob").owner_on(&lab).await?;
        // Commands and terminals get the machine's environment: git's
        // host settings are empty files, and lab has no git.
        let run = bob
            .runs(
                &lab,
                &[
                    "/bin/sh",
                    "-c",
                    "echo cfg=$GIT_CONFIG_GLOBAL:$GIT_CONFIG_SYSTEM; command -v git || echo no-git-here",
                ],
            )
            .await?;
        bob.was_shown(&run, "cfg=/dev/null:/dev/null").await?;
        bob.was_shown(&run, "no-git-here").await?;
        let t = bob.start(&lab, "plain", Program::Shell).await?;
        bob.attach(&t).await?;
        bob.types(&t, "echo $GIT_CONFIG_GLOBAL; command -v git || echo none-$((1+1))\r").await?;
        bob.sees(&t, "none-2").await?;
        bob.sees(&t, "/dev/null").await?;
        Ok(())
    })
}

static STORIES_MACHINES: Scenario = Scenario {
    id: "S-975",
    name: "stories_machines",
    tags: &["protocol"],
    story: "the stories' machines keep git's host settings out, and one may have no git",
    run: stories_machines,
};

#[test]
fn the_stories_machines_keep_gits_settings_out_and_one_may_have_no_git() {
    let root = report_root("git");
    let o = run_with(&STORIES_MACHINES, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn every_machine(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_app_scenarios::MachineState;
        let laptop = w.machine("laptop").await?;
        let studio = w.machine("studio").await?;
        let build = w.machine("build").await?;
        w.pairs(&laptop, &studio).await?;
        w.pairs(&laptop, &build).await?;
        // Bob, at studio's command line, has started a session there.
        let bob = w.person("bob").cli().owner_on(&studio).await?;
        let t = bob.start(&studio, "api", Program::Shell).await?;

        // Alice opens Yori on her laptop: every machine, each direct, and
        // studio's session under studio, which she opens across the link.
        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&laptop, MachineState::Local).await?;
        alice.sees_machine(&studio, MachineState::Direct).await?;
        alice.sees_machine(&build, MachineState::Direct).await?;
        alice.sees_session_listed(&t).await?;
        alice.opens_session(&t).await?;
        bob.types(&t, "echo from-bob-$((40+2))\r").await?;
        alice.sees(&t, "from-bob-42").await?;
        alice.takes(&t).await?;
        // Her app passes keys on only once it hears she drives.
        alice.drives(&t).await?;
        alice.types(&t, "echo from-alice-$((6*7+1))\r").await?;
        bob.sees(&t, "from-alice-43").await?;

        // She stars build: a new session (⌘N) starts there.
        alice.stars(&build).await?;
        alice
            .sees_that("sees build starred", |s| {
                s["sidebar"]["machines"].as_array().is_some_and(|m| {
                    m.iter().any(|m| m["name"] == "build" && m["starred"] == true)
                        && m.iter().filter(|m| m["starred"] == true).count() == 1
                })
            })
            .await?;
        alice.does("session.new", &[]).await?;
        alice
            .sees_that("sees a session on build, open in a pane", |s| {
                let Some(id) = s["sidebar"]["machines"]
                    .as_array()
                    .and_then(|m| m.iter().find(|m| m["name"] == "build"))
                    .map(|m| m["id"].clone())
                else {
                    return false;
                };
                s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["machine"] == id))
                    && s["panes"].as_array().is_some_and(|p| {
                        p.iter().any(|p| p["machine"] == id && p["focused"] == true && p["state"] == "running")
                    })
            })
            .await?;
        alice.quits_app().await?;
        Ok(())
    })
}

static EVERY_MACHINE: Scenario = Scenario {
    id: "S-974",
    name: "every_machine",
    tags: &["app"],
    story: "an app person sees every machine, opens a session on another, and stars one",
    run: every_machine,
};

/// The app lists every machine its home
/// dials, with its state, and their sessions; opens one across the link;
/// the star sets where ⌘N starts. (S-050 tells the whole story, with
/// Connect a machine.)
#[test]
fn an_app_person_sees_every_machine_opens_a_session_on_another_and_stars_one() {
    if !app_windows() {
        return;
    }
    let root = report_root("every");
    let o = run_with(&EVERY_MACHINE, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn shared(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_scenario::prelude::Role;
        let laptop = w.machine("laptop").await?;
        let kai_box = w.machine("kai-box").await?;
        let kai = w.person("kai").owner_on(&kai_box).await?;
        let t = kai.start(&kai_box, "pair", Program::Shell).await?;
        kai.attach(&t).await?;
        let invite = kai.invites(&t, Role::Viewer).await?;
        let at_the_cli = w.person("alice").cli().on(&laptop).joins_with(&invite, &t).await?;
        at_the_cli.is_watching(&t).await?;

        // Alice's app: pair under "Shared with you", watch only; she
        // opens it and watches Kai.
        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice
            .sees_that("sees pair under Shared with you, watch only", |s| {
                s["sidebar"]["shared"].as_array().is_some_and(|a| {
                    a.iter().any(|r| {
                        r["name"] == "pair"
                            && r["label"] == "kai-box · pair"
                            // Connected is just its dot.
                            && r["meta"] == "watch only"
                    })
                })
            })
            .await?;
        alice.opens_session(&t).await?;
        kai.types(&t, "echo from-kai-$((40+2))\r").await?;
        alice.sees(&t, "from-kai-42").await?;
        alice.is_watching(&t).await?;

        // Kai removes her, the only one kai-box trusted: before it stops
        // listening it closes her connection saying why, so the row goes
        // and her pane says her access was removed.
        kai.removes_member(&at_the_cli).await?;
        alice.sees_note(&t, "removed").await?;
        alice
            .sees_that("no longer sees pair shared", |s| {
                s["sidebar"]["shared"].as_array().is_some_and(|a| !a.iter().any(|r| r["name"] == "pair"))
            })
            .await?;
        Ok(())
    })
}

static SHARED: Scenario = Scenario {
    id: "S-973",
    name: "shared",
    tags: &["app"],
    story: "an app person sees a session shared with them, watches it, and is removed",
    run: shared,
};

/// A session joined at the command line is under
/// "Shared with you", watch only; opened, it is watched; when access is
/// removed its row goes and its pane says so. (S-054 tells the whole story,
/// with files and git refused.)
#[test]
fn an_app_person_sees_a_session_shared_with_them_watches_it_and_is_removed() {
    if !app_windows() {
        return;
    }
    let root = report_root("shared");
    let o = run_with(&SHARED, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn leaves(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_scenario::prelude::Role;
        let laptop = w.machine("laptop").await?;
        let kai_box = w.machine("kai-box").await?;
        let kai = w.person("kai").owner_on(&kai_box).await?;
        let t = kai.start(&kai_box, "pair", Program::Shell).await?;
        kai.attach(&t).await?;
        let invite = kai.invites(&t, Role::Viewer).await?;
        let at_the_cli = w.person("alice").cli().on(&laptop).joins_with(&invite, &t).await?;
        at_the_cli.is_watching(&t).await?;
        kai.sees_members_trusted(&["alice"]).await?;

        // Alice leaves pair from her app: she gives up her access there
        // (the owner's decision), so
        // kai-box trusts her no more, and her app stops dialing kai-box,
        // which shared nothing else with her.
        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        // Its row shows from the machines this home dials before kai-box is
        // reached; leaving needs kai-box connected (refused, saying why, while
        // it isn't), so she waits until it is.
        alice
            .sees_that("sees pair under Shared with you, kai-box connected", |s| {
                s["sidebar"]["shared"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|r| r["name"] == "pair" && r["meta"] == "watch only"))
            })
            .await?;
        alice.leaves_shared(&t).await?;
        kai.sees_members_trusted(&[]).await?;
        alice
            .sees_that("no longer sees kai-box at all", |s| {
                s["sidebar"]["shared"].as_array().is_some_and(|a| a.is_empty())
                    && s["sidebar"]["machines"].as_array().is_some_and(|m| !m.iter().any(|m| m["name"] == "kai-box"))
            })
            .await?;
        Ok(())
    })
}

static LEAVES: Scenario = Scenario {
    id: "S-972",
    name: "leaves",
    tags: &["app"],
    story: "an app person leaves a session shared with them, giving up their access",
    run: leaves,
};

/// Leaving a shared session
/// from the app gives up the access there, and its machine is forgotten
/// when it shared nothing else.
#[test]
fn an_app_person_leaving_a_shared_session_gives_up_their_access() {
    if !app_windows() {
        return;
    }
    let root = report_root("leaves");
    let o = run_with(&LEAVES, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

/// `cd` to `folder` in a plain shell, reporting it as a shell set up for
/// it does (OSC 7): the daemon lists a terminal's folder from that (or
/// where it started).
pub(crate) fn cd(folder: &str) -> String {
    format!("cd {folder} && printf '\\033]7;file://localhost%s\\007' \"$PWD\"")
}

/// A repository `name` in `owner`'s home on `machine`, made with the git
/// at `git` (the host's, by its path, on a machine without git): on
/// `main`, `notes.txt` four lines over two commits.
async fn a_repository(
    owner: &yori_scenario::prelude::Person,
    machine: &yori_scenario::prelude::Machine,
    name: &str,
    git: &str,
) -> anyhow::Result<()> {
    let script = format!(
        "G={git}; export GIT_AUTHOR_NAME=alice GIT_AUTHOR_EMAIL=alice@example.invalid GIT_COMMITTER_NAME=alice \
         GIT_COMMITTER_EMAIL=alice@example.invalid GIT_AUTHOR_DATE=2026-01-01T00:00:00Z \
         GIT_COMMITTER_DATE=2026-01-01T00:00:00Z && mkdir -p {name} && cd {name} && $G init -q -b main && \
         printf 'one\\ntwo\\nthree\\n' > notes.txt && $G add -A && $G commit -qm first && \
         printf 'four\\n' >> notes.txt && $G commit -qam second && echo made-{name}"
    );
    let run = owner.runs(machine, &["/bin/sh", "-c", &script]).await?;
    owner.sees_it_exit_with(&run, 0).await?;
    Ok(())
}

/// Whether every pane's `dropped` is in the bar's fixed order, and some
/// narrow pane dropped its folder first.
fn dropped_in_order(s: &serde_json::Value) -> bool {
    let order = ["bell", "cropped", "folder", "diff", "members", "ports", "branch", "invite", "zoom", "split"];
    let Some(panes) = s["panes"].as_array() else { return false };
    let mut some = false;
    for p in panes {
        let Some(dropped) = p["bar"]["dropped"].as_array() else { return false };
        let at: Vec<usize> = dropped.iter().filter_map(|d| order.iter().position(|o| d.as_str() == Some(*o))).collect();
        if at.len() != dropped.len() || at.windows(2).any(|w| w[0] >= w[1]) {
            return false;
        }
        some |= dropped.first().and_then(|d| d.as_str()) == Some("folder");
    }
    some
}

fn pane_bar(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        // Studio has no git at all: no branch, no error.
        let studio = w.machine("studio").without("git").await?;
        w.pairs(&laptop, &build).await?;
        w.pairs(&laptop, &studio).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        a_repository(&bob, &build, "api", "git").await?;
        let t = bob.start(&build, "agent", Program::Shell).await?;
        bob.attach(&t).await?;
        // In the repository, three lines added and one taken away.
        let edit = "printf 'a\\nb\\nc\\n' >> notes.txt && tail -n +2 notes.txt > n && mv n notes.txt";
        bob.types(&t, &format!("{} && {edit} && echo edited-$((1+1))\r", cd("\"$HOME/api\""))).await?;
        bob.sees(&t, "edited-2").await?;

        // Alice, at the laptop, opens it: build's git, read on build.
        // Wide enough that the zoomed pane's bar shows every pill, the
        // deep folder too.
        let alice = w.person("alice").on(&laptop).sized(1280, 640).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&build, yori_app_scenarios::MachineState::Direct).await?;
        alice.sees_machine(&studio, yori_app_scenarios::MachineState::Direct).await?;
        alice.opens_session(&t).await?;
        alice.sees_pane_bar(&t, Some("main"), Some((3, 1))).await?;
        alice
            // Bob at build's own socket and her laptop, build's device, are
            // one person (D26): her pane drives with his window, and, nobody
            // else being there, the bar says nothing of driving.
            .sees_that("sees herself drive, the folder api and the terminal icon on its bar", |s| {
                s["panes"].as_array().is_some_and(|p| {
                    p.iter().any(|p| {
                        p["driving"] == true
                            && p["bar"]["driver"].is_null()
                            && p["bar"]["folder"].as_str().is_some_and(|f| f.ends_with("api"))
                            && p["bar"]["icon"]["kind"] == "terminal"
                    })
                })
            })
            .await?;
        // After a file is edited the numbers change: read again once the
        // pane's output is quiet.
        bob.types(&t, "echo more >> notes.txt\r").await?;
        alice.sees_pane_bar(&t, Some("main"), Some((4, 1))).await?;
        // `cd` out of the repository: the branch and diff go.
        bob.types(&t, &format!("{}\r", cd("/"))).await?;
        alice.sees_pane_bar(&t, None, None).await?;

        // On a machine without git, in a repository (made with the host's
        // git, by its path): no branch, no diff, and nothing said.
        let sam = w.person("sam").owner_on(&studio).await?;
        a_repository(&sam, &studio, "site", "/usr/bin/git").await?;
        let plain = sam.start(&studio, "plain", Program::Shell).await?;
        sam.attach(&plain).await?;
        sam.types(&plain, &format!("{} && echo in-site-$((1+1))\r", cd("\"$HOME/site\""))).await?;
        sam.sees(&plain, "in-site-2").await?;
        alice.opens_session(&plain).await?;
        alice
            .sees_that("sees the folder site with no branch or diff on its bar", |s| {
                s["panes"].as_array().is_some_and(|p| {
                    p.iter().any(|p| {
                        p["shown"] == true
                            && p["bar"]["folder"].as_str().is_some_and(|f| f.ends_with("site"))
                            && p["bar"]["branch"].is_null()
                            && p["bar"]["diff"].is_null()
                    })
                })
            })
            .await?;
        alice.sees_that("is told nothing went wrong", |s| s["message"].is_null()).await?;

        // Back on build, in the repository: a split makes narrow panes
        // (the window is 1280 px wide), which drop pieces whole in the bar's
        // fixed order, the folder first, once the title reaches its least share. The folder
        // is deep in the repository, so it crowds the bar even shortened
        // to `~/…`.
        let deep = "\"$HOME/api/services/the-folder-deep-enough-to-crowd-a-narrow-bar\"";
        bob.types(&t, &format!("mkdir -p {deep} && {}\r", cd(deep))).await?;
        alice.opens_session(&t).await?;
        alice.sees_pane_bar(&t, Some("main"), Some((4, 1))).await?;
        alice.splits(&t).await?;
        alice
            .sees_that("sees the narrow panes drop pieces in the bar's fixed order, the folder first", dropped_in_order)
            .await?;

        // Zoom fills the tab with the focused pane, until zoomed again.
        alice.does("pane.zoom", &[]).await?;
        alice
            .sees_that("sees one pane, zoomed, filling the tab", |s| {
                let shown: Vec<&serde_json::Value> = s["panes"]
                    .as_array()
                    .map(|p| p.iter().filter(|p| p["shown"] == true && !p["rect"].is_null()).collect())
                    .unwrap_or_default();
                !s["zoomed"].is_null()
                    && s["zoomed"] == s["focus"]
                    && shown.iter().any(|p| {
                        p["id"] == s["zoomed"]
                            && p["bar"]["zoomed"] == true
                            && p["bar"]["dropped"].as_array().is_some_and(|d| d.is_empty())
                    })
            })
            .await?;
        alice.does("pane.zoom", &[]).await?;
        alice.sees_that("sees the panes side by side again", |s| s["zoomed"].is_null()).await?;
        Ok(())
    })
}

static PANE_BAR: Scenario = Scenario {
    id: "S-971",
    name: "pane_bar",
    tags: &["app"],
    story: "an app person reads another machine's branch and diff on the pane bar",
    run: pane_bar,
};

/// A pane on another
/// machine shows its branch and diff, read on that machine; they change
/// after an edit, go outside a repository, never show on a machine
/// without git, and a narrow pane drops pieces in a fixed order; zoom
/// fills the tab. (S-057 tells the whole story, with the catalog
/// program's mark.)
#[test]
fn an_app_person_reads_another_machines_branch_and_diff_on_the_pane_bar() {
    if !app_windows() {
        return;
    }
    let root = report_root("bar");
    let o = run_with(&PANE_BAR, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn bar_shots(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_app_scenarios::MachineState;
        let dir = PathBuf::from(std::env::var("YORI_SHOTS").map_err(|_| anyhow::anyhow!("set YORI_SHOTS"))?);
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        let studio = w.machine("studio").without("git").await?;
        w.pairs(&laptop, &build).await?;
        w.pairs(&laptop, &studio).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        a_repository(&bob, &build, "api", "git").await?;
        let t = bob.start(&build, "agent", Program::Shell).await?;
        bob.attach(&t).await?;
        let edit = "printf 'a\\nb\\nc\\n' >> notes.txt && tail -n +2 notes.txt > n && mv n notes.txt";
        bob.types(&t, &format!("{} && {edit} && echo edited\r", cd("\"$HOME/api\""))).await?;
        bob.sees(&t, "edited").await?;
        let sam = w.person("sam").owner_on(&studio).await?;
        a_repository(&sam, &studio, "site", "/usr/bin/git").await?;
        let plain = sam.start(&studio, "plain", Program::Shell).await?;
        sam.attach(&plain).await?;
        sam.types(&plain, &format!("{} && echo in-site\r", cd("\"$HOME/site\""))).await?;
        sam.sees(&plain, "in-site").await?;

        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&build, MachineState::Direct).await?;
        alice.sees_machine(&studio, MachineState::Direct).await?;
        // The plain shell's icon, on a machine without git.
        alice.opens_session(&plain).await?;
        alice.sees(&plain, "in-site").await?;
        alice.takes_a_shot(&dir.join("bar-shell-icon.png"), Some(&plain)).await?;
        // The zoomed pane: one bar with everything.
        alice.opens_session(&t).await?;
        alice.sees_pane_bar(&t, Some("main"), Some((3, 1))).await?;
        let mine = alice.splits(&t).await?;
        alice.sees_pane_bar(&mine, Some("main"), Some((3, 1))).await?;
        alice.takes_a_shot(&dir.join("bar-narrow.png"), None).await?;
        alice.takes_a_shot(&dir.join("bar-narrow-watching.png"), Some(&t)).await?;
        alice.takes_a_shot(&dir.join("bar-narrow-driving.png"), Some(&mine)).await?;
        alice.does("pane.zoom", &[]).await?;
        alice.sees_that("sees a pane zoomed", |s| !s["zoomed"].is_null()).await?;
        alice.takes_a_shot(&dir.join("bar-zoomed.png"), None).await?;
        alice.does("pane.zoom", &[]).await?;
        // Build stops answering.
        w.net().between(&laptop, &build)?.partition()?;
        alice.sees_machine(&build, MachineState::NotAnswering).within(Duration::from_secs(30)).await?;
        alice.sees_note(&t, "isn't answering").await?;
        alice.takes_a_shot(&dir.join("bar-not-answering.png"), None).await?;
        alice.takes_a_shot(&dir.join("bar-not-answering-bar.png"), Some(&t)).await?;
        w.net().between(&laptop, &build)?.heal()?;
        Ok(())
    })
}

static BAR_SHOTS: Scenario = Scenario {
    id: "S-970",
    name: "bar_shots",
    tags: &["app"],
    story: "shots of the pane bar's screens with no board, for the owner",
    run: bar_shots,
};

/// The pane bar's screens with no board, as shots in
/// `$YORI_SHOTS` for the owner: a plain shell's icon, narrow panes, the
/// zoomed pane, a machine not answering. Shots are never committed; run
/// by hand: `YORI_SHOTS=<dir> cargo nextest run --run-ignored only -E 'package(yori-app-scenarios) & test(app::bar_shots)'`.
#[test]
#[ignore = "takes shots for the owner, by hand"]
fn bar_shots_for_the_owner() {
    if !app_windows() {
        return;
    }
    let root = report_root("shots");
    let o = run_with(&BAR_SHOTS, RunOptions { timeout: Duration::from_secs(120), ..options(&root) });
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

/// The shipped catalog's agents, in catalog order: each one's id and the
/// command it's detected by. Read from the catalog's data, so no program
/// is named here (D12).
fn shipped_agents() -> Vec<(String, String)> {
    const CATALOG: &str = include_str!("../../app/catalog/catalog.toml");
    let mut agents = Vec::new();
    for entry in CATALOG.split("[[program]]").skip(1) {
        let field = |key: &str| {
            let start = format!("{key} = \"");
            entry.lines().find_map(|l| l.strip_prefix(start.as_str())?.split('"').next().map(String::from))
        };
        if field("kind").as_deref() == Some("agent")
            && let (Some(id), Some(detect)) = (field("id"), field("detect"))
        {
            agents.push((id, detect));
        }
    }
    agents
}

fn catalog_shots(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let dir = PathBuf::from(std::env::var("YORI_SHOTS").map_err(|_| anyhow::anyhow!("set YORI_SHOTS"))?);
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        w.pairs(&laptop, &build).await?;
        // Stand-ins under the first three catalog agents' commands, so the
        // shots show their own marks; nothing runs a real agent.
        let agents = shipped_agents();
        let [(first, first_cmd), (second, second_cmd), (_, third_cmd), ..] = &agents[..] else {
            anyhow::bail!("the shipped catalog has fewer than three agents");
        };
        let bob = w.person("bob").owner_on(&build).await?;
        let copies = format!("for p in {first_cmd} {second_cmd} {third_cmd}; do cp .bin/yori-fake-agent .bin/$p; done");
        let made = bob.runs(&build, &["/bin/sh", "-c", &copies]).await?;
        bob.sees_it_exit_with(&made, 0).await?;
        let review = bob.start(&build, "review", Program::Shell).await?;
        bob.attach(&review).await?;
        bob.types(&review, &format!("{first_cmd}\r")).await?;
        bob.sees(&review, "fake agent ready").await?;
        let fix = bob.start(&build, "fix", Program::Shell).await?;
        bob.attach(&fix).await?;
        bob.types(&fix, &format!("{second_cmd}\r")).await?;
        bob.sees(&fix, "fake agent ready").await?;

        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_session_listed(&review).await?;
        alice.sees_session_listed(&fix).await?;
        alice.opens_session(&review).await?;
        alice.opens_session(&fix).await?;
        let (first, second) = (first.clone(), second.clone());
        alice
            .sees_that("sees both agents' marks", move |s| {
                s["panes"].as_array().is_some_and(|p| {
                    p.iter().any(|p| p["program"] == first.as_str())
                        && p.iter().any(|p| p["program"] == second.as_str())
                })
            })
            .await?;
        alice.takes_a_shot(&dir.join("catalog-marks.png"), None).await?;
        alice.takes_a_shot(&dir.join("catalog-pane-bar-mark.png"), Some(&fix)).await?;
        alice.does("tab.new-menu", &[]).await?;
        alice
            .sees_that("sees the new-tab menu list build's agents", |s| {
                s["new_tab_menu"]["items"].as_array().is_some_and(|i| i.len() == 5)
                    && s["new_tab_menu"]["looking"] == false
            })
            .await?;
        alice.takes_a_shot(&dir.join("catalog-new-tab-menu.png"), None).await?;
        alice.presses("down").await?;
        alice.presses("down").await?;
        alice.takes_a_shot(&dir.join("catalog-new-tab-menu-selected.png"), None).await?;
        alice.presses("escape").await?;
        alice.quits_app().await?;
        Ok(())
    })
}

static CATALOG_SHOTS: Scenario = Scenario {
    id: "S-967",
    name: "catalog_shots",
    tags: &["app"],
    story: "shots of the program marks and the new-tab menu, which have no board, for the owner",
    run: catalog_shots,
};

/// Shots of the program marks and the new-tab menu for the owner,
/// into `$YORI_SHOTS`; never committed. By hand:
/// `YORI_SHOTS=<dir> cargo nextest run --run-ignored only -E 'package(yori-app-scenarios) & test(app::catalog_shots)'`.
#[test]
#[ignore = "takes shots for the owner, by hand"]
fn catalog_shots_for_the_owner() {
    if !app_windows() {
        return;
    }
    let root = report_root("catalog-shots");
    let o = run_with(&CATALOG_SHOTS, RunOptions { timeout: Duration::from_secs(120), ..options(&root) });
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

/// The shots' agents come from the shipped catalog's data: at least three,
/// each with an id and a command.
#[test]
fn the_catalog_shots_read_their_agents_from_the_shipped_catalog() {
    let agents = shipped_agents();
    assert!(agents.len() >= 3, "{agents:?}");
    assert!(agents.iter().all(|(id, cmd)| !id.is_empty() && !cmd.is_empty() && !cmd.contains(' ')), "{agents:?}");
}

/// A machine's installed agents are found through
/// its login shell, offered in the new-tab menu, and the one picked starts
/// in a new tab of the focused pane's session, where its pane bar shows
/// its mark and the agents section lists it.
fn new_tab_menu(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        w.pairs(&laptop, &build).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        let t = bob.start(&build, "work", Program::Shell).await?;
        bob.attach(&t).await?;
        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_session_listed(&t).await?;
        alice.opens_session(&t).await?;
        alice.clicks("New tab").await?;
        alice
            .sees_that("sees build's stand-in agent offered after a terminal", |s| {
                s["new_tab_menu"]["items"] == serde_json::json!(["New terminal tab", "Agent yori-fake-agent"])
            })
            .await?;
        alice.clicks("Agent yori-fake-agent").await?;
        alice
            .sees_that("sees the agent in a new tab of work, with its mark, listed as an agent", |s| {
                let pane =
                    s["panes"].as_array().and_then(|p| p.iter().find(|p| p["program"] == "yori-fake-agent").cloned());
                pane.is_some_and(|p| {
                    p["shown"] == true
                        && p["bar"]["icon"]["kind"] == "mark"
                        && p["rows"].as_array().is_some_and(|r| {
                            r.iter().any(|r| r.as_str().is_some_and(|r| r.contains("fake agent ready")))
                        })
                }) && s["sidebar"]["agents"].as_array().is_some_and(|a| a.len() == 1)
                    && s["panes"].as_array().is_some_and(|all| {
                        let session =
                            all.iter().find(|p| p["program"] == "yori-fake-agent").map(|p| p["session"].clone());
                        all.iter().filter(|p| Some(&p["session"]) == session.as_ref()).count() == 2
                    })
            })
            .await?;
        // Its key opens it again; Escape closes it, starting nothing.
        alice.does("tab.new-menu", &[]).await?;
        alice.sees_that("sees the menu open", |s| s["new_tab_menu"].is_object()).await?;
        alice.presses("escape").await?;
        alice.sees_that("sees the menu close", |s| s["new_tab_menu"].is_null()).await?;
        alice.quits_app().await?;
        Ok(())
    })
}

static NEW_TAB_MENU: Scenario = Scenario {
    id: "S-966",
    name: "new_tab_menu",
    tags: &["app"],
    story: "an app person starts an installed agent on another machine from the new-tab menu",
    run: new_tab_menu,
};

#[test]
fn an_app_person_starts_an_installed_agent_from_the_new_tab_menu() {
    if !app_windows() {
        return;
    }
    let root = report_root("new-tab-menu");
    let o = run_with(&NEW_TAB_MENU, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn history(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let laptop = w.machine("laptop").await?;
        let studio = w.machine("studio").await?;
        w.pairs(&laptop, &studio).await?;
        // Before the app attaches, studio's shell prints far more than a
        // screen: its first lines have scrolled off.
        let bob = w.person("bob").owner_on(&studio).await?;
        let t = bob.start(&studio, "work", Program::Shell).await?;
        bob.attach(&t).await?;
        bob.types(&t, "i=1; while [ $i -le 200 ]; do echo history-$i; i=$((i+1)); done; echo printed-$((100+100))\r")
            .await?;
        bob.sees(&t, "printed-200").await?;

        // Alice opens it on her laptop, across the link: her pane scrolls
        // back to the lines printed before it attached.
        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_session_listed(&t).await?;
        alice.opens_session(&t).await?;
        alice.sees(&t, "printed-200").await?;
        // Its history has come: far more rows than the screen's.
        alice
            .sees_that("has history in a pane", |s| {
                s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["scroll"]["total"].as_u64() > Some(150)))
            })
            .await?;
        alice.scrolls_back(&t, 250).await?;
        // (Not `history-1`: when bob types before the shell's prompt shows,
        // the shell prints it after that prompt, `$ history-1`.)
        alice.sees_scrolled_back(&t, "history-2").await?;
        alice.quits_app().await?;
        Ok(())
    })
}

static HISTORY: Scenario = Scenario {
    id: "S-965",
    name: "history",
    tags: &["app"],
    story: "an app person's pane scrolls back to what was printed before it attached",
    run: history,
};

/// A pane that attaches a terminal of another
/// machine scrolls back to what it printed before. (S-052's history step
/// tells it in the whole story, with pins.)
#[test]
fn an_app_persons_pane_scrolls_back_to_what_was_printed_before_it_attached() {
    if !app_windows() {
        return;
    }
    let root = report_root("history");
    let o = run_with(&HISTORY, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

/// A repository for the changes view on `machine`, in `name`: on
/// a branch `feature` one commit past `main`, with not staged a change
/// far down a 30-line file, a changed binary file, and a new file of 2 500
/// lines; `big` adds a 1.5 MB new file, so a read is cut.
async fn a_changed_repository(
    owner: &yori_scenario::prelude::Person,
    machine: &yori_scenario::prelude::Machine,
    name: &str,
    big: bool,
) -> anyhow::Result<()> {
    let huge = if big { "head -c 1500000 /dev/zero | tr '\\000' x | fold -w 100 > huge.txt && " } else { "" };
    let script = format!(
        "export GIT_AUTHOR_NAME=alice GIT_AUTHOR_EMAIL=alice@example.invalid GIT_COMMITTER_NAME=alice \
         GIT_COMMITTER_EMAIL=alice@example.invalid GIT_AUTHOR_DATE=2026-01-01T00:00:00Z \
         GIT_COMMITTER_DATE=2026-01-01T00:00:00Z && mkdir -p {name} && cd {name} && git init -q -b main && \
         git config user.name alice && git config user.email alice@example.invalid && \
         i=1; while [ $i -le 30 ]; do echo \"let line_$i = value($i);\" >> notes.rs; i=$((i+1)); done && \
         printf '\\000\\001\\002' > logo.bin && git add -A && git commit -qm first && \
         git switch -q -c feature && sed 's/line_2 =/line_two =/' notes.rs > n && mv n notes.rs && \
         git commit -qam 'on feature' && sed 's/value(28)/value(28 * 2)/' notes.rs > n && mv n notes.rs && \
         printf '\\000\\003\\004\\005' > logo.bin && \
         i=1; while [ $i -le 2500 ]; do echo \"row $i\"; i=$((i+1)); done > big.txt && \
         {huge}echo made-{name}"
    );
    let run = owner.runs(machine, &["/bin/sh", "-c", &script]).await?;
    owner.sees_it_exit_with(&run, 0).await?;
    Ok(())
}

/// Move `steps` files on in the changes view (its next-file command), and
/// see `path` shown.
async fn shows_file(alice: &yori_scenario::prelude::Person, steps: usize, path: &str) -> anyhow::Result<()> {
    for _ in 0..steps {
        alice.does("changes.next-file", &[]).await?;
    }
    let p = path.to_string();
    alice.sees_that(&format!("sees {path} shown"), move |s| s["changes"]["selected"] == p.as_str()).await?;
    Ok(())
}

/// Whether the changes view's notes include one that `f` likes.
fn has_note(s: &serde_json::Value, f: impl Fn(&str) -> bool) -> bool {
    s["changes"]["notes"].as_array().is_some_and(|n| n.iter().any(|n| n.as_str().is_some_and(&f)))
}

/// Whether the pane shown's bar has a folder ending `end`.
fn shows_folder(s: &serde_json::Value, end: &str) -> bool {
    s["panes"].as_array().is_some_and(|p| {
        p.iter().any(|p| p["shown"] == true && p["bar"]["folder"].as_str().is_some_and(|f| f.ends_with(end)))
    })
}

/// In `api`, which has no remote, the sync
/// button would publish and says why it can't; the git menu opens from
/// `changes.menu`, its keys open a submenu beside its row and close it
/// before the menu, and its dimmed rows say why.
async fn the_git_menu_opens_and_says_why_rows_are_dimmed(alice: &yori_scenario::prelude::Person) -> anyhow::Result<()> {
    let row = |items: &serde_json::Value, label: &str| {
        items.as_array().and_then(|rows| rows.iter().find(|r| r["label"] == label).cloned()).unwrap_or_default()
    };
    alice
        .sees_that("sees Publish branch, dimmed with no remote, and the menu closed", move |s| {
            let c = &s["changes"];
            c["compare"] == "uncommitted"
                && c["sync"]["label"] == "Publish branch"
                && c["sync"]["reason"] == "no remote to push to"
                && c["menu"]["open"] == false
        })
        .await?;
    alice.does("changes.menu", &[]).await?;
    alice
        .sees_that("sees the menu's rows, Fetch, Pull and Unstage all dimmed saying why", move |s| {
            let items = &s["changes"]["menu"]["items"];
            let labels: Vec<&str> =
                items.as_array().map(|r| r.iter().filter_map(|r| r["label"].as_str()).collect()).unwrap_or_default();
            let rows = [
                "Pull",
                "Publish branch",
                "Fetch",
                "Stage all",
                "Unstage all",
                "Discard changes",
                "Commit",
                "Branch",
                "Stash",
            ];
            // Read again since the compare changed: a Not staged file shown.
            s["changes"]["menu"]["open"] == true
                && !s["changes"]["selected"].is_null()
                && labels == rows
                && row(items, "Stage all")["dimmed"] == false
                && row(items, "Unstage all")["reason"] == "there's nothing to unstage"
                && row(items, "Discard changes")["dimmed"] == false
                && row(items, "Fetch")["reason"] == "no remote to fetch from"
                && row(items, "Pull")["reason"] == "feature has no upstream to pull from"
                && row(&row(items, "Stash")["items"], "Pop latest")["reason"] == "there are no stashes"
                && row(&row(items, "Stash")["items"], "Stash")["dimmed"] == false
        })
        .await?;
    // Every remote row is dimmed: the first key lands on Stage all, the
    // third (passing Unstage all, dimmed) on Commit ▸, and → opens it.
    alice.presses("Down").await?;
    alice.sees_that("sees Stage all selected", |s| s["changes"]["menu"]["selected"] == 3).await?;
    alice.presses("Down").await?;
    alice.presses("Down").await?;
    alice.presses("Right").await?;
    alice
        .sees_that("sees Commit ▸ open beside its row", |s| {
            let m = &s["changes"]["menu"];
            m["selected"] == 6 && m["submenu"] == "commit"
        })
        .await?;
    alice.presses("Escape").await?;
    alice
        .sees_that("sees the submenu closed, the menu open", |s| {
            s["changes"]["menu"]["submenu"].is_null() && s["changes"]["menu"]["open"] == true
        })
        .await?;
    alice.presses("Escape").await?;
    alice.sees_that("sees the menu closed", |s| s["changes"]["menu"]["open"] == false).await
}

fn changes_view(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_app_scenarios::MachineState;
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        let studio = w.machine("studio").without("git").await?;
        w.pairs(&laptop, &build).await?;
        w.pairs(&laptop, &studio).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        a_changed_repository(&bob, &build, "api", false).await?;
        let t = bob.start(&build, "api", Program::Shell).await?;
        bob.attach(&t).await?;
        bob.types(&t, &format!("{} && echo in-api\r", cd("\"$HOME/api\""))).await?;
        bob.sees(&t, "in-api").await?;

        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&build, MachineState::Direct).await?;
        alice.sees_machine(&studio, MachineState::Direct).await?;
        alice.opens_session(&t).await?;
        alice.sees_pane_bar(&t, Some("feature"), Some((1, 1))).await?;
        // A tab of its own, in the session's group (the bar's diff opens it
        // too, but this pane's long title leaves its bar no room for it).
        alice.does("changes.open", &[]).await?;
        alice
            .sees_that("sees the changes tab in api's group, the files listed", |s| {
                let tab = s["tabs"].as_array().and_then(|t| t.iter().find(|t| t["kind"] == "changes").cloned());
                let files = s["changes"]["files"].as_array().cloned().unwrap_or_default();
                let has =
                    |p: &str, c: &str| files.iter().any(|f| f["path"] == p && f["change"] == c && f["staged"] == false);
                tab.is_some_and(|t| {
                    t["title"] == "api · changes" && t["group"]["label"].as_str().is_some_and(|l| l.starts_with("api"))
                }) && has("notes.rs", "modified")
                    && has("big.txt", "new")
                    && files.iter().any(|f| f["path"] == "logo.bin" && f["binary"] == true)
            })
            .await?;
        // notes.rs: a hunk far down, the lines above it folded, its word marked.
        shows_file(&alice, 1, "notes.rs").await?;
        alice
            .sees_that("sees notes.rs folded above its hunk, its changed word marked", |s| {
                s["changes"]["folds"].as_u64().is_some_and(|f| f >= 1) && s["changes"]["words"] == true
            })
            .await?;
        alice.does("changes.layout", &[]).await?;
        alice.sees_that("sees it side by side", |s| s["changes"]["layout"] == "side-by-side").await?;
        alice.does("changes.layout", &[]).await?;
        // A binary file says its sizes and is never drawn; a big one is folded.
        shows_file(&alice, 2, "logo.bin").await?;
        alice
            .sees_that("is told logo.bin is binary, with its sizes", |s| {
                has_note(s, |n| n == "binary, 3 B → 4 B: not shown")
            })
            .await?;
        shows_file(&alice, 2, "big.txt").await?;
        alice.sees_that("sees big.txt folded until opened", |s| has_note(s, |n| n == "2500 changed lines")).await?;
        // Branch vs main: the commit on feature.
        alice.does("changes.compare", &[]).await?;
        alice
            .sees_that("sees notes.rs changed on feature since main", |s| {
                s["changes"]["compare"] == "branch"
                    && s["changes"]["base"] == "main"
                    && s["changes"]["files"]
                        .as_array()
                        .is_some_and(|f| f.iter().any(|f| f["path"] == "notes.rs" && f["list"] == "branch"))
            })
            .await?;
        alice.does("changes.compare", &[]).await?;
        the_git_menu_opens_and_says_why_rows_are_dimmed(&alice).await?;
        // A switch git refuses: told first, then git's reason; nothing changes.
        alice.opens_session(&t).await?;
        alice.switches_branch(&t, "main").await?;
        alice
            .sees_that("is told what comes along", |s| {
                s["prompt"]["text"]
                    .as_str()
                    .is_some_and(|p| p.contains("2 changed files and 1 new file come with you to main"))
            })
            .await?;
        alice.clicks("Switch branch").await?;
        alice
            .sees_that("is told git refused, in git's words", |s| {
                s["message"].as_str().is_some_and(|m| m.contains("overwritten"))
            })
            .await?;
        alice.sees_pane_bar(&t, Some("feature"), Some((1, 1))).await?;
        // No git on studio: the changes view says so.
        let sam = w.person("sam").owner_on(&studio).await?;
        a_repository(&sam, &studio, "site", "/usr/bin/git").await?;
        let plain = sam.start(&studio, "plain", Program::Shell).await?;
        sam.attach(&plain).await?;
        sam.types(&plain, &format!("{} && echo in-site\r", cd("\"$HOME/site\""))).await?;
        sam.sees(&plain, "in-site").await?;
        alice.opens_session(&plain).await?;
        alice.sees_that("sees the folder site", |s| shows_folder(s, "site")).await?;
        alice.does("changes.open", &[]).await?;
        alice
            .sees_that("is told git isn't installed on studio", |s| {
                s["changes"]["problem"] == "git isn't installed on studio" && s["changes"]["no_git"] == true
            })
            .await?;
        Ok(())
    })
}

static CHANGES_VIEW: Scenario = Scenario {
    id: "S-969",
    name: "changes_view",
    tags: &["app"],
    story: "an app person reads another machine's changes: folds, words, binary, big, branch vs main, a refused switch, no git",
    run: changes_view,
};

/// The changes view's pieces S-058 doesn't tell.
#[test]
fn an_app_person_reads_another_machines_changes_in_the_changes_view() {
    if !app_windows() {
        return;
    }
    let root = report_root("changes");
    let o = run_with(&CHANGES_VIEW, RunOptions { timeout: Duration::from_secs(120), ..options(&root) });
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn opens_what_was_just_started(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_app_scenarios::MachineState;
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        w.pairs(&laptop, &build).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&build, MachineState::Direct).await?;
        // Far enough that her app hasn't heard of it when she goes to open it.
        w.net().between(&laptop, &build)?.latency(Duration::from_millis(500))?;
        let api = bob.start(&build, "api", Program::Shell).await?;
        alice.opens_session(&api).await?;
        Ok(())
    })
}

static JUST_STARTED: Scenario = Scenario {
    id: "S-963",
    name: "opens_what_was_just_started",
    tags: &["app"],
    story: "an app person opens a terminal started a moment ago on a machine far away",
    run: opens_what_was_just_started,
};

#[test]
fn an_app_person_waits_for_a_session_to_be_listed_before_opening_it() {
    if !app_windows() {
        return;
    }
    let root = report_root("just-started");
    let o = run_with(&JUST_STARTED, options(&root));
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}

fn changes_shots(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        use yori_app_scenarios::MachineState;
        let dir = PathBuf::from(std::env::var("YORI_SHOTS").map_err(|_| anyhow::anyhow!("set YORI_SHOTS"))?);
        let laptop = w.machine("laptop").await?;
        let build = w.machine("build").await?;
        let studio = w.machine("studio").without("git").await?;
        w.pairs(&laptop, &build).await?;
        w.pairs(&laptop, &studio).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        a_changed_repository(&bob, &build, "api", false).await?;
        a_changed_repository(&bob, &build, "web", true).await?;
        let t = bob.start(&build, "api", Program::Shell).await?;
        bob.attach(&t).await?;
        let staged = "git add notes.rs && sed 's/value(5)/value(5 + 1)/' notes.rs > n && mv n notes.rs";
        bob.types(&t, &format!("{} && {staged} && echo in-api\r", cd("\"$HOME/api\""))).await?;
        bob.sees(&t, "in-api").await?;
        let web = bob.start(&build, "web", Program::Shell).await?;
        bob.attach(&web).await?;
        bob.types(&web, &format!("{} && echo in-web\r", cd("\"$HOME/web\""))).await?;
        bob.sees(&web, "in-web").await?;
        let sam = w.person("sam").owner_on(&studio).await?;
        a_repository(&sam, &studio, "site", "/usr/bin/git").await?;
        let plain = sam.start(&studio, "plain", Program::Shell).await?;
        sam.attach(&plain).await?;
        sam.types(&plain, &format!("{} && echo in-site\r", cd("\"$HOME/site\""))).await?;
        sam.sees(&plain, "in-site").await?;

        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&build, MachineState::Direct).await?;
        alice.sees_machine(&studio, MachineState::Direct).await?;
        alice.opens_session(&t).await?;
        alice.sees_that("sees the folder api", |s| shows_folder(s, "api")).await?;
        alice.does("changes.open", &[]).await?;
        alice
            .sees_that("sees four files listed", |s| s["changes"]["files"].as_array().is_some_and(|f| f.len() == 4))
            .await?;
        shows_file(&alice, 1, "notes.rs").await?;
        alice.sees_that("sees notes.rs's words", |s| s["changes"]["words"] == true).await?;
        alice.takes_a_shot(&dir.join("changes-view.png"), None).await?;
        alice.does("changes.layout", &[]).await?;
        alice.sees_that("sees it side by side", |s| s["changes"]["layout"] == "side-by-side").await?;
        alice.takes_a_shot(&dir.join("changes-side-by-side.png"), None).await?;
        alice.does("changes.layout", &[]).await?;
        shows_file(&alice, 3, "logo.bin").await?;
        alice.sees_that("sees a binary file's sizes", |s| has_note(s, |n| n.contains('→'))).await?;
        alice.takes_a_shot(&dir.join("changes-binary.png"), None).await?;
        shows_file(&alice, 2, "big.txt").await?;
        alice.takes_a_shot(&dir.join("changes-big-file.png"), None).await?;
        // The switcher, from the pane bar's branch, and a switch with changes.
        alice.opens_session(&t).await?;
        alice.does("git.switch-branch", &[]).await?;
        alice.sees_that("sees the switcher list the branches", |s| s["switcher"]["listed"] == true).await?;
        alice.takes_a_shot(&dir.join("changes-switcher.png"), None).await?;
        for key in ["f", "i", "x"] {
            alice.presses(key).await?;
        }
        alice.sees_that("sees Create branch fix", |s| s["switcher"]["filter"] == "fix").await?;
        alice.takes_a_shot(&dir.join("changes-switcher-create.png"), None).await?;
        alice.presses("Escape").await?;
        alice.switches_branch(&t, "main").await?;
        alice.sees_that("is asked first", |s| !s["prompt"].is_null()).await?;
        alice.takes_a_shot(&dir.join("changes-dirty-switch.png"), None).await?;
        alice.presses("Escape").await?;
        // A read cut at 1 MiB.
        alice.opens_session(&web).await?;
        alice.sees_that("sees the folder web", |s| shows_folder(s, "web")).await?;
        alice.does("changes.open", &[]).await?;
        alice.sees_that("is told the read was cut", |s| s["changes"]["cut"] == true).await?;
        alice.takes_a_shot(&dir.join("changes-cut.png"), None).await?;
        // No git.
        alice.opens_session(&plain).await?;
        alice.sees_that("sees the folder site", |s| shows_folder(s, "site")).await?;
        alice.does("changes.open", &[]).await?;
        alice.sees_that("is told there's no git", |s| s["changes"]["no_git"] == true).await?;
        alice.takes_a_shot(&dir.join("changes-no-git.png"), None).await?;
        Ok(())
    })
}

static CHANGES_SHOTS: Scenario = Scenario {
    id: "S-968",
    name: "changes_shots",
    tags: &["app"],
    story: "shots of the changes view and the branch switcher, for the owner",
    run: changes_shots,
};

/// The changes view beside its board, and its screens with no board, as shots
/// in `$YORI_SHOTS` for the owner. Never committed; by hand: `YORI_SHOTS=<dir>
/// cargo nextest run --run-ignored only -E 'package(yori-app-scenarios) &
/// test(app::changes_shots)'`.
#[test]
#[ignore = "takes shots for the owner, by hand"]
fn changes_shots_for_the_owner() {
    if !app_windows() {
        return;
    }
    let root = report_root("changes-shots");
    let o = run_with(&CHANGES_SHOTS, RunOptions { timeout: Duration::from_secs(180), ..options(&root) });
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}
