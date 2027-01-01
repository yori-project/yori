//! Authoring through app.sock never changes the window being inspected.
use super::*;
use yori_app::model::layouts::MAX_FILE;

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_automation() {
    let app = Smoke::new("layout-automation");
    app.until_ready();
    let dir = app.config.join("layouts");
    let list = || app.ask(json!({"cmd":"layouts"}));
    let expected = json!({
        "ok": true, "dir":dir, "guide":dir.join("guide-1.md"), "schema":dir.join("layout-schema-1.json"),
        "showing":"yori", "built_in":["yori","focus","agents","scene","zen-cockpit","command-deck","glass"],
        "custom":[]
    });
    assert_eq!(list(), expected);
    let check = |text: &str| app.ask(json!({"cmd":"check-layout","text":text}));
    let valid = json!({"ok":true, "notices":[]});
    assert_eq!(check(WORK), valid);
    let broken = check("{");
    assert_eq!(broken["ok"], false);
    assert_eq!(broken["path"], "");
    assert_eq!(broken["line"], 1);
    assert_eq!(broken["column"], 1);
    assert!(broken["error"].as_str().unwrap().contains("JSON"));
    let twice = check(&WORK.replace(r#""type": "panes""#, r#""type": "panes", "id":"right""#));
    assert_eq!(twice["ok"], false);
    assert_eq!(twice["path"], "root.children[1].id");
    assert_eq!(twice["line"], 8);
    assert_eq!(twice["column"], 33);
    assert!(twice["error"].as_str().unwrap().contains("two blocks"));
    let with_extra = WORK.replace("\"format\"", "\"extra\":0,\"format\"");
    let unknown = check(&with_extra);
    assert_eq!(unknown["ok"], true);
    assert!(unknown["notices"][0].as_str().unwrap().contains("extra"));
    let mut full = format!("{WORK}{}", "\n".repeat(MAX_FILE as usize - WORK.len()));
    assert_eq!(check(&full), valid);
    full.push(' ');
    let over = check(&full);
    assert_eq!(over["ok"], false);
    assert!(over["error"].as_str().unwrap().contains("4 MiB"), "{over}");
    assert_eq!(list(), expected);

    let folder = dir.join("desk");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("layout.json");
    std::fs::write(&file, WORK).unwrap();
    let named = || app.ask(json!({"cmd":"check-layout","name":"Desk"}));
    assert_eq!(named(), valid);
    std::fs::write(&file, with_extra).unwrap();
    let notice = named();
    assert!(notice["notices"][0].as_str().unwrap().contains("layout desk, line 2"), "{notice}");
    app.until("listed", |s| s["window"]["layout"]["names"].as_array().unwrap().contains(&json!("desk")));
    assert_eq!(list()["custom"], json!(["desk"]));
    app.run_with("layout.switch", &["desk"]);
    app.until("desk shown", |s| shows_layout(s, "desk"));
    assert_eq!(list()["showing"], "desk");
    std::fs::write(&file, "{").unwrap();
    assert_eq!(named(), broken);
    assert_eq!(list()["showing"], "desk");
}
