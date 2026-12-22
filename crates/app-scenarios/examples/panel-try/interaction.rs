//! Explicit clipboard and small-window interactions on the scratch X server.
use super::*;
pub(super) fn paste(app: &AppSocket, out: &Path) -> Result<x11_clipboard::Clipboard> {
    ensure!(std::env::var("YORI_PANEL_PROOF_XVFB").as_deref() == Ok("1"));
    let c = x11_clipboard::Clipboard::new()?;
    let atoms = &c.setter.atoms;
    let url = "https://GitHub.com/Yori-Project/Yori-Notebook-Plugin/";
    c.store(atoms.clipboard, atoms.utf8_string, url.as_bytes())?;
    let a = &c.getter.atoms;
    ensure!(c.load(a.clipboard, a.utf8_string, a.property, Duration::from_secs(3))? == url.as_bytes());
    app.input(json!([{"type":"focus","focused":true}]))?;
    click(app, "Test results")?;
    click(app, "Repository")?;
    let old = "https://github.com/example/offline-checks";
    ensure!(app.state()?["panel"]["repository"] == old);
    app.input(json!([
        {"type":"key","key":"cmd-v"},
        {"type":"focus","focused":false},
        {"type":"focus","focused":true}
    ]))?;
    let after = wait_for(app, |s| s["reading_clipboard"] == false)?;
    ensure!(after["panel"]["repository"] == old && after["panel"]["problem"].is_null());
    app.key("cmd-v")?;
    wait_for(app, |s| s["panel"]["repository"] == "https://github.com/yori-project/yori-notebook-plugin")
        .context("mapped Paste should replace the focused URL")?;
    app.shot(&out.join("paste.png"), None)?;
    // A malformed paste cannot silently become the first line, replace
    // the URL, or strand the user with a disabled review button.
    let invalid = b"https://github.com/example/offline-checks\nprivate-tail";
    c.store(atoms.clipboard, atoms.utf8_string, invalid.as_slice())?;
    app.key("cmd-v")?;
    let rejected = wait_for(app, |s| s["panel"]["problem"].is_string())?;
    ensure!(rejected["panel"]["repository"] == "https://github.com/yori-project/yori-notebook-plugin");
    ensure!(!rejected.to_string().contains("private-tail"));
    c.store(atoms.clipboard, atoms.utf8_string, url.as_bytes())?;
    Ok(c)
}

pub(super) fn compact(app: &AppSocket, out: &Path) -> Result<()> {
    app.type_text("Compact")?;
    app.key("Enter")?;
    wait_for(app, |s| s["panel"]["turn"] == 1)?;
    click(app, "Next")?;
    click(app, "Columns")?;
    click(app, "Column name")?;
    app.type_text("Done")?;
    click(app, "Add column")?;
    wait_for(app, |s| s["panel"]["turn"] == 3)?;
    wait(app, "Use a unique name · 1–32 bytes")?;
    wait(app, "Add column")?;
    app.shot(&out.join("compact-columns.png"), None)?;
    click(app, "Back")?;
    click(app, "List")?;
    wait(app, "Notes · Compact")?;
    click(app, "Board")?;
    click(app, "Search notes")?;
    app.type_text("Compactx")?;
    app.key("Enter")?;
    let empty = wait_for(app, |s| s["panel"]["turn"] == 7)?;
    ensure!(!state::labels(&empty).contains(&"Notes · Compact"));
    ensure!(
        empty["panel"]["components"].as_array().unwrap().iter().any(|c| c["kind"] == "list" && c["items"] == json!([]))
    );
    app.key("Backspace")?;
    app.key("Enter")?;
    wait(app, "Notes · Compact")?;
    app.shot(&out.join("compact-list.png"), None)?;
    Ok(())
}
