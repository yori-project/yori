//! Linux scratch proof. Check the actual running image and its descendants.
#[cfg(target_os = "linux")]
#[path = "interaction.rs"]
mod interaction;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::FileTypeExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use yori_automation::{AppSocket, state};

pub(super) fn portable(app: &AppSocket, _: u32, _: &Path) -> Result<()> {
    let out = std::env::current_dir()?.join("target/portable-catalog");
    fs::create_dir_all(&out)?;
    for (label, shot) in
        [("Notebook", "discover.png"), ("Review release", "details.png"), ("Install approved release", "review.png")]
    {
        wait(app, label)?;
        app.shot(&out.join(shot), None)?;
        click(app, label)?;
    }
    verify_board(app, &out)
}

fn verify_board(app: &AppSocket, out: &Path) -> Result<()> {
    let opened = wait(app, "Save note")?;
    ensure!(opened["panel"]["storage"] == false);
    app.type_text("Review a panel")?;
    click(app, "Move to Done")?;
    wait(app, "Done · Review a panel")?;
    app.shot(&out.join("board.png"), None)?;
    Ok(())
}

pub(super) fn run(app: &AppSocket, pid: u32, root: &Path) -> Result<()> {
    let out = std::env::current_dir()?.join("target/panel-proof");
    fs::create_dir_all(&out)?;
    let image = digest(pid)?;
    let before = boundary(app, pid, root)?;
    ensure!(before["children"] == json!([]));
    catalog(root, "unlisted")?;
    #[cfg(target_os = "linux")]
    let _clipboard = interaction::paste(app, &out)?;
    notebook(app, &out)?;
    let first = boundary(app, pid, root)?;
    app.shot(&out.join("notebook.png"), None)?;
    permissions(app, root, &out)?;
    results(app)?;
    let second = boundary(app, pid, root)?;
    app.shot(&out.join("results.png"), None)?;
    click(app, "Checks · Parser fail")?;
    wait_for(app, |s| s["panel"]["turn"] == 3 && !s["panel"].to_string().contains("Expected 4, received 5"))?;
    click(app, "Hide")?;
    wait_for(app, |s| s["panel"].is_null() && !state::labels(s).contains(&"Apply filter"))?;
    let after = boundary(app, pid, root)?;
    ensure!(image == digest(pid)?);
    ensure!(first["package"] == "notebook" && second["package"] == "results");
    for snapshot in [&first, &second, &after] {
        ensure!(snapshot["children"] == json!(["bwrap", "panel"]));
    }
    ensure!(after["package"].is_null());
    ensure!(
        first["digest"].as_str().is_some_and(|s| s.len() == 64)
            && second["digest"].as_str().is_some_and(|s| s.len() == 64)
            && first["digest"] != second["digest"]
    );
    let report = json!({
        "pid":pid, "host_sha256":image, "same_process":true, "remote_only":true,
        "before":before, "edited_and_moved":first,
        "filtered_and_expanded":second, "collapsed_and_hidden":after
    });
    fs::write(out.join("proof.json"), serde_json::to_vec_pretty(&report)?)?;
    println!("{report}");
    Ok(())
}

const NOTEBOOK: &str = "https://github.com/yori-project/yori-notebook-plugin";
const RESULTS: &str = "https://github.com/example/offline-checks";

/// Ask for the release at `url`, as someone who was sent the link would.
fn review(app: &AppSocket, url: &str) -> Result<()> {
    app.run("extensions.open", &[])?;
    click(app, "Install from URL")?;
    wait(app, "Repository")?;
    app.type_text(url)?;
    click(app, "Review release")
}

fn catalog(root: &Path, status: &str) -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/tests/fixtures/releases");
    fs::copy(path.join(format!("{status}.json")), root.join("app/test-response.json"))?;
    Ok(())
}

fn notebook(app: &AppSocket, out: &Path) -> Result<()> {
    click(app, "Review release")?;
    wait(app, "Install anyway")?;
    app.shot(&out.join("unlisted.png"), None)?;
    click(app, "Allow saving on this device")?;
    click(app, "Install anyway")?;
    wait(app, "Save note")?;
    app.key("cmd-v")?;
    app.type_text("Morning walk")?;
    app.key("Tab")?;
    app.type_text("Cross the bridge")?;
    app.key("Enter")?;
    app.type_text("Follow the path")?;
    click(app, "Move to Done")?;
    let moved = wait(app, "Done · Morning walk")?;
    ensure!(moved["panel"]["components"][2]["value"] == "Cross the bridge\nFollow the path");
    ensure!(!state::labels(&moved).contains(&"Column name"));
    click(app, "Columns")?;
    click(app, "Column name")?;
    app.type_text("Later")?;
    app.shot(&out.join("columns.png"), None)?;
    click(app, "Back")?;
    click(app, "Columns")?;
    let draft = wait(app, "Add column")?;
    ensure!(draft["panel"]["components"].as_array().unwrap().iter().any(|c| c["value"] == "Later"));
    click(app, "Add column")?;
    let board = wait(app, "Later  ·  0")?;
    let (x, y) = centre(&board, "Done · Morning walk")?;
    let (to, top) = centre(&board, "Later  ·  0")?;
    app.input(json!([
        {"type":"pointer","action":"down","x":x,"y":y},
        {"type":"pointer","action":"move","x":to,"y":top},
        {"type":"pointer","action":"up","x":to,"y":top}
    ]))?;
    wait(app, "Later · Morning walk")?;
    app.shot(&out.join("drag.png"), None)?;
    app.key("ctrl-left")?;
    wait(app, "Done · Morning walk")?;
    click(app, "Search notes")?;
    app.type_text("bridge")?;
    app.shot(&out.join("search-enter.png"), None)?;
    app.key("Enter")?;
    let list = wait(app, "Notes · Morning walk")?;
    ensure!(!state::labels(&list).iter().any(|label| matches!(*label, "Column name" | "Columns")));
    app.shot(&out.join("list.png"), None)?;
    click(app, "Board")?;
    wait(app, "Done · Morning walk")?;
    click(app, "Trash")?;
    wait(app, "Undo trash")?;
    app.shot(&out.join("trash.png"), None)?;
    click(app, "Undo trash")?;
    let restored = wait(app, "Done · Morning walk")?;
    ensure!(!state::labels(&restored).iter().any(|s| s.contains("Untitled")));
    Ok(())
}

fn centre(s: &Value, label: &str) -> Result<(f64, f64)> {
    yori_automation::centre(&state::button(s, label).context("missing target")?["rect"]).context("bad target")
}

fn remove(app: &AppSocket) -> Result<()> {
    click(app, "Remove")?;
    click(app, "Confirm removal")?;
    wait_for(app, |s| s["panel"].is_null() && !state::labels(s).contains(&"Hide")).map(drop)
}

fn permissions(app: &AppSocket, root: &Path, out: &Path) -> Result<()> {
    click(app, "Title")?;
    app.type_text(" today")?;
    click(app, "Access")?;
    click(app, "Revoke saving on this device")?;
    click(app, "Back")?;
    click(app, "Title")?;
    app.type_text(" only")?;
    click(app, "Hide")?;
    app.run("extensions.open", &[NOTEBOOK])?;
    click(app, "Remove")?;
    click(app, "Cancel")?;
    ensure!(title(app)? == "Morning walk today only");
    ensure!(app.state()?["panel"]["storage"] == false);
    app.shot(&out.join("memory.png"), None)?;
    remove(app)?;
    catalog(root, "approved")?;
    review(app, NOTEBOOK)?;
    const APPROVED: &str = "Install approved release";
    wait(app, APPROVED)?;
    for scope in ["Allow saving on this device", "Allow selected text", "Allow project name"] {
        wait(app, scope)?;
    }
    app.shot(&out.join("approved.png"), None)?;
    // A second catalog request at launch would now return no response.
    fs::remove_file(root.join("app/test-response.json"))?;
    click(app, APPROVED)?;
    ensure!(title(app)? == "");
    ensure!(app.state()?["panel"]["storage"] == false);
    click(app, "Access")?;
    let denied = wait(app, "Back")?;
    ensure!(!state::labels(&denied).iter().any(|l| l.starts_with("Share ") || l.starts_with("Revoke ")));
    remove(app)?;
    review(app, NOTEBOOK)?;
    wait(app, APPROVED)?;
    app.shot(&out.join("offline.png"), None)?;
    click(app, "Allow saving on this device")?;
    click(app, APPROVED)?;
    ensure!(title(app)? == "Morning walk today");
    remove(app)?;
    catalog(root, "withdrawn")?;
    review(app, NOTEBOOK)?;
    wait(app, "Install anyway")?;
    click(app, "Back")
}

fn title(app: &AppSocket) -> Result<Value> {
    Ok(wait(app, "Save note")?["panel"]["components"][1]["value"].clone())
}

pub(super) fn restart(app: &AppSocket, pid: u32, root: &Path) -> Result<()> {
    let out = std::env::current_dir()?.join("target/panel-proof");
    let mut report: Value = serde_json::from_slice(&fs::read(out.join("proof.json"))?)?;
    ensure!(report["pid"] != pid && report["host_sha256"] == digest(pid)?);
    review(app, NOTEBOOK)?;
    wait(app, "Install anyway")?;
    click(app, "Allow saving on this device")?;
    click(app, "Install anyway")?;
    ensure!(title(app)? == "Morning walk today");
    wait(app, "Done · Morning walk today")?;
    wait(app, "Later  ·  0")?;
    app.shot(&out.join("restored.png"), None)?;
    report["restored"] = boundary(app, pid, root)?;
    report["restart_pid"] = json!(pid);
    compact_review(app, &out)?;
    report["verified"] = json!([
        "drag",
        "keyboard move",
        "mapped paste with private X11 clipboard",
        "invalid multiline paste leaves review usable",
        "empty search and recovery",
        "stale paste after blur",
        "column draft after Back",
        "body search via Enter",
        "trash undo",
        "640x400 review by keyboard and guest navigation",
        "unsaved draft at revoke",
        "memory only reopen",
        "refused storage",
        "approved",
        "offline cache",
        "withdrawn",
        "restart"
    ]);
    fs::write(out.join("proof.json"), serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}

fn compact_review(app: &AppSocket, out: &Path) -> Result<()> {
    remove(app)?;
    app.input(json!([{"type":"window","action":"resize","width":640,"height":400}]))?;
    wait_for(app, |s| s["window"]["height"].as_f64() == Some(400.) && s["window"]["width"].as_f64() == Some(640.))?;
    review(app, NOTEBOOK)?;
    let page = wait(app, "Install anyway")?;
    ensure!(state::labels(&page).iter().filter(|label| label.starts_with("Allow ")).count() == 3);
    // Backwards from nowhere is the last control, which scrolls into view.
    app.key("Up")?;
    let install = app.state()?;
    let button = state::button(&install, "Install anyway").context("no install button")?;
    ensure!(button["rect"]["height"].as_f64().unwrap_or_default() > 0., "Install was unreachable in a short window");
    app.shot(&out.join("compact.png"), None)?;
    app.key("Enter")?;
    let opened = wait(app, "Title")?;
    ensure!(opened["panel"]["storage"] == false);
    #[cfg(target_os = "linux")]
    interaction::compact(app, out)?;
    Ok(())
}

fn results(app: &AppSocket) -> Result<()> {
    review(app, RESULTS)?;
    click(app, "Install anyway")?;
    wait(app, "Checks · Layout pass")?;
    app.type_text("parser")?;
    click(app, "Apply filter")?;
    wait_for(app, |s| {
        s["panel"]["turn"] == 1
            && s["panel"]["components"][2]["value"] == "parser"
            && !state::labels(s).contains(&"Checks · Layout pass")
    })?;
    click(app, "Checks · Parser fail")?;
    let state = wait_for(app, |s| {
        s["panel"]["turn"] == 2
            && s["panel"]["components"]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v["label"] == "Expected 4, received 5"))
    })?;
    ensure!(!state.to_string().contains("Morning walk"));
    Ok(())
}

fn boundary(app: &AppSocket, pid: u32, root: &Path) -> Result<Value> {
    let s = app.state()?;
    let machines = s["sidebar"]["machines"].as_array().context("sidebar not drawn")?;
    ensure!(machines.iter().all(|m| m["this"] == true), "unexpected remote machine");
    ensure!(s["panes"] == json!([]), "unexpected pane");
    ensure!(!root.join("no-daemon").try_exists()?);
    let home = root.join("home");
    if home.try_exists()? {
        no_sockets(&home)?;
    }
    let children = process_tree(pid)?;
    let panel = &s["panel"];
    Ok(
        json!({"remote_machines":0,"panes":0,"daemon_socket":false,"children":children,"package":panel["package"],"digest":panel["digest"]}),
    )
}

fn no_sockets(directory: &Path) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        ensure!(!kind.is_socket() && !kind.is_symlink(), "unexpected daemon socket or symlink");
        if kind.is_dir() {
            no_sockets(&entry.path())?
        }
    }
    Ok(())
}

// Short-lived rendering threads may exit while enumerating /proc.
// Retry the entire scan so no process is silently skipped.
fn process_tree(pid: u32) -> Result<Vec<String>> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let mut tree = Vec::new();
        match descendants(pid, &mut tree) {
            Ok(()) => return Ok(tree),
            Err(e)
                if e.downcast_ref::<std::io::Error>().is_some_and(|err| err.kind() == std::io::ErrorKind::NotFound)
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10))
            }
            Err(e) => return Err(e),
        }
    }
}

fn descendants(pid: u32, found: &mut Vec<String>) -> Result<()> {
    for thread in fs::read_dir(format!("/proc/{pid}/task"))? {
        let ids = fs::read_to_string(thread?.path().join("children"))?;
        for id in ids.split_whitespace() {
            let name = fs::read_to_string(format!("/proc/{id}/comm"))?;
            ensure!(matches!(name.trim(), "bwrap" | "panel"), "unexpected descendant {name}");
            found.push(name.trim().into());
            descendants(id.parse()?, found)?;
        }
    }
    Ok(())
}

fn digest(pid: u32) -> Result<String> {
    let output = Command::new("/usr/bin/sha256sum").arg(format!("/proc/{pid}/exe")).output()?;
    ensure!(output.status.success());
    Ok(String::from_utf8(output.stdout)?.split_whitespace().next().context("missing host digest")?.into())
}

fn click(app: &AppSocket, label: &str) -> Result<()> {
    let s = wait(app, label)?;
    app.click(&state::button(&s, label).context("control disappeared")?["rect"])?;
    Ok(())
}
fn wait(app: &AppSocket, label: &str) -> Result<Value> {
    wait_for(app, |s| state::labels(s).contains(&label)).with_context(|| format!("waiting for {label}"))
}
fn wait_for(app: &AppSocket, ready: impl Fn(&Value) -> bool) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let s = app.state()?;
        if ready(&s) {
            return Ok(s);
        }
        ensure!(Instant::now() < deadline, "controls unavailable {:?}", state::labels(&s));
        std::thread::sleep(Duration::from_millis(35));
    }
}

#[path = "lifecycle.rs"]
pub(super) mod lifecycle;
#[path = "registry.rs"]
pub(super) mod registry;
