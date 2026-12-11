//! The app's section of the scenario catalog in
//! docs/engineering/scenarios.md ("The app's scenarios") and this
//! crate's scenarios agree, by the core's checks
//! (`yori_scenario::crate_checks`).
//! Each scenario here is tagged `app`, and each that reaches a server is
//! tagged `ssh`. Every story waiting for a task really ends pending. The
//! daemon's end checks its own section.

use crate::run_with;
use std::path::Path;
use yori_scenario::crate_checks::catalog::{EndCatalog, Holds, disagreements_in};
use yori_scenario::crate_checks::server_tags::{scenario_sources, server_reach};

#[test]
fn the_catalog_and_the_scenarios_agree() {
    let end = EndCatalog {
        catalog: "docs/engineering/scenarios.md",
        roadmap: "docs/roadmap.md",
        section: "### The app's scenarios",
        kinds: &["protocol", "cli", "app"],
        scenarios: &yori_app_scenarios::all(),
        holds: Holds::Tagged("app"),
        waiting: yori_app_scenarios::WAITING,
        // Scenarios of a built milestone that later tasks write.
        pending: &[
            ("S-142", "app", "T5q.4"),
            ("S-143", "app", "T5q.4"),
            ("S-144", "app", "T5q.4"),
            ("S-145", "app", "T5q.5"),
            ("S-146", "app", "T5q.6"),
            ("S-146", "cli", "T5q.6"),
            ("S-147", "app", "T5q.7"),
            ("S-148", "app", "T5q.7"),
        ],
    };
    let problems = disagreements_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), &end);
    assert!(problems.is_empty(), "the catalog and the scenarios disagree:\n  {}", problems.join("\n  "));
}

#[test]
fn every_scenario_that_reaches_a_server_is_tagged_ssh() {
    let sources = scenario_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios")).unwrap();
    let reach = server_reach(&sources, &yori_app_scenarios::all()).unwrap();
    // So the search itself can't quietly find nothing.
    assert!(
        reach.reaching.iter().any(|id| id == "S-095"),
        "S-095 reaches a server, but only these were found: {:?}",
        reach.reaching
    );
    assert!(reach.untagged.is_empty(), "{}", reach.untagged.join("\n"));
}

/// Every story waiting for a task (MAY_PEND) really ends pending, saying
/// it waits for one of its tasks: a `w.needs(..)` that disagrees with
/// MAY_PEND, or one left out, shows here, under `cargo test`.
#[test]
fn every_story_waiting_for_a_task_ends_pending() {
    let mut problems = Vec::new();
    for (id, tasks) in yori_app_scenarios::MAY_PEND {
        for s in yori_app_scenarios::all().into_iter().filter(|s| s.id == *id) {
            let o = run_with(
                s,
                yori_scenario::RunOptions {
                    timeout: std::time::Duration::from_secs(30),
                    report_root: None,
                    before_cleanup: None,
                },
            );
            match &o.pending {
                Some(what) if tasks.iter().any(|t| what.contains(&format!("{t}, "))) => {}
                Some(what) => problems.push(format!("{id} ({}) waits for {what}, not for {tasks:?}", s.name)),
                None => problems.push(format!(
                    "{id} ({}) didn't end pending: {}",
                    s.name,
                    o.failure.as_deref().unwrap_or("it passed")
                )),
            }
            // `needs` goes first: nothing was started, nor any step taken.
            if !o.transcript.steps.is_empty() || !o.transcript.machines.is_empty() {
                let steps: Vec<&str> = o.transcript.steps.iter().map(|s| s.what.as_str()).collect();
                problems
                    .push(format!("{id} ({}) did {steps:?} before saying it is pending: `needs` goes first", s.name));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
