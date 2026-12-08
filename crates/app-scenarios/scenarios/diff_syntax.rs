//! Syntax highlighting in the changes view's diff:
//! S-114, with an app person, read from `state`'s `changes.highlight` and
//! `changes.lines` (scenarios.md, "App people"), never from pixels.

use crate::prelude::*;
use serde_json::Value;

/// The repository of S-114 in `web`, each side of `lib.rs` its own text:
/// on `main`, `total` returns 1 inside a block comment that opens at the
/// file's first line, far above the changed line; `feature`'s commit has
/// 2 and no comment; the index has 3, the work tree 4. `big.rs` is over
/// 1 MiB, one line added; `new.py` is new.
const REPOSITORY: &str = r#"export GIT_AUTHOR_NAME=alice GIT_AUTHOR_EMAIL=alice@example.invalid GIT_COMMITTER_NAME=alice \
  GIT_COMMITTER_EMAIL=alice@example.invalid GIT_AUTHOR_DATE=2026-01-01T00:00:00Z GIT_COMMITTER_DATE=2026-01-01T00:00:00Z
set -e
mkdir web && cd web && git init -q -b main
git config user.name alice && git config user.email alice@example.invalid
{
  echo '/* retired'
  for i in 2 3 4 5 6 7 8 9; do echo "const C$i: u32 = $i;"; done
  echo 'fn total() -> u32 { 1 }'
  for i in 11 12 13 14 15 16 17; do echo "const C$i: u32 = $i;"; done
  echo '*/'
  echo 'fn main() {}'
} > lib.rs
yes 'const FILLER: u32 = 1; // padding' | head -n 40000 > big.rs
git add -A && git commit -qm first
git switch -qc feature
sed -i.bak -e 's|^/\* retired|// retired|' -e 's|{ 1 }|{ 2 }|' -e 's|^\*/|// end|' lib.rs && rm lib.rs.bak
git commit -qam second
sed -i.bak -e 's|{ 2 }|{ 3 }|' lib.rs && rm lib.rs.bak && git add lib.rs
sed -i.bak -e 's|{ 3 }|{ 4 }|' lib.rs && rm lib.rs.bak
echo 'fn tail() {}' >> big.rs
printf 'def greet():\n    return "hi"\n' > new.py
echo made-web"#;

/// The diff's line `text` of `kind` (`added`, `removed`, `context`) as
/// `state` lists it, if it is drawn.
fn line<'a>(s: &'a Value, kind: &str, text: &str) -> Option<&'a Value> {
    s["changes"]["lines"].as_array()?.iter().find(|l| l["kind"] == kind && l["text"] == text)
}

/// Whether that line is drawn with `word` in the colour of `role`.
fn coloured(s: &Value, kind: &str, text: &str, word: &str, role: &str) -> bool {
    let roles = line(s, kind, text).and_then(|l| l["roles"].as_array());
    roles.is_some_and(|roles| roles.iter().any(|r| r[0] == word && r[1] == role))
}

/// Whether the file shown is `path` of `list`, its diff highlighted as `state`.
fn shows(s: &Value, list: &str, path: &str, state: &str) -> bool {
    let files = s["changes"]["files"].as_array();
    files.is_some_and(|f| f.iter().any(|f| f["path"] == path && f["list"] == list && f["selected"] == true))
        && s["changes"]["highlight"]["state"] == state
}

/// S-114: the changes view's diff is coloured by each side's whole file; a side over 1 MiB is plain and says so.
#[scenario(id = "S-114", tags = ["app", "network"])]
async fn the_changes_views_diff_is_coloured_by_each_sides_whole_file(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &studio).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    let made = bob.runs(&studio, &["/bin/sh", "-c", REPOSITORY]).await?;
    bob.sees_it_exit_with(&made, 0).await?;
    let t = bob.start(&studio, "web", Program::Shell).await?;
    bob.attach(&t).await?;
    bob.types(&t, "cd \"$HOME/web\" && printf '\\033]7;file://localhost%s\\007' \"$PWD\"\r").await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    alice.sees_pane_bar(&t, Some("feature"), Some((2, 1))).await?;
    alice.does("changes.open", &[]).await?;

    // The first file not staged is over 1 MiB on both sides: plain, and its header says so.
    alice
        .sees_that("sees big.rs plain, said to be over 1 MiB", |s| {
            shows(s, "not-staged", "big.rs", "plain")
                && s["changes"]["highlight"]["notes"] == serde_json::json!(["not highlighted: over 1 MiB"])
                && line(s, "added", "fn tail() {}").is_some_and(|l| l["roles"].is_null())
        })
        .await?;

    // Not staged: the index's blob against the work tree's file.
    alice.does("changes.next-file", &[]).await?;
    alice
        .sees_that("sees lib.rs not staged, the index's line and the work tree's coloured as Rust", |s| {
            shows(s, "not-staged", "lib.rs", "highlighted")
                && s["changes"]["highlight"]["notes"] == serde_json::json!([])
                && coloured(s, "removed", "fn total() -> u32 { 3 }", "fn", "keyword")
                && coloured(s, "added", "fn total() -> u32 { 4 }", "total", "function")
                && coloured(s, "context", "const C9: u32 = 9;", "const", "keyword")
        })
        .await?;

    // A new file has only its new side, the work tree's file.
    alice.does("changes.next-file", &[]).await?;
    alice
        .sees_that("sees new.py coloured as Python", |s| {
            shows(s, "not-staged", "new.py", "highlighted") && coloured(s, "added", "def greet():", "def", "keyword")
        })
        .await?;

    // Staged: HEAD's blob against the index's.
    alice.does("changes.next-file", &[]).await?;
    alice
        .sees_that("sees lib.rs staged, HEAD's line and the index's coloured", |s| {
            shows(s, "staged", "lib.rs", "highlighted")
                && coloured(s, "removed", "fn total() -> u32 { 2 }", "fn", "keyword")
                && coloured(s, "added", "fn total() -> u32 { 3 }", "fn", "keyword")
        })
        .await?;

    // Branch vs main: the merge base's blob against the branch's. Only
    // the old side's whole file says its line is in a comment.
    alice.does("changes.compare", &[]).await?;
    alice
        .sees_that("sees main's line a comment, as its whole file has it, and the branch's as code", |s| {
            shows(s, "branch", "lib.rs", "highlighted")
                && coloured(s, "removed", "fn total() -> u32 { 1 }", "fn total() -> u32 { 1 }", "comment")
                && coloured(s, "added", "fn total() -> u32 { 2 }", "fn", "keyword")
        })
        .await?;
    // Folded unchanged lines, opened later, take the old side's colours.
    alice.clicks("Show 2 unchanged lines").await?;
    alice
        .sees_that("sees the opened lines coloured from the old side", |s| {
            coloured(s, "context", "const C5: u32 = 5;", "const C5: u32 = 5;", "comment")
        })
        .await?;
    Ok(())
}
