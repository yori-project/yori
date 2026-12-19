//! The sizes on a machine's worktree cards in the app (S-121): told by its
//! daemon once measured, with nothing asked for them, and what the cards are
//! ordered by. The daemon's part is `worktrees.rs`.

use super::worktrees_app::{row, sidebar_count};
use crate::prelude::*;

/// A repository `src/<name>` with one commit, made from anywhere.
fn repository(name: &str) -> String {
    let commit = format!("$G init -q && echo {name} > f && $G add -A && $G commit -q -m first");
    format!("mkdir -p \"$HOME/src/{name}\" && cd \"$HOME/src/{name}\" && {commit}")
}

/// A linked worktree `trees/<tree>` of the repository git is in, on a
/// new branch of that name.
fn worktree(tree: &str) -> String {
    format!("$G worktree add -q -b {tree} \"$HOME/trees/{tree}\"")
}

/// `bytes` of build output in the worktree `trees/<tree>`: nothing a
/// file system could store in less.
fn fill(tree: &str, bytes: u32) -> String {
    let out = format!("\"$HOME/trees/{tree}/target\"");
    format!("mkdir -p {out} && head -c {bytes} /dev/urandom > {out}/out")
}

/// Each row of the tab's list, as its kind and name.
fn listed(state: &serde_json::Value) -> Vec<String> {
    let rows = state["worktrees"]["rows"].as_array().cloned().unwrap_or_default();
    let word = |row: &serde_json::Value, key: &str| row[key].as_str().unwrap_or_default().to_string();
    rows.iter().map(|row| format!("{} {}", word(row, "kind"), word(row, "name"))).collect()
}

/// S-121: a worktree's size on disk shows after "measuring…", from the daemon's second answer with nothing asked again; a main checkout and a repository without linked worktrees are never listed; the biggest come first.
#[scenario(id = "S-121", tags = ["worktrees", "app"])]
async fn the_cards_say_their_sizes_once_measured_the_biggest_first(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let alice = w.person("alice").owner_on(&studio).await?;
    // `src/api` with a small worktree and one holding 2 MB of build
    // output; `src/lib` with a small one and one holding 5 MB; `src/web` with none.
    let api =
        format!("{} && {} && {} && {}", repository("api"), worktree("small"), worktree("big"), fill("big", 2_000_000));
    let lib = format!(
        "{} && echo target/ >> .git/info/exclude && {} && {} && {}",
        repository("lib"),
        worktree("tiny"),
        worktree("huge"),
        fill("huge", 5_000_000)
    );
    alice.sets_up_repositories(&studio, &format!("{api}\n{lib}\n{}", repository("web"))).await?;

    // Her app there asks once, as it reaches studio, for the icon's
    // count: the cards' sizes come from the list studio then sends by
    // itself, with nothing asked for them.
    let app = w.person("alice").on(&studio).sized(1280, 800).app().await?;
    app.opens_app().await?;
    let at = studio.clone();
    app.sees_that("sees the worktrees icon on studio's row, counting 4", move |s| sidebar_count(s, &at) == 4).await?;
    app.clicks("Worktrees on studio").await?;
    app.sees_that("sees each card's size, from the list studio sent again by itself", |s| {
        let words = |name: &str| row(s, name).map(|r| r["size_words"].clone());
        let small = row(s, "small").and_then(|r| r["size"].as_u64());
        // One list came again unasked: its first coming lacked the
        // sizes, and each card said "measuring…".
        s["worktrees"]["measured"] == 1
            && words("huge") == Some("5 MB".into())
            && words("big") == Some("2 MB".into())
            && small.is_some_and(|bytes| bytes < 1_000_000)
    })
    .await?;
    // The biggest first: lib, with the most on disk, then api, its
    // bigger worktree first; never a main checkout, nor web, which has
    // no linked worktree.
    app.sees_that("sees lib's card first, then api's by size, and nothing of web or the main checkouts", |s| {
        let rows = &s["worktrees"]["rows"];
        listed(s)
            == ["repository lib", "worktree huge", "worktree tiny", "repository api", "worktree big", "worktree small"]
            && rows[0]["words"] == "2 worktrees · 5 MB"
            && rows[3]["worktrees"] == 2
    })
    .await?;
    app.clicks("Select huge").await?;
    app.clicks("Review cleanup").await?;
    app.sees_that("can remove the largest worktree", |s| s["worktrees"]["batch"]["phase"] == "review").await?;
    app.clicks("Remove 1 worktree").await?;
    app.sees_that("sees the estimated saving and lib stays first after cleanup", |s| {
        s["worktrees"]["batch"]["removed"] == 1
            && s["worktrees"]["batch"]["result"] == "1 of 1 removed · about 5 MB freed"
            && row(s, "tiny").is_some_and(|r| r["size"].is_u64())
            && listed(s) == ["repository lib", "worktree tiny", "repository api", "worktree big", "worktree small"]
    })
    .await?;
    Ok(())
}
