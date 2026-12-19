//! A machine's worktrees tab in the app: the
//! worktrees icon on its machine's row, its cards, a worktree's files and
//! diffs, and Clean up, each as the person at the app sees and does it.
//! The daemon's part of S-115, S-117, S-118 and S-121 (what the tab is
//! drawn from) is `worktrees.rs`.
//!
//! Alice owns studio, sets its repositories up at its command line, and
//! uses the app there; Kai only shares a session of hers.

use crate::prelude::*;
use serde_json::Value;

/// A repository `src/api` with one commit (a README, a program and
/// notes), made with the git of `sets_up_repositories` (`$G`).
const API: &str = "mkdir -p src/api/src && cd src/api && $G init -q && echo one > README.md \
                   && echo 'fn main() {}' > src/main.rs && echo old > old.txt && $G add -A && $G commit -q -m first";

/// The tab's card of the worktree whose folder is called `name`.
pub(super) fn row<'a>(state: &'a Value, name: &str) -> Option<&'a Value> {
    let rows = state["worktrees"]["rows"].as_array()?;
    rows.iter().find(|r| r["kind"] == "worktree" && r["name"] == name)
}

/// Whether the tab lists the repository whose folder is called `name`.
fn lists_repository(state: &Value, name: &str) -> bool {
    let rows = state["worktrees"]["rows"].as_array();
    rows.is_some_and(|rows| rows.iter().any(|r| r["kind"] == "repository" && r["name"] == name))
}

/// The shown worktree's tree row at `path`.
fn entry<'a>(state: &'a Value, path: &str) -> Option<&'a Value> {
    state["worktrees"]["detail"]["tree"].as_array()?.iter().find(|r| r["path"] == path)
}

/// The count beside the worktrees icon on `machine`'s row in the sidebar
/// (null: no icon).
pub(super) fn sidebar_count(state: &Value, machine: &Machine) -> Value {
    let machines = state["sidebar"]["machines"].as_array();
    let found = machines.and_then(|all| all.iter().find(|m| m["name"] == machine.name()));
    found.map_or(Value::Null, |m| m["worktrees"].clone())
}

/// Alice's app on studio, open, with the worktrees tab shown and listed.
async fn opens_the_worktrees_tab(w: &mut World, studio: &Machine) -> Result<Person> {
    let app = w.person("alice").on(studio).sized(1280, 800).app().await?;
    app.opens_app().await?;
    app.does("worktrees.open", &[]).await?;
    app.sees_that("sees studio's worktrees tab, listed", |s| {
        s["worktrees"]["title"] == "studio · worktrees" && s["worktrees"]["listed"] == true
    })
    .await?;
    Ok(app)
}

/// S-115: a machine's worktrees tab, opened from the worktrees icon on its row, lists the linked worktrees under its home as cards under their repositories, with ages, counts against main, uncommitted changes and the terminals working there; a new repository's worktree shows after the next search.
#[scenario(id = "S-115", tags = ["worktrees", "app"])]
async fn the_worktrees_tab_lists_the_linked_worktrees_as_cards(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let alice = w.person("alice").owner_on(&studio).await?;
    // A repository deep in her home, and a linked worktree elsewhere in
    // it: one commit ahead of main (2 lines), and a line not committed.
    let links = "$G worktree add -q -b feat/links \"$HOME/folders/links\" && cd \"$HOME/folders/links\" \
                 && printf 'a\\nb\\n' > links.rs && $G add -A && $G commit -q -m links && echo more >> README.md";
    alice.sets_up_repositories(&studio, &format!("{API}\n{links}")).await?;
    // A terminal working in the worktree.
    alice.start(&studio, "links", Program::Shell).await?;

    // Her app there: the worktrees icon on studio's row, counting the
    // linked one, and no row of its own under it.
    let app = w.person("alice").on(&studio).sized(1280, 800).app().await?;
    app.opens_app().await?;
    let at = studio.clone();
    app.sees_that("sees the worktrees icon on studio's row, counting 1", move |s| sidebar_count(s, &at) == 1).await?;
    app.clicks("Worktrees on studio").await?;
    app.sees_that("sees the tab studio · worktrees", |s| {
        s["worktrees"]["title"] == "studio · worktrees" && s["worktrees"]["shown"] == true
    })
    .await?;
    app.sees_that("sees links's card under api, with its facts, and no card for api's main checkout", |s| {
        let Some(links) = row(s, "links") else { return false };
        lists_repository(s, "api")
            && row(s, "api").is_none()
            && links["head"] == "feat/links"
            && links["against"]
                == serde_json::json!({"base": "main", "ahead": 1, "behind": 0, "files_changed": 2, "insertions": 3, "deletions": 0})
            && links["uncommitted"] == 1
            && links["marks"] == serde_json::json!([])
            && links["merged"] == false
            && links["made"]["short"] == "now"
            && links["last_commit"]["short"] == "now"
            && links["terminals"] == serde_json::json!(["links · studio"])
    })
    .await?;

    // A worktree made in a repository the daemon knows shows when the
    // window is next brought to the front; the icon counts it too.
    alice.sets_up_repositories(&studio, "cd src/api && $G worktree add -q -b fix \"$HOME/fix\"").await?;
    app.focuses_window(false).await?;
    app.focuses_window(true).await?;
    app.sees_that("sees fix, merged, with nothing to lose", |s| {
        row(s, "fix").is_some_and(|fix| fix["marks"] == serde_json::json!(["nothing to lose"]) && fix["merged"] == true)
    })
    .await?;
    let at = studio.clone();
    app.sees_that("sees the icon count 2", move |s| sidebar_count(s, &at) == 2).await?;

    // A repository made since the daemon's search shows, once it has a
    // linked worktree, after its next, which an ask starts: never on a
    // timer, so she comes back to the window.
    let web = "mkdir -p work/web && cd work/web && $G init -q && echo w > w && $G add -A && $G commit -q -m web \
               && $G worktree add -q -b site \"$HOME/work/site\"";
    alice.sets_up_repositories(&studio, web).await?;
    app.comes_back_until_they("see the repository web", |s| lists_repository(s, "web")).await?;
    Ok(())
}

/// S-116: clicking a worktree shows its file tree with the changed files marked, a changed file's diff against its merge base and an unchanged file's text.
#[scenario(id = "S-116", tags = ["worktrees", "app"])]
async fn clicking_a_worktree_shows_its_files_and_diffs(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let alice = w.person("alice").owner_on(&studio).await?;
    // A worktree with a file added on its branch, and, not committed, a
    // changed file, a deleted one and a new one.
    let links = "$G worktree add -q -b feat/links \"$HOME/trees/links\" && cd \"$HOME/trees/links\" \
                 && printf 'pub fn links() {}\\n' > src/links.rs && $G add -A && $G commit -q -m links \
                 && echo more >> README.md && rm old.txt && echo draft > notes.txt";
    alice.sets_up_repositories(&studio, &format!("{API}\n{links}")).await?;
    let app = opens_the_worktrees_tab(w, &studio).await?;

    // The keys move between cards, and Enter shows the selected one.
    app.presses("down").await?;
    app.sees_that("has links selected", |s| row(s, "links").is_some_and(|r| r["selected"] == true)).await?;
    app.presses("enter").await?;
    app.sees_that("sees links's files: the changed ones marked, src open with its count", |s| {
        let mark = |path: &str| entry(s, path).map(|e| e["mark"].clone());
        row(s, "links").is_some_and(|r| r["shown"] == true)
            && entry(s, "src").is_some_and(|e| e["expanded"] == true && e["changed"] == 1)
            && mark("src/links.rs") == Some("A".into())
            && mark("README.md") == Some("M".into())
            && mark("old.txt") == Some("D".into())
            && mark("notes.txt") == Some("new".into())
            && mark("src/main.rs") == Some(Value::Null)
    })
    .await?;
    // A changed file: its diff against the merge base, what isn't committed too.
    app.clicks("File README.md").await?;
    app.sees_that("sees README.md's diff since main", |s| {
        let diff = &s["worktrees"]["detail"]["diff"];
        let with = &s["worktrees"]["detail"]["compared_with"];
        with["with"] == "merge-base"
            && with["branch"] == "main"
            && diff["path"] == "README.md"
            && diff["added"] == 1
            && diff["lines"] == serde_json::json!(["one", "more"])
    })
    .await?;
    app.clicks("File src/links.rs").await?;
    app.sees_that("sees the added file whole", |s| {
        let diff = &s["worktrees"]["detail"]["diff"];
        diff["path"] == "src/links.rs"
            && diff["change"] == "new"
            && diff["lines"] == serde_json::json!(["pub fn links() {}"])
    })
    .await?;
    app.clicks("Side by side").await?;
    app.sees_that("sees it side by side", |s| s["worktrees"]["detail"]["layout"] == "side-by-side").await?;
    // An unchanged file: its text, as the file viewer shows it.
    app.clicks("File src/main.rs").await?;
    app.sees_that("sees the unchanged file's text", |s| {
        let text = &s["worktrees"]["detail"]["text"];
        s["worktrees"]["detail"]["diff"].is_null()
            && text["path"] == "src/main.rs"
            && text["state"] == "shown"
            && text["lines"] == serde_json::json!(["fn main() {}"])
    })
    .await?;
    // Read-only: nothing here stages.
    app.sees_that("is offered no staging", |s| {
        let buttons = s["buttons"].as_array().cloned().unwrap_or_default();
        !buttons.iter().any(|b| b["label"].as_str().is_some_and(|l| l.starts_with("Stage")))
    })
    .await?;
    Ok(())
}

/// S-117: clean up removes a merged worktree and its branch; one with changes or a submodule is refused with git's reason, then removed anyway; an unmerged branch is kept; a main checkout is never listed, offered nor removed.
#[scenario(id = "S-117", tags = ["worktrees", "app"])]
async fn clean_up_asks_first_and_forces_only_after_gits_refusal(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let alice = w.person("alice").owner_on(&studio).await?;
    // Three ready, one unmerged and one dirty with a terminal.
    let trees = "for b in done docs icons draft pending; do $G worktree add -q -b $b \"$HOME/folders/$b\"; done";
    let pending = "$G -C \"$HOME/folders/pending\" commit -q --allow-empty -m pending";
    let draft = "cd \"$HOME/folders/draft\" && echo d > draft.rs && $G add -A && $G commit -q -m draft && echo more >> draft.rs";
    alice.sets_up_repositories(&studio, &format!("{API}\n{trees}\n{pending}\n{draft}")).await?;
    alice.start(&studio, "draft", Program::Shell).await?;
    let app = opens_the_worktrees_tab(w, &studio).await?;

    // The main checkout is never listed: it has no card, so nothing to
    // click or press Delete on.
    app.sees_that("sees no card and no Clean up for api's main checkout", |s| {
        let buttons = s["buttons"].as_array().cloned().unwrap_or_default();
        let offered = |label: &str| buttons.iter().any(|b| b["label"] == label);
        row(s, "api").is_none() && !offered("Worktree api") && !offered("Clean up api") && offered("Clean up done")
    })
    .await?;

    clean_up_together(&app, &alice, &studio).await?;

    // Merged and clean: Remove is the default, its branch ticked; Enter
    // removes it, said once the list shows it gone.
    app.clicks("Worktree done").await?;
    app.clicks("Clean up done").await?;
    app.sees_that("is asked, with nothing to lose", |s| {
        let d = &s["worktrees"]["dialog"];
        d["question"] == "Remove done?"
            && d["lines"] == serde_json::json!([])
            && d["default"] == "remove"
            && d["delete_branch"] == true
            && d["button"] == "Remove"
    })
    .await?;
    app.presses("enter").await?;
    app.sees_that("is told it went, with its branch", |s| {
        s["worktrees"]["said"] == "Removed done. Deleted branch done."
            && s["worktrees"]["dialog"].is_null()
            && row(s, "done").is_none()
    })
    .await?;
    alice.sees_no_worktree(&studio, "folders/done").await?;

    // Changes not committed: told what would go and who works there;
    // Enter only cancels.
    app.clicks("Worktree draft").await?;
    app.clicks("Clean up draft").await?;
    app.sees_that("is told what would be lost", |s| {
        let d = &s["worktrees"]["dialog"];
        d["lines"]
            == serde_json::json!([
                "1 uncommitted change would be lost",
                "1 commit isn't on main: the branch keeps them",
                "A terminal in draft · studio works here."
            ])
            && d["default"] == "cancel"
            && d["delete_branch"] == false
            && d["button"] == "Remove"
    })
    .await?;
    app.presses("enter").await?;
    app.sees_that("has cancelled", |s| s["worktrees"]["dialog"].is_null()).await?;
    alice
        .sees_worktree(
            &studio,
            "folders/draft",
            Shows { branch: "draft", compared_with: "main", against: ahead_one(), uncommitted: 1 },
        )
        .await?;

    // Remove: git refuses, in its words, nothing changed; only then is
    // Remove anyway offered, a second click, and its unmerged branch is kept.
    app.clicks("Clean up draft").await?;
    // The dialog asks studio again what is there before it offers Remove.
    app.sees_that("is offered Remove once the list is read again", |s| s["worktrees"]["dialog"]["button"] == "Remove")
        .await?;
    app.clicks("Also delete branch draft if merged").await?;
    app.clicks("Remove").await?;
    app.sees_that("is told git's reason, and offered Remove anyway", |s| {
        let d = &s["worktrees"]["dialog"];
        d["said"].as_str().is_some_and(|said| said.contains("contains modified or untracked files"))
            && d["button"] == "Remove anyway"
            && d["default"] == "cancel"
            // A click of its own: not one within a double-click of its appearing.
            && d["ready"] == true
    })
    .await?;
    alice
        .sees_worktree(
            &studio,
            "folders/draft",
            Shows { branch: "draft", compared_with: "main", against: ahead_one(), uncommitted: 1 },
        )
        .await?;
    app.clicks("Remove anyway").await?;
    app.sees_that("is told it went, its branch kept", |s| {
        let said = s["worktrees"]["said"].as_str().unwrap_or_default().to_lowercase();
        said.starts_with("removed draft. kept draft: ")
            && said.contains("not fully merged")
            && row(s, "draft").is_none()
    })
    .await?;
    alice.sees_no_worktree(&studio, "folders/draft").await?;
    // The main checkout stays, by the command too: it isn't a worktree studio lists.
    let main = std::fs::canonicalize(studio.home())?.join("src/api");
    app.is_refused_doing("worktrees.clean-up", &[&main.display().to_string()], "isn't a worktree studio lists").await?;
    alice.sees_listed(&studio, "src/api", &["README.md", "old.txt", "src"]).await?;
    Ok(())
}

async fn clean_up_together(app: &Person, alice: &Person, studio: &Machine) -> Result<()> {
    app.clicks("Select pending").await?;
    app.clicks("Select draft").await?;
    app.clicks("Ready").await?;
    app.sees_that("filters out draft", |s| row(s, "draft").is_none() && row(s, "icons").is_some()).await?;
    app.clicks("Select ready").await?;
    app.clicks("Select done").await?;
    app.clicks("Review cleanup").await?;
    app.sees_that("reviews all four folders and skips the active terminal", |s| {
        let review = &s["worktrees"]["batch"];
        review["phase"] == "review"
            && review["delete_branches"] == false
            && review["items"].as_array().is_some_and(|a| {
                a.len() == 4
                    && a.iter().any(|item| item["status"] == "Review individually")
                    && a.iter().any(|item| item["status"].as_str().is_some_and(|text| text.contains("terminal")))
            })
    })
    .await?;
    app.clicks("Remove 2 worktrees").await?;
    app.sees_that("both removals were verified", |s| {
        let review = &s["worktrees"]["batch"];
        review["phase"] == "done" && review["removed"] == 2 && row(s, "done").is_some()
    })
    .await?;
    app.clicks("Review next").await?;
    app.sees_that("asks separately about the unmerged folder", |s| {
        let dialog = &s["worktrees"]["dialog"];
        dialog["question"] == "Remove pending?" && dialog["button"] == "Remove" && dialog["delete_branch"] == false
    })
    .await?;
    app.clicks("Remove").await?;
    app.sees_that("only pending went and All is visible", |s| {
        row(s, "pending").is_none() && row(s, "draft").is_some() && s["worktrees"]["dialog"].is_null()
    })
    .await?;
    for branch in ["docs", "icons", "pending"] {
        alice.sees_no_worktree(studio, &format!("folders/{branch}")).await?;
        let check = format!("cd src/api && git show-ref --verify --quiet refs/heads/{branch}");
        let run = alice.runs(studio, &["sh", "-c", &check]).await?;
        alice.sees_it_exit_with(&run, 0).await?;
    }
    Ok(())
}

fn ahead_one() -> AgainstDefault {
    AgainstDefault { ahead: 1, behind: 0, files_changed: 1, insertions: 2, deletions: 0 }
}

/// S-118: a member of a shared session sees no worktrees icon and is refused both requests.
#[scenario(id = "S-118", tags = ["worktrees", "app", "network"])]
async fn a_member_of_a_shared_session_sees_no_worktrees_icon(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    let alice = w.person("alice").owner_on(&studio).await?;
    alice.sets_up_repositories(&studio, &format!("{API}\n$G worktree add -q -b fix \"$HOME/fix\"")).await?;
    let pair = alice.start(&studio, "pair", Program::Shell).await?;
    let invite = alice.invites(&pair, Role::Editor).await?;
    // Kai joins from kai-box at its command line, then opens his app there.
    let at_the_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &pair).await?;
    at_the_cli.drives(&pair).await?;
    at_the_cli.detach(&pair).await?;
    let kai = w.person("kai").on(&kai_box).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.sees_that("sees pair under Shared with you", |s| {
        s["sidebar"]["shared"].as_array().is_some_and(|a| a.iter().any(|r| r["name"] == "pair"))
    })
    .await?;
    kai.opens_session(&pair).await?;
    // Studio has a linked worktree, but no icon for him, and no tab.
    let at = studio.clone();
    kai.sees_that("sees no worktrees icon on studio's row", move |s| {
        let buttons = s["buttons"].as_array().cloned().unwrap_or_default();
        sidebar_count(s, &at).is_null() && !buttons.iter().any(|b| b["label"] == "Worktrees on studio")
    })
    .await?;
    kai.is_refused_doing("worktrees.open", &["studio"], "only an owner of studio lists its worktrees").await?;
    kai.sees_that("has no worktrees tab", |s| s["worktrees"].is_null()).await?;
    // Nothing changed for its owner.
    let untouched = AgainstDefault { ahead: 0, behind: 0, files_changed: 0, insertions: 0, deletions: 0 };
    alice
        .sees_worktree(
            &studio,
            "fix",
            Shows { branch: "fix", compared_with: "main", against: untouched, uncommitted: 0 },
        )
        .await?;
    Ok(())
}
