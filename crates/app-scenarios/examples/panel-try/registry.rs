use super::*;
fn load(root: &Path, name: &str) -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/tests/fixtures/registry").join(name);
    for (source, target) in [("approvals", "response"), ("catalog", "catalog")] {
        fs::copy(path.join(format!("{source}.json")), root.join(format!("app/test-{target}.json")))?;
    }
    Ok(())
}
pub(crate) fn run(app: &AppSocket, pid: u32, root: &Path) -> Result<()> {
    let out = std::env::current_dir()?.join("target/registry-proof");
    fs::create_dir_all(&out)?;
    let host = digest(pid)?;
    discover(app, root, &out)?;
    approved_install(app, root, &out)?;
    update(app, root, &out)?;
    report(app, &out)?;
    block(app, root, &out)?;
    ensure!(host == digest(pid)?);
    for file in ["test-response.json", "test-catalog.json"] {
        fs::remove_file(root.join("app").join(file))?;
    }
    ensure!(boundary(app, pid, root)?["children"] == json!([]));
    println!("registry proof pid={pid} host={host}");
    Ok(())
}
fn discover(app: &AppSocket, root: &Path, out: &Path) -> Result<()> {
    catalog(root, "unlisted")?;
    review(app, NOTEBOOK)?;
    wait(app, "Install anyway")?;
    click(app, "Back")?;
    wait(app, "Discover")?;
    load(root, "listed")?;
    fs::write(root.join("app/test-catalog.json"), b"[]")?;
    click(app, "Refresh")?;
    let invalid = wait(app, "Discover")?;
    ensure!(!state::labels(&invalid).contains(&"Notebook"));
    app.shot(&out.join("invalid.png"), None)?;
    load(root, "listed")?;
    click(app, "Refresh")?;
    click(app, "Discover")?;
    click(app, "Search extensions")?;
    app.type_text("xyz")?;
    wait(app, "Clear search")?;
    ensure!(!state::labels(&app.state()?).contains(&"Notebook"));
    click(app, "Clear search")?;
    app.type_text("note")?;
    wait(app, "Notebook")?;
    app.shot(&out.join("discover.png"), None)?;
    app.key("Enter")?;
    wait(app, "Review release")?;
    app.shot(&out.join("details.png"), None)?;
    enlarge(app, out)?;
    read_to_the_end(app, out)?;
    app.key("Escape")?;
    wait(app, "Notebook")?;
    Ok(())
}
/// The small screenshot opens large, and Escape goes back to the page.
fn enlarge(app: &AppSocket, out: &Path) -> Result<()> {
    click(app, "Screenshot 1 of 1")?;
    wait(app, "Close screenshot")?;
    app.shot(&out.join("screenshot.png"), None)?;
    app.key("Escape")?;
    let page = wait(app, "Review release")?;
    ensure!(!state::labels(&page).contains(&"Close screenshot"));
    Ok(())
}
/// The page scrolls through its README, and a large screenshot leaves it where it was.
fn read_to_the_end(app: &AppSocket, out: &Path) -> Result<()> {
    let scrolled = || -> Result<f64> { app.state()?["settings"]["scroll"].as_f64().context("no scroll offset") };
    ensure!(scrolled()? == 0.);
    app.key("Down")?;
    let down = scrolled()?;
    ensure!(down > 0.);
    click(app, "Screenshot 1 of 1")?;
    app.key("Down")?;
    app.key("Escape")?;
    ensure!(scrolled()? == down);
    app.key("End")?;
    ensure!(scrolled()? > down);
    app.shot(&out.join("readme.png"), None)?;
    app.key("Home")?;
    ensure!(scrolled()? == 0.);
    Ok(())
}
fn approved_install(app: &AppSocket, root: &Path, out: &Path) -> Result<()> {
    load(root, "approved")?;
    click(app, "Refresh")?;
    click(app, "Notebook")?;
    click(app, "Review release")?;
    wait(app, "Install approved release")?;
    app.shot(&out.join("review.png"), None)?;
    click(app, "Allow saving on this device")?;
    click(app, "Install approved release")?;
    wait(app, "Title")?;
    app.type_text("Private draft")?;
    app.shot(&out.join("beside.png"), None)?;
    click(app, "Hide")?;
    app.run("extensions.open", &[])?;
    wait(app, "Discover")?;
    app.run("pane.close", &[])?;
    ensure!(app.state()?["panel"].is_null());
    pick_by_name(app, out)?;
    ensure!(title(app)? == "Private draft");
    app.run("extensions.open", &[])?;
    click(app, "Installed")?;
    wait(app, "Notebook")?;
    Ok(())
}
/// Jump anywhere has the installed extension under its own name.
fn pick_by_name(app: &AppSocket, out: &Path) -> Result<()> {
    app.run("jump", &[])?;
    app.type_text("notebook")?;
    wait_for(app, |s| s["jump"]["items"][0]["title"] == "Notebook")?;
    app.shot(&out.join("jump.png"), None)?;
    app.key("Enter")?;
    Ok(())
}
fn update(app: &AppSocket, root: &Path, out: &Path) -> Result<()> {
    load(root, "update")?;
    click(app, "Refresh")?;
    click(app, "Updates")?;
    wait(app, "Notebook")?;
    app.shot(&out.join("updates.png"), None)?;
    click(app, "Notebook")?;
    click(app, "Review update")?;
    click(app, "Close and continue")?;
    wait(app, "Allow saving on this device")?;
    click(app, "Allow saving on this device")?;
    broken_update(app, root, out)?;
    click(app, "Install anyway")?;
    ensure!(title(app)? == "Private draft");
    ensure!(executable_count(root)? == 1, "superseded executable was left behind");
    let release: Value = serde_json::from_str(include_str!("../../../app/tests/fixtures/releases/update.json"))?;
    let manifest: Value = serde_json::from_str(release["payload"].as_str().context("update payload")?)?;
    ensure!(app.state()?["panel"]["digest"] == manifest["digest"] && manifest["digest"].is_string());
    Ok(())
}
fn report(app: &AppSocket, out: &Path) -> Result<()> {
    app.run("extensions.open", &[])?;
    click(app, "Installed")?;
    click(app, "Notebook")?;
    click(app, "Report")?;
    wait(app, "Open issue in browser")?;
    app.shot(&out.join("report.png"), None)?;
    ensure!(app.state()?["links"]["opened"] == 0);
    click(app, "Open issue in browser")?;
    let state = app.state()?;
    let public = state["links"]["last"].as_str().context("missing browser preview")?;
    ensure!(public.starts_with("https://github.com/yori-project/plugins/issues/new?title="));
    ensure!(
        public.contains("&body=")
            && public.contains("Notebook")
            && public.contains("v0.4.1")
            && public.contains("yori-notebook-plugin")
    );
    ensure!(!public.contains("Private") && !public.contains("labels=") && !public.contains("assignees="));
    click(app, "Security")?;
    click(app, "Open private advisory")?;
    ensure!(app.state()?["links"]["last"] == "https://github.com/yori-project/plugins/security/advisories/new");
    app.key("Escape")?;
    app.key("Escape")?;
    Ok(())
}
fn block(app: &AppSocket, root: &Path, out: &Path) -> Result<()> {
    load(root, "blocked")?;
    click(app, "Refresh")?;
    click(app, "Discover")?;
    click(app, "Notebook")?;
    wait(app, "Blocked release")?;
    app.shot(&out.join("blocked.png"), None)?;
    app.key("Escape")?;
    click(app, "Install from URL")?;
    click(app, "Close and continue")?;
    app.type_text("https://github.com/Yori-Project/yori-notebook-plugin/")?;
    click(app, "Review release")?;
    wait(app, "Blocked release")?;
    Ok(())
}
pub(crate) fn restart(app: &AppSocket, pid: u32, root: &Path) -> Result<()> {
    app.input(json!([{"type":"window","action":"resize","width":640,"height":400}]))?;
    app.run("extensions.open", &[])?;
    click(app, "Installed")?;
    wait(app, "Notebook")?;
    // Backward navigation wraps to the last control, scrolling the card into view.
    app.key("Up")?;
    let scrolled = wait(app, "Notebook")?;
    let card = state::button(&scrolled, "Notebook").context("missing installed release")?;
    ensure!(card["rect"]["height"].as_f64().unwrap_or_default() > 0.);
    app.click(&card["rect"])?;
    wait(app, "Blocked release")?;
    let labels = app.state()?;
    ensure!(!state::labels(&labels).iter().any(|l| matches!(*l, "Review & open" | "Open anyway" | "Review update")));
    app.shot(&std::env::current_dir()?.join("target/registry-proof/offline.png"), None)?;
    click(app, "Remove")?;
    click(app, "Cancel")?;
    wait(app, "Check latest")?;
    ensure!(!state::labels(&app.state()?).contains(&"Open anyway"));
    app.key("Escape")?;
    click(app, "Install from URL")?;
    app.type_text("https://github.com/yori-project/yori-notebook-plugin")?;
    click(app, "Review release")?;
    wait(app, "Blocked release")?;
    wait(app, "Remove")?;
    app.shot(&std::env::current_dir()?.join("target/registry-proof/blocked-url.png"), None)?;
    click(app, "Remove")?;
    click(app, "Cancel")?;
    click(app, "Remove")?;
    app.shot(&std::env::current_dir()?.join("target/registry-proof/remove.png"), None)?;
    click(app, "Confirm removal")?;
    wait(app, "Discover")?;
    ensure!(!state::labels(&app.state()?).contains(&"Notebook"));
    ensure!(executable_count(root)? == 0);
    ensure!(boundary(app, pid, root)?["children"] == json!([]));
    Ok(())
}

const UPDATE: &str = "notebook-update-x86_64-unknown-linux-musl";
pub(crate) fn assets(root: &Path) -> Result<()> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/tests/fixtures");
    for name in ["notebook-v4-x86_64-unknown-linux-musl", UPDATE] {
        fs::copy(fixtures.join(name), root.join(name))?;
    }
    Ok(())
}
fn proof_file(root: &Path, prefix: &str, name: &str) -> Result<Vec<u8>> {
    for item in fs::read_dir(root.join("app"))? {
        let item = item?;
        if item.file_name().to_string_lossy().starts_with(prefix) && item.path().join(name).exists() {
            return Ok(fs::read(item.path().join(name))?);
        }
    }
    anyhow::bail!("no saved file")
}
fn broken_update(app: &AppSocket, root: &Path, out: &Path) -> Result<()> {
    let previous = proof_file(root, "fixture-index-", "manifest")?;
    let snapshot = proof_file(root, "fixture-data-", "notes.json")?;
    fs::write(root.join(UPDATE), b"truncated")?;
    click(app, "Install anyway")?;
    wait_for(app, |s| state::labels(s).iter().any(|label| label.ends_with("was kept · reopen it")))?;
    ensure!(proof_file(root, "fixture-index-", "manifest")? == previous);
    ensure!(proof_file(root, "fixture-data-", "notes.json")? == snapshot);
    app.shot(&out.join("failed-update.png"), None)?;
    assets(root)?;
    click(app, "Back")?;
    click(app, "Review update")?;
    click(app, "Allow saving on this device")?;
    Ok(())
}

fn executable_count(root: &Path) -> Result<usize> {
    let mut count = 0;
    for item in fs::read_dir(root.join("app"))? {
        let item = item?;
        if item.file_name().to_string_lossy().starts_with("fixture-release-")
            && item.path().join("executable").try_exists()?
        {
            count += 1;
        }
    }
    Ok(count)
}
