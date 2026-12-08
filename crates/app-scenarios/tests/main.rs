//! Every integration test of the app's end, as one test binary: each file
//! here is a module of it (docs/engineering/testing.md, "One test binary for
//! each crate"). A new file is a new `mod` line here; without it the file
//! isn't built.

mod app;
mod catalog;
mod fetch;
mod git_menu_shots;
mod needs;
mod released_build;
mod watchdog;
mod worktrees_shots;

use yori_scenario::{Outcome, RunOptions, Scenario};

/// Every world this test makes from now on is the app's end's, with its
/// hooks (`yori_app_scenarios::hooks`), as its runner's are.
fn as_the_apps_end() {
    yori_scenario::use_end_hooks(yori_app_scenarios::hooks());
}

/// `yori_scenario::run_with`, in a world of the app's end
/// ([`as_the_apps_end`]).
fn run_with(s: &Scenario, options: RunOptions) -> Outcome {
    as_the_apps_end();
    yori_scenario::run_with(s, options)
}

/// Every test file `.config/nextest.toml`'s heavy-test filters name for
/// this crate (`test(/^(app|watchdog)::/)`) is a module here
/// (`yori_scenario::crate_checks::heavy_tests`).
#[test]
fn the_heavy_tests_filters_name_files_that_exist() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = std::fs::read_to_string(here.join("../../.config/nextest.toml")).unwrap();
    let named = yori_scenario::crate_checks::heavy_tests::heavy_test_files(&config, "yori-app-scenarios").unwrap();
    assert_eq!(named, ["app", "watchdog"], "the files whose tests take two slots");
    for name in named {
        assert!(here.join(format!("tests/{name}.rs")).is_file(), "tests/{name}.rs is named in .config/nextest.toml");
    }
}
