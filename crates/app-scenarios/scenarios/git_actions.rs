//! The stories of the changes view's git menu: S-111 to
//! S-113. Alice, in the app on her laptop, works in studio's `web`
//! repository, whose remote is a bare repository in studio's own scratch
//! home (`file://`): nothing here reaches a network. Bob, studio's
//! owner at its command line, sets the story up and checks what git has.

use super::app::{cd, has_a_repository};
use crate::prelude::*;
use anyhow::ensure;
use serde_json::{Value, json};
use yori_scenario::Run;

/// The author of every commit a story makes at the command line.
const AUTHOR: &str = "export GIT_AUTHOR_NAME=bob GIT_AUTHOR_EMAIL=bob@example.invalid GIT_COMMITTER_NAME=bob \
                      GIT_COMMITTER_EMAIL=bob@example.invalid";

/// Bob runs `script` in studio's home with `sh`, and it must work.
async fn sh(bob: &Person, studio: &Machine, script: &str) -> Result<Run> {
    let run = bob.runs(studio, &["/bin/sh", "-c", &format!("{AUTHOR} && {script}")]).await?;
    bob.sees_it_exit_with(&run, 0).await?;
    Ok(run)
}

/// Studio with the `web` repository, a bare remote `web.git` beside it
/// as `origin` (nothing pushed yet), and a terminal of Bob's in it; Alice
/// with the app open on her laptop, `web`'s changes view shown and read.
async fn alice_at_webs_changes(w: &mut World) -> Result<(Person, Person, Machine)> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &studio).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    has_a_repository(&bob, &studio, "web").await?;
    sh(&bob, &studio, "git init -q --bare -b main web.git && git -C web remote add origin \"file://$HOME/web.git\"")
        .await?;
    let t = bob.start(&studio, "web", Program::Shell).await?;
    bob.attach(&t).await?;
    bob.types(&t, &format!("{}\r", cd("\"$HOME/web\""))).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    alice.sees_pane_bar(&t, Some("main"), Some((0, 0))).await?;
    alice.does("changes.open", &[]).await?;
    alice.sees_that("sees web's changes read", |s| s["changes"]["branch"] == "main").await?;
    Ok((alice, bob, studio))
}

/// The view is read again as the window gaining focus reads it.
async fn reads_again(alice: &Person) -> Result<()> {
    alice.focuses_window(false).await?;
    alice.focuses_window(true).await
}

/// The row labelled `label` among `items` (a menu's, or a submenu's).
fn row<'a>(items: &'a Value, label: &str) -> Option<&'a Value> {
    items.as_array()?.iter().find(|r| r["label"] == label)
}

/// S-111: publish, push, pull, fetch and sync from the changes view
/// against a bare remote; a remote that can't be reached fails, says why
/// and runs in a terminal.
#[scenario(id = "S-111", tags = ["app", "network"])]
async fn publish_push_pull_fetch_and_sync_from_the_changes_view(w: &mut World) -> Result<()> {
    let (alice, bob, studio) = alice_at_webs_changes(w).await?;
    // No upstream yet: the sync button publishes, and Pull says why it can't.
    alice
        .sees_that("sees Publish branch, and Pull dimmed for want of an upstream", |s| {
            let c = &s["changes"];
            let pull = row(&c["menu"]["items"], "Pull");
            c["sync"]["label"] == "Publish branch"
                && c["sync"]["runs"] == json!(["publish"])
                && pull.is_some_and(|p| p["dimmed"] == true && p["reason"] == "main has no upstream to pull from")
        })
        .await?;
    alice.clicks("Sync").await?;
    alice.sees_git_outcome(true, "Published main to origin").await?;
    alice
        .sees_that("sees main level with origin/main", |s| {
            let c = &s["changes"];
            c["upstream"] == "origin/main" && c["sync"]["label"] == "↓0 ↑0" && c["sync"]["runs"][0] == "fetch"
        })
        .await?;
    // Someone else pushes: a fetch (the sync button's, with nothing either
    // way) shows it, and Pull from the menu brings it.
    let other = "git clone -q \"file://$HOME/web.git\" other && cd other && echo theirs > theirs.txt && \
                 git add theirs.txt && git commit -qm theirs && git push -q";
    sh(&bob, &studio, other).await?;
    alice.clicks("Sync").await?;
    alice.sees_git_outcome(true, "Fetched").await?;
    alice.sees_that("sees main one behind", |s| s["changes"]["sync"]["label"] == "↓1 ↑0").await?;
    alice.picks_from_the_git_menu(&["Pull"]).await?;
    alice.sees_git_outcome(true, "Pulled").await?;
    let pulled = sh(&bob, &studio, "cat web/theirs.txt").await?;
    bob.was_shown(&pulled, "theirs").await?;
    // Her own commit, pushed with `git.push`.
    sh(&bob, &studio, "cd web && echo mine >> notes.txt").await?;
    reads_again(&alice).await?;
    alice.sees_that("sees notes.txt changed", |s| s["changes"]["selected"] == "notes.txt").await?;
    alice.does("changes.stage-file", &["notes.txt"]).await?;
    alice.commits("mine").await?;
    alice.sees_that("sees main one ahead", |s| s["changes"]["sync"]["label"] == "↓0 ↑1").await?;
    alice.does("git.push", &[]).await?;
    alice.sees_git_outcome(true, "Pushed").await?;
    let log = sh(&bob, &studio, "git -C web.git log -1 --format=%s main").await?;
    bob.was_shown(&log, "mine").await?;
    // Both sides move: the push is refused ("pull first"), and the sync
    // button's pull, fast-forward only, fails and no push follows it.
    let both = "cd other && git pull -q && echo more > more.txt && git add more.txt && git commit -qm more && \
                git push -q && cd ../web && echo again >> old.txt && git commit -qam again";
    sh(&bob, &studio, both).await?;
    reads_again(&alice).await?;
    alice.sees_that("sees main one ahead again", |s| s["changes"]["sync"]["label"] == "↓0 ↑1").await?;
    alice.clicks("Sync").await?;
    let refused = alice.sees_git_outcome(false, "pull first").await?;
    ensure!(refused["run_in_terminal"] == json!(["git", "push"]), "{refused}");
    alice.does("git.fetch", &[]).await?;
    alice
        .sees_that("sees main one behind and one ahead", |s| {
            let sync = &s["changes"]["sync"];
            sync["label"] == "↓1 ↑1" && sync["runs"] == json!(["pull", "push"])
        })
        .await?;
    alice.does("git.sync", &[]).await?;
    let diverged = alice.sees_git_outcome(false, "").await?;
    ensure!(diverged["run_in_terminal"] == json!(["git", "pull", "--ff-only"]), "{diverged}");
    let log = sh(&bob, &studio, "git -C web.git log -1 --format=%s main").await?;
    bob.was_shown(&log, "more").await?;
    // A remote that can't be reached (a closed port on this machine):
    // git's reason, and the same command in a terminal of web's session.
    sh(&bob, &studio, "git -C web remote set-url origin ssh://git@127.0.0.1:1/web.git").await?;
    alice.does("git.fetch", &[]).await?;
    let failed = alice.sees_git_outcome(false, "").await?;
    ensure!(failed["run_in_terminal"] == json!(["git", "fetch"]), "{failed}");
    ensure!(failed["text"].as_str().is_some_and(|t| !t.is_empty()), "git's reason is said: {failed}");
    alice.clicks("Run in a terminal").await?;
    alice
        .sees_that("sees git fetch fail in a new terminal in web, a shell after it", |s| {
            let panes = s["panes"].as_array().cloned().unwrap_or_default();
            s["changes"]["outcome"].is_null()
                && panes.iter().any(|p| {
                    let rows = p["rows"].as_array().cloned().unwrap_or_default();
                    p["bar"]["folder"].as_str().is_some_and(|f| f.ends_with("web"))
                        && rows.iter().any(|r| r.as_str().is_some_and(|r| r.contains("fatal:")))
                })
        })
        .await?;
    Ok(())
}

/// S-112: stash, stash with new files, apply, pop and drop from the git
/// menu; a pop that conflicts lists its conflicts and keeps the stash.
#[scenario(id = "S-112", tags = ["app", "network"])]
async fn stashes_from_the_git_menu(w: &mut World) -> Result<()> {
    let (alice, bob, studio) = alice_at_webs_changes(w).await?;
    alice
        .sees_that("sees Stash dimmed with nothing to stash", |s| {
            let stash = row(&s["changes"]["menu"]["items"], "Stash").map(|r| &r["items"]);
            stash.and_then(|rows| row(rows, "Stash")).is_some_and(|r| r["reason"] == "there's nothing to stash")
                && stash.and_then(|rows| row(rows, "Pop latest")).is_some_and(|r| r["reason"] == "there are no stashes")
        })
        .await?;
    sh(&bob, &studio, "cd web && echo wip >> notes.txt && echo new > new.txt").await?;
    reads_again(&alice).await?;
    alice
        .sees_that("sees two changed files", |s| s["changes"]["files"].as_array().is_some_and(|f| f.len() == 2))
        .await?;
    // Stash, from the menu, with a message typed in the field under the header.
    alice.picks_from_the_git_menu(&["Stash ▸", "Stash"]).await?;
    alice.types_in_the_git_menu("half a fix").await?;
    alice.sees_that("sees the message typed", |s| s["changes"]["field"]["text"] == "half a fix").await?;
    alice.presses("Enter").await?;
    alice.sees_git_outcome(true, "Stashed").await?;
    alice
        .sees_that("sees the stash listed, and only the new file left", |s| {
            let c = &s["changes"];
            let files = c["files"].as_array().cloned().unwrap_or_default();
            c["stashes"][0]["subject"].as_str().is_some_and(|m| m.ends_with("half a fix"))
                && files.len() == 1
                && files[0]["path"] == "new.txt"
        })
        .await?;
    // New files too.
    alice.does("git.stash-all", &[]).await?;
    alice.sees_git_outcome(true, "Stashed").await?;
    alice
        .sees_that("sees two stashes and nothing changed", |s| {
            let c = &s["changes"];
            c["stashes"].as_array().is_some_and(|s| s.len() == 2) && c["files"].as_array().is_some_and(Vec::is_empty)
        })
        .await?;
    // Apply the older one: it stays listed.
    alice.does("git.stash-apply", &["1"]).await?;
    alice.sees_git_outcome(true, "Applied stash@{1}").await?;
    alice
        .sees_that("sees notes.txt changed again, both stashes kept", |s| {
            let c = &s["changes"];
            c["selected"] == "notes.txt" && c["stashes"].as_array().is_some_and(|s| s.len() == 2)
        })
        .await?;
    // Drop the newest, picked from the list, asked first.
    alice.picks_from_the_git_menu(&["Stash ▸", "Drop…"]).await?;
    alice
        .sees_that("sees the picker list both stashes", |s| {
            let p = &s["changes"]["picker"];
            p["purpose"] == "stash-drop" && p["items"].as_array().is_some_and(|i| i.len() == 2)
        })
        .await?;
    alice.presses("Enter").await?;
    alice
        .sees_that("is asked before the drop", |s| s["prompt"]["text"] == "Drop stash@{0}? It can't be got back here.")
        .await?;
    alice.clicks("Drop stash").await?;
    alice.sees_git_outcome(true, "Dropped stash@{0}").await?;
    alice
        .sees_that("sees one stash left", |s| s["changes"]["stashes"].as_array().is_some_and(|s| s.len() == 1))
        .await?;
    // The line the stash adds is taken by another commit: popping it
    // conflicts, the conflict is listed, and the stash is kept.
    sh(&bob, &studio, "cd web && git checkout -q -- notes.txt && echo theirs >> notes.txt && git commit -qam theirs")
        .await?;
    reads_again(&alice).await?;
    alice.sees_that("sees nothing changed", |s| s["changes"]["files"].as_array().is_some_and(Vec::is_empty)).await?;
    alice.picks_from_the_git_menu(&["Stash ▸", "Pop latest"]).await?;
    alice.sees_git_outcome(false, "stash@{0} applied with conflicts in 1 file: the stash is kept").await?;
    alice
        .sees_that("sees the conflict listed above Staged, the stash kept, no commit until it is resolved", |s| {
            let c = &s["changes"];
            c["conflicts"] == 1
                && c["files"][0]["path"] == "notes.txt"
                && c["files"][0]["list"] == "conflicts"
                && c["commit"] == "Resolve 1 conflict first"
                && c["stashes"].as_array().is_some_and(|s| s.len() == 1)
        })
        .await?;
    alice.is_refused_doing("changes.commit", &["too soon"], "Resolve 1 conflict first").await?;
    // Its checkbox stages it whole, which marks it resolved.
    alice.clicks("Mark notes.txt resolved").await?;
    alice
        .sees_that("sees notes.txt staged and no conflict", |s| {
            let c = &s["changes"];
            c["conflicts"] == 0 && c["files"][0]["path"] == "notes.txt" && c["files"][0]["list"] == "staged"
        })
        .await?;
    let unmerged = sh(&bob, &studio, "cd web && git diff --name-only --diff-filter=U | wc -l").await?;
    bob.was_shown(&unmerged, "0").await?;
    Ok(())
}

/// S-113: rename, delete and merge a branch, amend and undo the last
/// commit; a pushed commit can't be amended, a merge commit can't be
/// undone, a conflicting merge changes nothing.
#[scenario(id = "S-113", tags = ["app", "network"])]
async fn branches_and_the_last_commit_from_the_git_menu(w: &mut World) -> Result<()> {
    let (alice, bob, studio) = alice_at_webs_changes(w).await?;
    // main is published; `feature` is one commit past it, `old` is where
    // it is, and `clash` changes the line main's last commit changed.
    let branches = "cd web && git push -q -u origin main && git branch old && git switch -q -c feature && \
                    echo f > f.txt && git add f.txt && git commit -qm 'add f' && git switch -q -c clash main~1 && \
                    echo five >> notes.txt && git commit -qam five && git switch -q -c aside main~1 && \
                    echo a > aside.txt && git add aside.txt && git commit -qm aside && git switch -q main";
    sh(&bob, &studio, branches).await?;
    reads_again(&alice).await?;
    // A commit on the upstream can't be amended or undone.
    alice
        .sees_that("sees Amend dimmed: the last commit is on origin/main", |s| {
            let commit = row(&s["changes"]["menu"]["items"], "Commit").map(|r| &r["items"]);
            let amend = commit.and_then(|rows| row(rows, "Amend last commit"));
            amend.is_some_and(|r| r["reason"].as_str().is_some_and(|why| why.ends_with("would need a force push")))
        })
        .await?;
    alice.is_refused_doing("changes.amend", &[], "is on origin/main").await?;
    alice.is_refused_doing("changes.undo-commit", &[], "is on origin/main").await?;
    // Merge feature (a fast-forward), then undo its commit: its changes
    // stay staged and its message is back in the field.
    alice.does("git.merge", &["feature"]).await?;
    alice.sees_git_outcome(true, "Merged feature").await?;
    alice.sees_that("sees main one ahead", |s| s["changes"]["ahead"] == 1).await?;
    alice.does("changes.undo-commit", &[]).await?;
    alice.sees_git_outcome(true, "Undid the last commit").await?;
    alice
        .sees_that("sees f.txt staged and its message in the field", |s| {
            let c = &s["changes"];
            c["message"] == "add f" && c["files"][0]["path"] == "f.txt" && c["files"][0]["list"] == "staged"
        })
        .await?;
    alice.commits("add f").await?;
    // Amend: what is staged joins the last commit, its message kept.
    sh(&bob, &studio, "cd web && echo more >> f.txt").await?;
    reads_again(&alice).await?;
    alice.sees_that("sees f.txt changed", |s| s["changes"]["files"][0]["list"] == "not-staged").await?;
    alice.does("changes.stage-file", &["f.txt"]).await?;
    alice.sees_that("sees f.txt staged", |s| s["changes"]["files"][0]["list"] == "staged").await?;
    alice.picks_from_the_git_menu(&["Commit ▸", "Amend last commit"]).await?;
    alice.sees_git_outcome(true, "Amended").await?;
    let amended = sh(&bob, &studio, "cd web && git log -1 --format=%s && git show --format= --numstat HEAD").await?;
    bob.was_shown(&amended, "add f").await?;
    bob.was_shown(&amended, "2\t0\tf.txt").await?;
    // Rename the branch, in the field under the header.
    alice.picks_from_the_git_menu(&["Branch ▸", "Rename branch…"]).await?;
    alice.sees_that("sees the field with the branch's name", |s| s["changes"]["field"]["text"] == "main").await?;
    for _ in 0..4 {
        alice.presses("Backspace").await?;
    }
    alice.types_in_the_git_menu("trunk").await?;
    alice.presses("Enter").await?;
    alice.sees_git_outcome(true, "Renamed to trunk").await?;
    alice.sees_that("sees the branch is trunk", |s| s["changes"]["branch"] == "trunk").await?;
    // Delete: a merged branch goes; an unmerged one is refused in git's words.
    alice.does("git.delete-branch", &["old"]).await?;
    alice.sees_git_outcome(true, "Deleted old").await?;
    alice.does("git.delete-branch", &["clash"]).await?;
    alice.sees_git_outcome(false, "not fully merged").await?;
    let left = sh(&bob, &studio, "cd web && git branch --format='%(refname:short)' | tr '\\n' ' '").await?;
    bob.was_shown(&left, "aside clash feature trunk").await?;
    // A merge that conflicts, picked from the list, is undone at once.
    alice.picks_from_the_git_menu(&["Branch ▸", "Merge into current…"]).await?;
    alice.sees_that("sees the branches listed", |s| s["changes"]["picker"]["listed"] == true).await?;
    alice.types_in_the_git_menu("clash").await?;
    alice.sees_that("sees clash picked", |s| s["changes"]["picker"]["items"][0]["value"] == "clash").await?;
    alice.presses("Enter").await?;
    let conflict = alice.sees_git_outcome(false, "merging clash conflicts in 1 file").await?;
    ensure!(conflict["run_in_terminal"] == json!(["git", "merge", "--no-edit", "clash"]), "{conflict}");
    alice.sees_that("sees no conflict left", |s| s["changes"]["conflicts"] == 0).await?;
    let state = sh(&bob, &studio, "cd web && git status --porcelain | wc -l && test ! -e .git/MERGE_HEAD").await?;
    bob.was_shown(&state, "0").await?;
    // A merge that makes a merge commit: that commit isn't undone here.
    alice.does("git.merge", &["aside"]).await?;
    alice.sees_git_outcome(true, "Merged aside").await?;
    alice.is_refused_doing("changes.undo-commit", &[], "is a merge commit: it can't be undone here").await?;
    Ok(())
}
