//! The pane bar on another machine: its folder, branch and changes, with the
//! repositories and folder changes the stories set up (the git action
//! scenarios use them too).

use crate::prelude::*;

/// A repository in `machine`'s scratch home: `git init`, a fixed
/// author and date, two commits. The machine's environment keeps the
/// host's git settings out (`GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`).
pub(crate) async fn has_a_repository(owner: &Person, machine: &Machine, name: &str) -> Result<()> {
    has_a_repository_made_with(owner, machine, name, "git").await
}

/// [`has_a_repository`], made with the git at `git`: on a machine without
/// git (`without("git")`, whose `PATH` has none), the host's, named by its
/// path, so the folder is a repository that machine can't read.
async fn has_a_repository_made_with(owner: &Person, machine: &Machine, name: &str, git: &str) -> Result<()> {
    let script = format!(
        "G={git}; export GIT_AUTHOR_NAME=alice GIT_AUTHOR_EMAIL=alice@example.invalid GIT_COMMITTER_NAME=alice \
         GIT_COMMITTER_EMAIL=alice@example.invalid GIT_AUTHOR_DATE=2026-01-01T00:00:00Z \
         GIT_COMMITTER_DATE=2026-01-01T00:00:00Z && mkdir -p {name} && cd {name} && $G init -q -b main && \
         $G config user.name alice && $G config user.email alice@example.invalid && \
         printf 'one\\ntwo\\nthree\\n' > notes.txt && printf 'old\\n' > old.txt && $G add -A && $G commit -qm first && \
         printf 'four\\n' >> notes.txt && $G commit -qam second && echo made-{name}"
    );
    let run = owner.runs(machine, &["/bin/sh", "-c", &script]).await?;
    owner.sees_it_exit_with(&run, 0).await?;
    Ok(())
}

/// S-057: the pane bar on another machine: icon, folder, branch, diff, no git, narrow.
#[scenario(id = "S-057", tags = ["app", "network"])]
async fn the_pane_bar_on_another_machine(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    // Studio has no git at all: no branch, and no error.
    let studio = w.machine("studio").without("git").await?;
    w.pairs(&laptop, &build).await?;
    w.pairs(&laptop, &studio).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    has_a_repository(&bob, &build, "api").await?;
    let t = bob.start(&build, "agent", Program::Shell).await?;
    bob.attach(&t).await?;
    // A catalog program (its stand-in) running in the repository,
    // with three lines added and one taken away (portable: no `sed -i`).
    // The plain shell reports its folder as a shell set up for it does
    // (OSC 7), which the daemon lists.
    bob.types(
        &t,
        &format!(
            "{} && printf 'a\\nb\\nc\\n' >> notes.txt && tail -n +2 notes.txt > n && mv n notes.txt && yori-fake-agent\r",
            cd("\"$HOME/api\"")
        ),
    )
    .await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    alice
        .sees_that("sees the agent's icon and the folder api on its pane", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| {
                    p["program"] == "yori-fake-agent" && p["folder"].as_str().is_some_and(|f| f.ends_with("api"))
                })
            })
        })
        .await?;
    alice.sees_pane_bar(&t, Some("main"), Some((3, 1))).await?;
    // After a file is edited in the pane the numbers change: its output,
    // once quiet, has it read again.
    // The agent ends first (a Ctrl-C drops what's typed after it until then).
    bob.types(&t, "\x03").await?;
    bob.sees(&t, "fake agent ended").await?;
    alice
        .sees_that("sees the agent's icon go once it has ended", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| p["bar"]["folder"].as_str().is_some_and(|f| f.ends_with("api")))
                    && !p.iter().any(|p| p["program"] == "yori-fake-agent")
            })
        })
        .await?;
    bob.types(&t, "echo more >> notes.txt\r").await?;
    alice.sees_pane_bar(&t, Some("main"), Some((4, 1))).await?;
    // `cd` to a folder that isn't a repository: the branch and diff go.
    bob.types(&t, &format!("{}\r", cd("/"))).await?;
    alice.sees_pane_bar(&t, None, None).await?;
    // On a machine without git, in a repository (made with the host's
    // git, by its path): no branch, no diff, and no error.
    let sam = w.person("sam").owner_on(&studio).await?;
    has_a_repository_made_with(&sam, &studio, "site", "/usr/bin/git").await?;
    let plain = sam.start(&studio, "plain", Program::Shell).await?;
    sam.attach(&plain).await?;
    sam.types(&plain, &format!("{} && ls -a && echo in-site-$((1+1))\r", cd("\"$HOME/site\""))).await?;
    sam.sees(&plain, ".git").await?;
    sam.sees(&plain, "in-site-2").await?;
    alice.opens_session(&plain).await?;
    alice
        .sees_that("sees the folder site and no branch or diff", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| {
                    p["bar"]["folder"].as_str().is_some_and(|f| f.ends_with("site"))
                        && p["bar"]["branch"].is_null()
                        && p["bar"]["diff"].is_null()
                })
            })
        })
        .await?;
    alice.sees_that("is told nothing went wrong", |s| s["message"].is_null()).await?;
    // A narrow pane drops pieces whole in a fixed order, the folder first: back
    // in the repository, split in a 960 px window. The folder is deep in it, so
    // it crowds the bar even shortened to `~/…`.
    bob.types(&t, &format!("mkdir -p \"$HOME/{DEEP}\" && {}\r", cd(&format!("\"$HOME/{DEEP}\"")))).await?;
    alice.opens_session(&t).await?;
    alice.sees_pane_bar(&t, Some("main"), Some((4, 1))).await?;
    alice.splits(&t).await?;
    alice
        .sees_that("sees a narrow pane's bar drop its folder first", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| p["bar"]["dropped"].as_array().is_some_and(|d| d.first() == Some(&"folder".into())))
            })
        })
        .await?;
    Ok(())
}

/// A folder deep in build's `api` repository, long enough to crowd a narrow
/// pane's bar whatever its machine's home is (S-057).
const DEEP: &str = "api/services/the-folder-deep-enough-to-crowd-a-narrow-bar";

/// `cd` to `folder` in a plain shell, reporting it as a shell set up for
/// it does (OSC 7): the daemon lists a terminal's folder from that, else
/// where it started.
pub(crate) fn cd(folder: &str) -> String {
    format!("cd {folder} && printf '\\033]7;file://localhost%s\\007' \"$PWD\"")
}

/// S-058: branch and changes on another machine: switch, read, stage a hunk, commit.
#[scenario(id = "S-058", tags = ["app", "network"])]
async fn branch_and_changes_on_another_machine(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &studio).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    has_a_repository(&bob, &studio, "web").await?;
    let made = bob
        .runs(&studio, &[
            "/bin/sh",
            "-c",
            "cd web && git branch feature && printf 'x\\n' >> notes.txt && git mv old.txt renamed.txt && echo new > new.txt",
        ])
        .await?;
    bob.sees_it_exit_with(&made, 0).await?;
    let t = bob.start(&studio, "web", Program::Shell).await?;
    bob.attach(&t).await?;
    bob.types(&t, &format!("{}\r", cd("\"$HOME/web\""))).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    // She switches branch from the pane bar, told first her changed files come with her.
    alice.switches_branch(&t, "feature").await?;
    alice
        .sees_that("is told her two changed files come with her", |s| {
            s["prompt"]["text"].as_str().is_some_and(|p| p.contains("2 changed files") && p.contains("come with"))
        })
        .await?;
    alice.clicks("Switch branch").await?;
    alice.sees_pane_bar(&t, Some("feature"), Some((1, 0))).await?;
    // The changes view: a modified, a new and a renamed file.
    alice.does("changes.open", &[]).await?;
    alice
        .sees_that("sees notes.txt modified, new.txt new and renamed.txt renamed", |s| {
            let files = s["changes"]["files"].as_array().cloned().unwrap_or_default();
            let has = |path: &str, change: &str| files.iter().any(|f| f["path"] == path && f["change"] == change);
            has("notes.txt", "modified") && has("new.txt", "new") && has("renamed.txt", "renamed")
        })
        .await?;
    alice.stages_hunk("notes.txt", 1).await?;
    alice.commits("one hunk").await?;
    let log = bob.runs(&studio, &["/bin/sh", "-c", "cd web && git log -1 --format=%s"]).await?;
    bob.was_shown(&log, "one hunk").await?;
    alice.sees_pane_bar(&t, Some("feature"), Some((0, 0))).await?;
    Ok(())
}
