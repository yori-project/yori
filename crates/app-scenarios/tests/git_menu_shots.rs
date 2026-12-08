//! Shots of the git menu's screens, which have no board,
//! for the owner: the menu, a submenu, a picker, the field a stash's
//! message is typed in, a failure with "Run in a terminal", and the
//! conflicts list. By hand, into `$YORI_SHOTS`:
//! `YORI_SHOTS=<dir> cargo nextest run --workspace --run-ignored only -E 'package(yori-app-scenarios) & test(git_menu_shots)'`.

use crate::app::{app_windows, cd, options, report_root};
use crate::run_with;
use std::path::PathBuf;
use std::time::Duration;
use yori_app_scenarios::prelude::*;
use yori_scenario::{RunOptions, Scenario, ScenarioFuture};

/// `web` on studio, published to a bare remote in studio's own home, with
/// a stash that adds a line to `notes.txt` where a later commit adds
/// another (so popping it conflicts), a changed file and a new one.
const REPOSITORY: &str = "export GIT_AUTHOR_NAME=alice GIT_AUTHOR_EMAIL=alice@example.invalid \
     GIT_COMMITTER_NAME=alice GIT_COMMITTER_EMAIL=alice@example.invalid && \
     git init -q --bare -b main web.git && mkdir web && cd web && git init -q -b main && \
     printf 'one\\ntwo\\nthree\\n' > notes.txt && printf 'old\\n' > old.txt && git add -A && git commit -qm first && \
     git remote add origin \"file://$HOME/web.git\" && git push -q -u origin main && git branch fix/strip && \
     echo wip >> notes.txt && git stash push -q -m 'half a fix' && echo local >> notes.txt && \
     git commit -qam 'a local commit' && echo more >> old.txt && echo new > new.txt";

/// The remote can't be reached any more: a closed port on this machine.
const UNREACHABLE: &str = "cd web && git remote set-url origin ssh://git@127.0.0.1:1/web.git";

fn git_menu_shots(w: &mut World) -> ScenarioFuture<'_> {
    Box::pin(async move {
        let dir = PathBuf::from(std::env::var("YORI_SHOTS").map_err(|_| anyhow::anyhow!("set YORI_SHOTS"))?);
        let laptop = w.machine("laptop").await?;
        let studio = w.machine("studio").await?;
        w.pairs(&laptop, &studio).await?;
        let bob = w.person("bob").owner_on(&studio).await?;
        let made = bob.runs(&studio, &["/bin/sh", "-c", REPOSITORY]).await?;
        bob.sees_it_exit_with(&made, 0).await?;
        let t = bob.start(&studio, "web", Program::Shell).await?;
        bob.attach(&t).await?;
        bob.types(&t, &format!("{} && echo in-web\r", cd("\"$HOME/web\""))).await?;
        bob.sees(&t, "in-web").await?;

        let alice = w.person("alice").on(&laptop).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&studio, MachineState::Direct).await?;
        alice.opens_session(&t).await?;
        alice.does("changes.open", &[]).await?;
        alice
            .sees_that("sees one stash and main one ahead", |s| {
                s["changes"]["stashes"].as_array().is_some_and(|s| s.len() == 1)
                    && s["changes"]["sync"]["label"] == "↓0 ↑1"
            })
            .await?;
        // The menu, a submenu, a picker, the field.
        alice.clicks("Git menu").await?;
        alice.sees_that("sees the menu", |s| s["changes"]["menu"]["open"] == true).await?;
        alice.takes_a_shot(&dir.join("git-menu.png"), None).await?;
        alice.clicks("Stash ▸").await?;
        alice.sees_that("sees Stash ▸ open", |s| s["changes"]["menu"]["submenu"] == "stash").await?;
        alice.takes_a_shot(&dir.join("git-menu-stash.png"), None).await?;
        alice.clicks("Apply…").await?;
        alice
            .sees_that("sees the stashes to pick from", |s| s["changes"]["picker"]["purpose"] == "stash-apply")
            .await?;
        alice.takes_a_shot(&dir.join("git-menu-stash-picker.png"), None).await?;
        alice.presses("Escape").await?;
        alice.picks_from_the_git_menu(&["Branch ▸", "Merge into current…"]).await?;
        alice.sees_that("sees the branches to merge", |s| s["changes"]["picker"]["listed"] == true).await?;
        alice.takes_a_shot(&dir.join("git-menu-merge-picker.png"), None).await?;
        alice.presses("Escape").await?;
        alice.picks_from_the_git_menu(&["Stash ▸", "Stash including new files"]).await?;
        alice.types_in_the_git_menu("before the review").await?;
        alice.sees_that("sees the message typed", |s| s["changes"]["field"]["text"] == "before the review").await?;
        alice.takes_a_shot(&dir.join("git-menu-stash-message.png"), None).await?;
        alice.presses("Escape").await?;
        // A dimmed row: the last commit, once pushed, can't be amended.
        alice.does("git.push", &[]).await?;
        alice.sees_git_outcome(true, "Pushed").await?;
        alice.picks_from_the_git_menu(&["Commit ▸"]).await?;
        alice.sees_that("sees Commit ▸ open", |s| s["changes"]["menu"]["submenu"] == "commit").await?;
        alice.takes_a_shot(&dir.join("git-menu-dimmed.png"), None).await?;
        alice.presses("Escape").await?;
        alice.presses("Escape").await?;
        // A pop that conflicts: the conflicts list.
        alice.does("git.stash-pop", &[]).await?;
        alice.sees_git_outcome(false, "applied with conflicts in 1 file").await?;
        alice.sees_that("sees the conflict listed", |s| s["changes"]["conflicts"] == 1).await?;
        alice.takes_a_shot(&dir.join("git-menu-conflicts.png"), None).await?;
        // A fetch that fails, with Run in a terminal.
        let cut = bob.runs(&studio, &["/bin/sh", "-c", UNREACHABLE]).await?;
        bob.sees_it_exit_with(&cut, 0).await?;
        alice.does("git.fetch", &[]).await?;
        alice.sees_git_outcome(false, "").await?;
        alice.takes_a_shot(&dir.join("git-menu-failure.png"), None).await?;
        Ok(())
    })
}

static GIT_MENU_SHOTS: Scenario = Scenario {
    id: "S-964",
    name: "git_menu_shots",
    tags: &["app"],
    story: "shots of the git menu, its submenus, pickers and field, a failure and the conflicts list, for the owner",
    run: git_menu_shots,
};

/// The git menu's screens with no board, as shots in
/// `$YORI_SHOTS` for the owner.
#[test]
#[ignore = "takes shots for the owner, by hand"]
fn git_menu_shots_for_the_owner() {
    if !app_windows() {
        return;
    }
    let root = report_root("git-menu-shots");
    let o = run_with(&GIT_MENU_SHOTS, RunOptions { timeout: Duration::from_secs(180), ..options(&root) });
    let _ = std::fs::remove_dir_all(&root);
    assert!(o.passed, "{}\n{}", o.failure.as_deref().unwrap_or(""), o.story);
}
