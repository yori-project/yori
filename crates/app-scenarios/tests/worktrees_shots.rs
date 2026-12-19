//! Shots of the worktrees tab for the owner (no board, so
//! its built screens are shown as pictures): the cards with their sizes
//! and the worktrees icon on the machine's row, a worktree's files with a
//! diff and with an unchanged file's text, bulk review and Clean up's dialog, plain
//! and after git's refusal, each in the dark and the light theme. Never
//! committed, and not a check of anything: S-115 to S-118 and S-121 are.

use super::app::{app_windows, options, report_root};
use crate::run_with;
use std::path::{Path, PathBuf};
use std::time::Duration;
use yori_app_scenarios::prelude::*;
use yori_scenario::{Machine, Person, Program, RunOptions, Scenario, ScenarioFuture, World};

/// Git as the run's people use it: no one's own settings.
const GIT: &str = "G='git -c user.name=Alice -c user.email=alice@example.com -c init.defaultBranch=main'";

/// Three repositories under studio's home: `api`, with a worktree a
/// commit ahead that has changes of every kind and over a gigabyte of
/// build output, several merged and clean, and
/// one locked on no branch; `web`, with one small worktree; and `docs`,
/// with no linked worktree, which is never listed.
const SET_UP: &str = r#"mkdir -p src/api/src src/web src/docs && cd src/api && $G init -q && echo target >> .git/info/exclude
printf '# api\n\nA small service.\n' > README.md
printf 'fn main() {\n    serve();\n}\n\nfn serve() {\n    println!("listening");\n}\n' > src/main.rs
echo retired > old.txt && $G add -A && $G commit -q -m first
$G worktree add -q -b feat/links "$HOME/folders/links"
$G worktree add -q -b fix/typo "$HOME/trees/typo"
$G worktree add -q -b fix/schema "$HOME/trees/schema"
$G worktree add -q --detach "$HOME/trees/spike" && $G worktree lock "$HOME/trees/spike"
cd "$HOME/folders/links"
printf 'pub fn links() -> Vec<&'"'"'static str> {\n    vec!["home", "about"]\n}\n' > src/links.rs
$G add -A && $G commit -q -m links
printf 'fn main() {\n    serve();\n}\n\nfn serve() {\n    println!("listening on 8080");\n    links();\n}\n' > src/main.rs
rm old.txt && echo draft > notes.txt
mkdir target && head -c 1100000000 /dev/zero > target/out
mkdir "$HOME/trees/typo/target" && head -c 104000000 /dev/zero > "$HOME/trees/typo/target/out"
cd "$HOME/src/web" && $G init -q && echo web > index.html && $G add -A && $G commit -q -m web
$G worktree add -q -b ui/icons "$HOME/trees/icons"
$G worktree add -q -b redesign "$HOME/trees/redesign" && head -c 30000000 /dev/zero > "$HOME/trees/redesign/bundle.js"
cd "$HOME/src/docs" && $G init -q && echo docs > index.md && $G add -A && $G commit -q -m docs"#;

async fn shot(app: &Person, dir: &Path, name: &str, theme: &str) -> anyhow::Result<()> {
    let suffix = if theme == "dark" { String::new() } else { format!("-{theme}") };
    app.takes_a_shot(&dir.join(format!("worktrees-{name}{suffix}.png")), None).await
}

/// Each screen in turn, in `theme`.
async fn screens(app: &Person, studio: &Machine, dir: &Path, theme: &str) -> anyhow::Result<()> {
    app.does("theme.switch", &[theme]).await?;
    let scheme = theme.to_string();
    app.sees_that("sees the theme applied", move |s| s["theme"]["scheme"] == scheme.as_str()).await?;
    // From the worktrees icon on studio's row, as a person opens it.
    app.clicks("Worktrees on studio").await?;
    app.sees_that("sees the cards, each measured", |s| {
        let rows = s["worktrees"]["rows"].as_array().cloned().unwrap_or_default();
        let measured = rows.iter().filter(|r| r["kind"] == "worktree").all(|r| r["size"].is_u64());
        s["worktrees"]["listed"] == true && s["worktrees"]["detail"].is_null() && !rows.is_empty() && measured
    })
    .await?;
    shot(app, dir, "cards", theme).await?;
    app.clicks("Select redesign").await?;
    app.clicks("Select links").await?;
    app.clicks("Select ready").await?;
    app.sees_that("sees a mixed selection", |s| s["worktrees"]["checked"] == 5).await?;
    shot(app, dir, "selection", theme).await?;
    app.clicks("Review cleanup").await?;
    app.sees_that("sees a fresh review", |s| s["worktrees"]["batch"]["phase"] == "review").await?;
    shot(app, dir, "review", theme).await?;
    app.clicks("Cancel").await?;
    app.clicks("Clear").await?;
    app.clicks("Worktree links").await?;
    app.sees_that("sees its tree, src open", |s| {
        let tree = s["worktrees"]["detail"]["tree"].as_array().cloned().unwrap_or_default();
        tree.iter().any(|e| e["path"] == "src/main.rs" && e["mark"] == "M")
    })
    .await?;
    app.clicks("File src/main.rs").await?;
    app.sees_that("sees a diff", |s| s["worktrees"]["detail"]["diff"]["path"] == "src/main.rs").await?;
    shot(app, dir, "files-diff", theme).await?;
    app.clicks("File README.md").await?;
    app.sees_that("sees an unchanged file", |s| s["worktrees"]["detail"]["text"]["state"] == "shown").await?;
    shot(app, dir, "files-text", theme).await?;
    app.clicks("Clean up links").await?;
    app.sees_that("is asked", |s| s["worktrees"]["dialog"]["button"] == "Remove").await?;
    shot(app, dir, "clean-up", theme).await?;
    app.clicks("Remove").await?;
    app.sees_that("is refused", |s| s["worktrees"]["dialog"]["button"] == "Remove anyway").await?;
    shot(app, dir, "clean-up-refused", theme).await?;
    app.clicks("Cancel").await?;
    // The merged one: Remove is the default.
    app.does("worktrees.clean-up", &[&studio.home().canonicalize()?.join("trees/typo").display().to_string()]).await?;
    app.sees_that("is asked, Remove the default", |s| s["worktrees"]["dialog"]["default"] == "remove").await?;
    shot(app, dir, "clean-up-nothing-to-lose", theme).await?;
    app.clicks("Cancel").await?;
    // Closed, so the next theme starts from the list alone.
    app.does("pane.close", &[]).await
}

fn worktrees_shots(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let dir = PathBuf::from(std::env::var("YORI_SHOTS").map_err(|_| anyhow::anyhow!("set YORI_SHOTS"))?);
        let studio = w.machine("studio").await?;
        let alice = w.person("alice").owner_on(&studio).await?;
        let run = alice.runs(&studio, &["sh", "-c", &format!("set -e\n{GIT}\n{SET_UP}")]).await?;
        alice.sees_it_exit_with(&run, 0).await?;
        alice.start(&studio, "links", Program::Shell).await?;
        let app = w.person("alice").on(&studio).sized(1280, 860).app().await?;
        app.opens_app().await?;
        app.sees_that("studio has listed its worktrees", |s| {
            s["buttons"].as_array().is_some_and(|buttons| buttons.iter().any(|b| b["label"] == "Worktrees on studio"))
        })
        .await?;
        for theme in ["light", "dark"] {
            screens(&app, &studio, &dir, theme).await?;
        }

        // Save the destructive step until both themes have shown the full list.
        app.clicks("Worktrees on studio").await?;
        app.sees_that("has a fresh tab", |s| s["worktrees"]["listed"] == true).await?;
        app.clicks("Select redesign").await?;
        app.clicks("Select links").await?;
        app.clicks("Select ready").await?;
        app.clicks("Review cleanup").await?;
        app.sees_that("sees the review", |s| s["worktrees"]["batch"]["phase"] == "review").await?;
        app.clicks("Remove 3 worktrees").await?;
        app.sees_that("sees the verified results", |s| s["worktrees"]["batch"]["removed"] == 3).await?;
        shot(&app, &dir, "results", "dark").await
    })
}

static WORKTREES_SHOTS: Scenario = Scenario {
    id: "S-964",
    name: "worktrees_shots",
    tags: &["app"],
    story: "shots of the worktrees tab's cards, the worktrees icon and Clean up's dialog, for the owner",
    run: worktrees_shots,
};

/// The worktrees tab's screens, as shots in `$YORI_SHOTS`
/// for the owner. Never committed; by hand: `YORI_SHOTS=<dir> cargo nextest run --run-ignored only -E 'package(yori-app-scenarios) & test(worktrees_shots::)'`.
#[test]
#[ignore = "takes shots for the owner, by hand"]
fn worktrees_shots_for_the_owner() {
    if !app_windows() {
        return;
    }
    let root = report_root("worktrees-shots");
    let o = run_with(&WORKTREES_SHOTS, RunOptions { timeout: Duration::from_secs(180), ..options(&root) });
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}
