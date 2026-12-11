//! S-147: the changes view's Stage all and Unstage all, against a
//! repository with every kind of not-staged file and a conflict.

use super::webs_changes::{STATUS, Story, listed, settled};
use crate::prelude::*;
use serde_json::Value;

/// A merge conflict first (a merge won't start with anything staged),
/// then a modified, a partially staged, a deleted and a new file.
const SETUP: &str = "printf 'base\\n' > clash.txt && printf 'a\\nb\\nc\\n' > partial.txt && \
                     printf 'doomed\\n' > doomed.txt && git add -A && git commit -qm files && \
                     git switch -qc other && printf 'theirs\\n' > clash.txt && git commit -qam theirs && \
                     git switch -q main && printf 'ours\\n' > clash.txt && git commit -qam ours && \
                     { git merge -q other >/dev/null 2>&1; [ -n \"$(git ls-files -u)\" ]; } && \
                     printf 'five\\n' >> notes.txt && printf 'staged\\n' >> partial.txt && git add partial.txt && \
                     printf 'not staged\\n' >> partial.txt && rm doomed.txt && printf 'new\\n' > fresh.txt";

/// The four files Not staged lists.
const FOUR: [&str; 4] = ["doomed.txt", "fresh.txt", "notes.txt", "partial.txt"];

/// S-147: Stage all stages exactly the files listed, leaving a conflict
/// and a file made after the read; Unstage all unstages every staged
/// file and leaves the work tree as it was.
#[scenario(id = "S-147", tags = ["app", "network"])]
async fn stage_all_stages_exactly_the_files_listed(w: &mut World) -> Result<()> {
    let story = Story::begin(w, SETUP).await?;
    stage_all_leaves_a_late_file_and_the_conflict(&story).await?;
    unstage_all_leaves_the_work_tree_as_it_was(&story).await
}

/// Alice sees the four files and the conflict; Bob makes a file after
/// her read; her Stage all stages the four alone.
async fn stage_all_leaves_a_late_file_and_the_conflict(story: &Story) -> Result<()> {
    story.alice.sees_that("sees four files not staged, one staged and the conflict", four_to_stage).await?;
    story.bob_runs("printf 'late\\n' > late.txt").await?;
    story.alice.clicks("Stage all").await?;
    story.alice.sees_that("sees the four staged, the late file read since", four_staged).await?;
    story.bob_sees(STATUS, "?? late.txt,A  fresh.txt,D  doomed.txt,M  notes.txt,M  partial.txt,UU clash.txt,").await
}

/// The four Not staged, partial.txt's staged part, the conflict, and
/// Stage all offered.
fn four_to_stage(s: &Value) -> bool {
    listed(s, "not-staged") == FOUR
        && listed(s, "staged") == ["partial.txt"]
        && listed(s, "conflicts") == ["clash.txt"]
        && s["changes"]["stage_all"].as_object().is_some_and(|b| b["reason"].is_null())
}

/// The four staged, the late file read since, nothing said.
fn four_staged(s: &Value) -> bool {
    settled(s)
        && listed(s, "staged") == FOUR
        && listed(s, "not-staged") == ["late.txt"]
        && s["changes"]["said"].is_null()
}

/// Unstage all, from the git menu: nothing staged, and every file's bytes
/// as before.
async fn unstage_all_leaves_the_work_tree_as_it_was(story: &Story) -> Result<()> {
    story.bob_runs("sha256sum clash.txt fresh.txt late.txt notes.txt partial.txt > ../before.sum").await?;
    story.alice.picks_from_the_git_menu(&["Unstage all"]).await?;
    story
        .alice
        .sees_that("sees nothing staged", |s| {
            settled(s) && listed(s, "staged").is_empty() && s["changes"]["unstage_all"].is_null()
        })
        .await?;
    story.bob_runs("sha256sum -c --quiet ../before.sum && test ! -e doomed.txt").await?;
    story.bob_sees(STATUS, " D doomed.txt, M notes.txt, M partial.txt,?? fresh.txt,?? late.txt,UU clash.txt,").await
}
