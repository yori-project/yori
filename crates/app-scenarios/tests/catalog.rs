//! The app's section of the scenario catalog in
//! docs/engineering/scenarios.md ("The app's scenarios") and this
//! crate's scenarios agree, by the core's checks
//! (`yori_scenario::crate_checks`).
//! Each scenario here is tagged `app`, and each that reaches a server is
//! tagged `ssh`. Every story waiting for a task really ends pending. The
//! daemon's end checks its own section.

use crate::run_with;
use std::path::Path;
use yori_scenario::crate_checks::catalog::{Docs, EndCatalog, Holds, disagreements, is_being_built};
use yori_scenario::crate_checks::server_tags::{scenario_sources, server_reach};

fn app_catalog<'a>(scenarios: &'a [&'static yori_scenario::Scenario]) -> EndCatalog<'a> {
    EndCatalog {
        catalog: "docs/engineering/scenarios.md",
        roadmap: "docs/roadmap.md",
        section: "### The app's scenarios",
        kinds: &["protocol", "cli", "app"],
        scenarios,
        holds: Holds::Tagged("app"),
        waiting: yori_app_scenarios::WAITING,
        // Scenarios of a built milestone that later tasks write.
        pending: &[],
    }
}

#[test]
fn the_catalog_and_the_scenarios_agree() {
    let scenarios = yori_app_scenarios::all();
    let end = app_catalog(&scenarios);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = std::fs::read_to_string(root.join(end.catalog)).unwrap();
    let roadmap = std::fs::read_to_string(root.join(end.roadmap)).unwrap();
    let checked = with_local_gates(&catalog, &roadmap, &end, &root.join("docs/gates"));
    let problems = disagreements(&Docs { catalog_md: &checked, roadmap_md: &roadmap }, &end);
    assert!(
        problems.is_empty(),
        "catalog disagreements (original rows below):\n{}\n{}",
        problems.join("\n"),
        local_rows(&catalog, &end).collect::<Vec<_>>().join("\n")
    );
}

fn local_rows<'a>(catalog: &'a str, end: &EndCatalog) -> impl Iterator<Item = &'a str> {
    let section = catalog.split_once(&format!("\n{}\n", end.section)).unwrap().1;
    section
        .lines()
        .take_while(|line| !line.starts_with("## ") && !line.starts_with("### "))
        .filter(|line| line.starts_with("| S-") && local_milestone(line).is_some())
}

fn local_milestone(line: &str) -> Option<&str> {
    let id = line.trim_end_matches('|').rsplit_once('|')?.1.trim();
    // M10 is the umbrella for future work, without a locked gate.
    (id != "M10" && !is_being_built(id)).then_some(id)
}

fn with_local_gates(catalog: &str, roadmap: &str, end: &EndCatalog, gates: &Path) -> String {
    // The public checker uses a closed list as a built bit. Translate only
    // that bit in memory, keeping every id, range, story and kind intact.
    const BUILT: &str = "M10a";
    assert!(is_being_built(BUILT));
    let (before, section) = catalog.split_once(&format!("\n{}\n", end.section)).unwrap();
    let mut checked = section.to_string();
    for line in local_rows(catalog, end) {
        let id = local_milestone(line).unwrap();
        assert!(id.starts_with('M') && id.bytes().all(|c| c.is_ascii_alphanumeric()), "bad milestone: {line}");
        let gate = std::fs::read_to_string(gates.join(format!("{id}.md"))).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert!(locked(id, &gate, roadmap), "missing or ambiguous locked gate or roadmap entry for {line}");
        let (prefix, _) = line.trim_end_matches('|').rsplit_once('|').unwrap();
        checked = checked.replacen(line, &format!("{prefix}| {BUILT} |"), 1);
    }
    format!("{before}\n{}\n{checked}", end.section)
}

fn locked(id: &str, gate: &str, roadmap: &str) -> bool {
    let mut lines = gate.lines();
    let heading = lines.next().unwrap_or_default();
    let status = lines.find(|line| !line.is_empty()).and_then(|line| line.strip_prefix("Status: "));
    let entry = format!("## {id} ");
    (heading.starts_with(&format!("# Gate {id} — ")) || heading.starts_with(&format!("# Gate {id}: ")))
        && matches!(status.and_then(|s| s.split_whitespace().next()), Some("**Locked**" | "**Done**"))
        && !lines.any(|line| line.starts_with("Status:") || line.starts_with("# Gate "))
        && roadmap.lines().filter(|line| line.starts_with(&entry)).count() == 1
}

#[test]
fn only_an_unambiguous_locked_local_gate_counts() {
    let gate = "# Gate M11a — Example\n\nStatus: **Locked**";
    let roadmap = "## M11a — Example";
    assert!(locked("M11a", gate, roadmap));
    assert!(!locked("M10f", "# Gate M10a — Other\n\nStatus: **Locked**", "## M10f — Other"));
    for bad in [
        "",
        "# Gate M11a — Example\n\n## Body\nStatus: **Locked**",
        &gate.replace("Locked", "Draft"),
        &gate.replace("M11a", "M11ab"),
        &format!("{gate}\nStatus: **Draft**"),
    ] {
        assert!(!locked("M11a", bad, roadmap));
    }
    for bad in ["", "## M11ab — Example", &format!("{roadmap}\n{roadmap}")] {
        assert!(!locked("M11a", gate, bad));
    }
}

#[test]
fn local_rows_keep_story_kind_and_coverage_checks() {
    let scenarios = yori_app_scenarios::all();
    let end = app_catalog(&scenarios);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = std::fs::read_to_string(root.join(end.catalog)).unwrap();
    let roadmap = std::fs::read_to_string(root.join(end.roadmap)).unwrap();
    let row = catalog.lines().find(|line| line.starts_with("| S-090 |")).unwrap();
    for (replacement, expected) in [
        (row.replace("A private panel", "Another story"), "S-090's story"),
        (row.replace("app, cli", "app"), "S-090 runs as cli"),
        (format!("{row}\n{}", row.replace("S-090", "S-999")), "S-999 (app,"),
    ] {
        let checked = with_local_gates(&catalog.replace(row, &replacement), &roadmap, &end, &root.join("docs/gates"));
        let problems = disagreements(&Docs { catalog_md: &checked, roadmap_md: &roadmap }, &end);
        assert!(problems.iter().any(|p| p.contains(expected)), "expected {expected} in {problems:?}");
    }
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

#[test]
fn published_checker_sees_the_real_local_gate_before_coverage_translation() {
    let scenarios = yori_app_scenarios::all();
    let end = app_catalog(&scenarios);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let raw = yori_scenario::crate_checks::catalog::disagreements_in(&root, &end);
    let local = std::fs::read_to_string(root.join(end.catalog)).unwrap();
    let milestones: Vec<_> = local_rows(&local, &end).filter_map(local_milestone).collect();
    for problem in &raw {
        assert!(
            milestones
                .iter()
                .any(|m| problem
                    .contains(&format!("exists, but its catalog row is for {m}, not a milestone being built ("))),
            "{problem}"
        );
    }
    if !is_being_built("M10f") {
        assert!(
            raw.iter().any(|message| message.starts_with("S-090 (") && message.contains("row is for M10f,")),
            "{raw:?}"
        );
    }
}
