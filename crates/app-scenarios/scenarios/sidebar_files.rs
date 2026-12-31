//! Files made, renamed and deleted from the sidebar's right-click menus.

use crate::prelude::*;
use serde_json::Value;

/// Alice's laptop, its app open, and build, its files under `src`, shown in
/// her sidebar.
pub(super) struct BuildsFiles {
    pub(super) laptop: Machine,
    pub(super) build: Machine,
    pub(super) bob: Person,
    pub(super) alice: Person,
}

impl BuildsFiles {
    /// With `files` written on build, its home listed.
    pub(super) async fn shown(w: &mut World, files: &[(&str, &[u8])]) -> Result<BuildsFiles> {
        let (laptop, build) = (w.machine("laptop").await?, w.machine("build").await?);
        w.pairs(&laptop, &build).await?;
        let bob = w.person("bob").owner_on(&build).await?;
        for (path, bytes) in files {
            if let Some((folder, _)) = path.rsplit_once('/') {
                let made = bob.runs(&build, &["mkdir", "-p", folder]).await?;
                bob.sees_it_exit_with(&made, 0).await?;
            }
            bob.writes_file(&build, path, bytes).await?;
        }
        let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
        alice.opens_app().await?;
        alice.sees_machine(&build, MachineState::Direct).await?;
        alice.clicks("Show folders on build").await?;
        Ok(BuildsFiles { laptop, build, bob, alice })
    }

    /// `test` passes on build, in its home.
    pub(super) async fn on_build(&self, test: &str) -> Result<()> {
        let ran = self.bob.runs(&self.build, &["/bin/sh", "-c", test]).await?;
        self.bob.sees_it_exit_with(&ran, 0).await.map(drop)
    }
}

/// Whether the sidebar lists the entry `path` from its machine's home.
pub(super) fn lists(s: &Value, path: &str) -> bool {
    s["sidebar"]["files"].as_array().is_some_and(|rows| rows.iter().any(|r| r["path"] == path && r["pin"].is_null()))
}

/// The viewer of `path`, shown or not.
pub(super) fn viewer_of<'a>(s: &'a Value, path: &str) -> Option<&'a Value> {
    s["viewers"]
        .as_array()?
        .iter()
        .find(|v| v["path"].as_str().is_some_and(|p| p == path || p.ends_with(&format!("/{path}"))))
}

const MACHINE_MENU: [&str; 7] =
    ["Hide folders", "Show hidden files", "New file…", "New folder…", "Refresh", "New terminal in ~", "Copy path"];
const PIN_MENU: [&str; 10] = [
    "Show files",
    "Show hidden files",
    "New file…",
    "New folder…",
    "Refresh",
    "New terminal here",
    "Open in editor",
    "Copy path",
    "Unpin",
    "Delete…",
];
const FOLDER_MENU: [&str; 10] = [
    "Expand",
    "New file…",
    "New folder…",
    "Rename…",
    "Delete…",
    "Show hidden files",
    "Refresh",
    "New terminal here",
    "Pin folder",
    "Copy path",
];
const FILE_MENU: [&str; 9] = [
    "Open",
    "New file…",
    "New folder…",
    "Rename…",
    "Delete…",
    "Show hidden files",
    "Refresh",
    "Open in editor",
    "Copy path",
];

/// S-233: a right click on a sidebar row opens its menu, and hidden files are shown from it.
// The machine's row has no eye: hidden files are its trees' menus'.
#[scenario(id = "S-233", tags = ["app", "network"])]
async fn a_right_click_on_a_sidebar_row_opens_its_menu(w: &mut World) -> Result<()> {
    let files: [(&str, &[u8]); 3] = [("docs/a.md", b"# A\n"), ("notes.txt", b"n\n"), (".secret", b"s\n")];
    let story = BuildsFiles::shown(w, &files).await?;
    let alice = &story.alice;
    alice.sees_button("Folder docs on build").await?;
    alice.pins(&story.build, "docs").await?;
    let rows: [(&str, &[&'static str]); 4] = [
        ("build", &MACHINE_MENU),
        ("Pin docs on build: show its files", &PIN_MENU),
        ("Folder docs on build", &FOLDER_MENU),
        ("File notes.txt on build", &FILE_MENU),
    ];
    for (row, items) in rows {
        alice.right_clicks_the_row(row).await?;
        // Pinned by now, the folder's menu unpins it.
        let label = |item: &&'static str| if *item == "Pin folder" { "Unpin" } else { *item };
        alice.sees_the_row_menu(&items.iter().map(|item| (label(item), false)).collect::<Vec<_>>()).await?;
        alice.presses("escape").await?;
        alice.sees_that("sees the menu closed", |s| s["sidebar"]["menu"].is_null()).await?;
    }
    alice
        .sees_that("sees no eye on build's row", |s| {
            !yori_automation::state::labels(s).iter().any(|l| l.contains("hidden files on build"))
        })
        .await?;

    alice.picks_from_the_row("Folder docs on build", "Show hidden files").await?;
    alice.sees_that("sees .secret", |s| lists(s, ".secret")).await?;
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_that("sees .secret again after a restart", |s| lists(s, ".secret")).await?;
    alice.picks_from_the_row("build", "Hide hidden files").await?;
    alice.sees_that("sees .secret hidden", |s| lists(s, "notes.txt") && !lists(s, ".secret")).await
}

/// S-234: a new file and a new folder are named in the sidebar, a refused name staying to be edited, and an older daemon's rows dimmed.
#[scenario(id = "S-234", tags = ["app", "network"])]
async fn a_new_file_and_folder_are_named_in_the_sidebar(w: &mut World) -> Result<()> {
    let old = w.machine("old").running(&release_before_usage_ids().await?).await?;
    let story = BuildsFiles::shown(w, &[("src/main.rs", b"fn main() {}\n")]).await?;
    let alice = &story.alice;
    alice.picks_from_the_row("Folder src on build", "New file…").await?;
    alice.names_the_entry("a/b").await?;
    alice.sees_the_name_refused("invalid name").await?;
    alice.presses("escape").await?;
    alice.sees_that("sees the field closed", |s| s["sidebar"]["field"].is_null()).await?;

    // Its name is taken: what is there stays, and she names it again.
    alice.picks_from_the_row("Folder src on build", "New file…").await?;
    alice.names_the_entry("main.rs").await?;
    alice.sees_the_name_refused("main.rs already exists").await?;
    story.bob.sees_file(&story.build, "src/main.rs", b"fn main() {}\n").await?;
    alice.names_the_entry(".bak").await?;
    alice
        .sees_that("sees the new file open to edit", |s| {
            let v = &s["viewer"];
            v["name"] == "main.rs.bak" && v["read_only"] == false && s["sidebar"]["field"].is_null()
        })
        .await?;
    story.bob.sees_file(&story.build, "src/main.rs.bak", b"").await?;

    alice.picks_from_the_row("build", "New folder…").await?;
    alice.names_the_entry("tools").await?;
    alice.sees_button("Folder tools on build").await?;
    story.on_build("test -d tools").await?;
    dims_what_an_older_daemon_cant_do(w, &story, &old).await
}

/// On a machine whose daemon is from before file operations, what needs them
/// is dimmed.
async fn dims_what_an_older_daemon_cant_do(w: &mut World, story: &BuildsFiles, old: &Machine) -> Result<()> {
    w.pairs(&story.laptop, old).await?;
    story.alice.sees_machine(old, MachineState::Direct).await?;
    // Build's files fill the sidebar: folded, old's row is in view.
    story.alice.clicks_machine(&story.build).await?;
    story.alice.right_clicks_the_row("old").await?;
    let dimmed = |item: &&'static str| {
        let item = if *item == "Hide folders" { "Show folders" } else { *item };
        (item, matches!(item, "New file…" | "New folder…"))
    };
    story.alice.sees_the_row_menu(&MACHINE_MENU.iter().map(dimmed).collect::<Vec<_>>()).await
}

/// S-235: a rename and a delete in the sidebar reach the open tabs, unsaved edits kept.
#[scenario(id = "S-235", tags = ["app", "network"])]
async fn a_rename_and_a_delete_in_the_sidebar_reach_the_open_tabs(w: &mut World) -> Result<()> {
    let files: [(&str, &[u8]); 3] =
        [("src/main.rs", b"fn main() {}\n"), ("src/lib.rs", b"mod a;\n"), ("notes.txt", b"n\n")];
    let story = BuildsFiles::shown(w, &files).await?;
    let alice = &story.alice;
    for (path, _) in files {
        alice.opens_file(&story.build, path).await?;
    }
    alice.clicks("Folder src on build").await?;
    alice.picks_from_the_row("File main.rs on build", "Rename…").await?;
    alice.names_the_entry("app").await?;
    alice.sees_that("sees its tab follow it to app.rs", |s| viewer_of(s, "src/app.rs").is_some()).await?;
    alice.picks_from_the_row("Folder src on build", "Rename…").await?;
    alice.names_the_entry("code").await?;
    alice
        .sees_that("sees both tabs follow the folder", |s| {
            viewer_of(s, "code/app.rs").is_some() && viewer_of(s, "code/lib.rs").is_some() && lists(s, "code/app.rs")
        })
        .await?;
    story.on_build("test -f code/app.rs && test -f code/lib.rs && test ! -e src").await?;

    alice.picks_from_the_row("File notes.txt on build", "Delete…").await?;
    alice
        .sees_that("is asked first", |s| s["prompt"]["text"].as_str().is_some_and(|t| t.contains("notes.txt")))
        .await?;
    alice.clicks("Delete").await?;
    alice
        .sees_that("sees it and its tab gone", |s| !lists(s, "notes.txt") && viewer_of(s, "notes.txt").is_none())
        .await?;

    // Edits not saved are kept in their tab; the tab with none closes.
    alice.opens_file(&story.build, "code/lib.rs").await?;
    alice.commits_text("// mine ").await?;
    alice
        .sees_that("sees lib.rs unsaved, in the tab it had", |s| {
            s["viewer"]["dirty"] == true && s["viewers"].as_array().is_some_and(|v| v.len() == 2)
        })
        .await?;
    alice.picks_from_the_row("Folder code on build", "Delete…").await?;
    alice.clicks("Delete folder").await?;
    alice
        .sees_that("sees only the unsaved tab left", |s| {
            !lists(s, "code")
                && viewer_of(s, "code/app.rs").is_none()
                && viewer_of(s, "code/lib.rs").is_some_and(|v| v["dirty"] == true)
        })
        .await?;
    story.on_build("test ! -e code && test ! -e notes.txt").await
}
