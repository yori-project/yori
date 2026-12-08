//! A harness that dies mid-run leaves nothing behind, with
//! the app's end's kinds: an app person with a session open;
//! their app, and the run's display server (Xvfb, on Linux), go too, with
//! what every mode names (`yori_scenario::killed_harness`).

use yori_app_scenarios::{AppPersonBuilder as _, AppSteps as _, AppTerminalSteps as _, RunDisplay as _};
use yori_scenario::World;
use yori_scenario::killed_harness::{self, busy, every_mode, killed_mid_run};

#[test]
fn a_harness_with_an_app_person_killed_mid_run_leaves_no_app_or_display_behind() {
    // On the Mac an app's window opens on your display: only when asked.
    if cfg!(target_os = "macos") && std::env::var_os("YORI_TEST_APP_WINDOWS").is_none_or(|v| v != "1") {
        eprintln!("skipped: on the Mac app windows open on your display; set YORI_TEST_APP_WINDOWS=1 (just app-actor)");
        return;
    }
    killed_mid_run("watchdog::harness_to_be_killed", "app", |ready| {
        let mut watched = vec![
            ("the shell in its terminal", ready.pid("program")),
            ("the watchdog", ready.pid("watchdog")),
            ("the daemon", ready.pid("daemon")),
            ("carol's app", ready.pid("app")),
        ];
        if cfg!(target_os = "linux") {
            watched.push(("the run's display server", ready.pid("display")));
        }
        watched
    });
}

/// The harness that gets killed. Does nothing unless the test above runs it.
#[test]
#[ignore = "run only by a_harness_with_an_app_person_killed_mid_run_leaves_no_app_or_display_behind"]
fn harness_to_be_killed() {
    if killed_harness::mode().is_none() {
        return;
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    crate::as_the_apps_end();
    let kept = runtime.block_on(async {
        let mut w = World::new("a harness killed mid-run").unwrap();
        let studio = w.machine("studio").await.unwrap();
        let busy = busy(&mut w, &studio).await;
        let carol = w.person("carol").on(&studio).app().await.unwrap();
        carol.opens_app().await.unwrap();
        carol.opens_session(&busy.terminal).await.unwrap();
        carol.sees(&busy.terminal, "PID0=").await.unwrap();
        let mut fields = every_mode(&w, &studio, &busy);
        let shown = |pid: Option<u32>| pid.map_or("none".to_string(), |p| p.to_string());
        fields.push(("app", shown(carol.app_pid())));
        fields.push(("display", shown(w.display_pid())));
        let xdisplay = std::fs::read_to_string(w.root().join("xvfb.display")).unwrap_or_else(|_| "none".into());
        fields.push(("xdisplay", xdisplay.trim().to_string()));
        (w, busy, carol, fields)
    });
    killed_harness::ready(&kept.3);
}
