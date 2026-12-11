//! S-148: the changes view's Discard: a hunk, a new file, a deleted file,
//! a partially staged file, and a file changed while the question is open.

use super::webs_changes::{Story, listed, not_staged, not_staged_file, settled};
use crate::prelude::*;
use serde_json::Value;

/// A file with two hunks, a partially staged file, a deleted file, a new
/// file, and a file Bob will edit after Alice's read.
const SETUP: &str = "seq 1 20 > two.txt && printf 'a\\nb\\nc\\n' > partial.txt && printf 'doomed\\n' > doomed.txt && \
                     printf 'stale\\n' > stale.txt && git add -A && git commit -qm files && \
                     sed -i -e 's/^2$/two/' -e 's/^19$/nineteen/' two.txt && \
                     printf 'staged\\n' >> partial.txt && git add partial.txt && printf 'not staged\\n' >> partial.txt && \
                     rm doomed.txt && printf 'new\\n' > fresh.txt && printf 'alice\\n' >> stale.txt";

/// S-148: Discard asks first, then discards a hunk or a file's changes or
/// deletes a new file, keeping a file's staged part; restoring a deleted
/// file asks nothing; a file changed since it was read is refused and
/// left as it is.
#[scenario(id = "S-148", tags = ["app", "network"])]
async fn discard_asks_first_and_throws_away_only_what_was_read(w: &mut World) -> Result<()> {
    let story = Story::begin(w, SETUP).await?;
    story.alice.sees_that("sees each file's Discard", each_files_discard).await?;
    discards_one_hunk_of_two(&story).await?;
    cancel_keeps_a_new_file(&story).await?;
    deletes_a_new_file(&story).await?;
    restores_a_deleted_file_unasked(&story).await?;
    keeps_a_files_staged_part(&story).await?;
    refuses_a_file_changed_while_asking(&story).await
}

/// Each not-staged file's Discard is its kind's; no staged file has one.
fn each_files_discard(s: &Value) -> bool {
    let label = |path: &str| not_staged_file(s, path).map(|f| f["discard"]["label"].clone());
    let staged = s["changes"]["files"].as_array().cloned().unwrap_or_default();
    label("two.txt") == Some("Discard changes".into())
        && label("fresh.txt") == Some("Delete file".into())
        && label("doomed.txt") == Some("Restore file".into())
        && staged.iter().filter(|f| f["list"] == "staged").all(|f| f["discard"].is_null())
}

/// The first hunk of two.txt goes after the question; the second stays.
async fn discards_one_hunk_of_two(story: &Story) -> Result<()> {
    let alice = &story.alice;
    alice.clicks("two.txt").await?;
    alice.sees_that("sees two.txt shown", |s| s["changes"]["selected"] == "two.txt").await?;
    alice.clicks_while_pointing_at("Stage hunk", "Discard hunk").await?;
    story.alice_is_asked("Discard this hunk of two.txt? This can't be undone.").await?;
    alice.clicks("Discard hunk").await?;
    let one_left = |s: &Value| settled(s) && not_staged_file(s, "two.txt").is_some_and(|f| f["hunks"] == 1);
    alice.sees_that("sees one hunk of two.txt left", one_left).await?;
    story.bob_sees("sed -n '2p;19p' two.txt | tr '\\n' ,", "2,nineteen,").await
}

/// What Delete file asks of fresh.txt.
const DELETE_FRESH: &str = "Delete fresh.txt? It was never committed, so this can't be undone.";

/// Cancel on Delete file keeps fresh.txt.
async fn cancel_keeps_a_new_file(story: &Story) -> Result<()> {
    let alice = &story.alice;
    alice.clicks_while_pointing_at("fresh.txt", "Delete file").await?;
    story.alice_is_asked(DELETE_FRESH).await?;
    alice.clicks("Cancel").await?;
    alice.sees_that("sees the question gone", |s| s["prompt"].is_null()).await?;
    story.bob_runs("test -f fresh.txt").await
}

/// Confirming Delete file deletes fresh.txt.
async fn deletes_a_new_file(story: &Story) -> Result<()> {
    let alice = &story.alice;
    alice.clicks_while_pointing_at("fresh.txt", "Delete file").await?;
    story.alice_is_asked(DELETE_FRESH).await?;
    alice.clicks("Delete file").await?;
    alice.sees_that("sees fresh.txt gone", |s| settled(s) && !not_staged(s, "fresh.txt")).await?;
    story.bob_runs("test ! -e fresh.txt").await
}

/// Restore file brings doomed.txt back with no question: asked, nothing
/// would run, so the question would stay and the file stay listed.
async fn restores_a_deleted_file_unasked(story: &Story) -> Result<()> {
    story.alice.clicks_while_pointing_at("doomed.txt", "Restore file").await?;
    let back = |s: &Value| settled(s) && s["prompt"].is_null() && !not_staged(s, "doomed.txt");
    story.alice.sees_that("sees doomed.txt back, unasked", back).await?;
    story.bob_sees("cat doomed.txt", "doomed").await
}

/// Discard changes on partial.txt leaves its staged part as it was.
async fn keeps_a_files_staged_part(story: &Story) -> Result<()> {
    story.bob_runs("git diff --cached > ../cached.before").await?;
    story.alice.clicks_while_pointing_at("Stage partial.txt", "Discard changes").await?;
    story.alice_is_asked("Discard the changes to partial.txt? This can't be undone.").await?;
    story.alice.clicks("Discard changes").await?;
    let staged_only = |s: &Value| settled(s) && !not_staged(s, "partial.txt") && listed(s, "staged") == ["partial.txt"];
    story.alice.sees_that("sees partial.txt staged only", staged_only).await?;
    story.bob_runs("git diff --cached | cmp -s - ../cached.before && git diff --quiet -- partial.txt").await
}

/// Bob edits stale.txt while Alice's question is open: her discard is
/// refused, naming the file, and his edit stays.
async fn refuses_a_file_changed_while_asking(story: &Story) -> Result<()> {
    story.alice.does("changes.discard-file", &["stale.txt"]).await?;
    story.alice_is_asked("Discard the changes to stale.txt? This can't be undone.").await?;
    story.bob_runs("printf 'bob\\n' >> stale.txt").await?;
    story.alice.clicks("Discard changes").await?;
    let refused = |s: &Value| {
        let said = &s["changes"]["said"];
        settled(s) && said["ok"] == false && said["text"] == "stale.txt changed since it was read: read again"
    };
    story.alice.sees_that("is told stale.txt changed since it was read", refused).await?;
    story.bob_sees("tr '\\n' , < stale.txt", "stale,alice,bob,").await
}
