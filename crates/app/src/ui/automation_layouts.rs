//! Layout discovery, guide/schema reading, reading, validated writing, and
//! validation shared by the local automation socket and the generic App Bridge.
use crate::automation::error;
use crate::config;
use crate::language::Languages;
use crate::model::layouts::names::{NameRefused, new_name};
use crate::model::layouts::{self, FILE, GUIDE, SCHEMA};
use crate::model::workspace::Workspace;
use serde_json::{Value, json};
use std::path::Path;

const GUIDE_TEXT: &str = include_str!("../../layouts/guide-1.md");
const SCHEMA_TEXT: &str = include_str!("../../layouts/layout-schema-1.json");

pub(super) fn list(config: &Path, workspace: &Workspace) -> Value {
    let dir = config.join(config::layouts::FOLDER);
    let built_in: Vec<_> = layouts::built_ins().map(|(name, _)| name).collect();
    json!({
        "ok": true,
        "dir": dir.to_string_lossy(),
        "guide": dir.join(GUIDE).to_string_lossy(),
        "schema": dir.join(SCHEMA).to_string_lossy(),
        "showing": workspace.win().layout.showing(),
        "built_in": built_in,
        "custom": workspace.custom_layouts(),
    })
}

pub(super) fn guide(config: &Path, include_schema: bool) -> Value {
    let dir = config.join(config::layouts::FOLDER);
    let mut reply = json!({
        "ok": true,
        "path": dir.join(GUIDE).to_string_lossy(),
        "schema_path": dir.join(SCHEMA).to_string_lossy(),
        "text": GUIDE_TEXT,
    });
    if include_schema {
        reply["schema"] = json!(SCHEMA_TEXT);
    }
    reply
}

pub(super) fn read(config: &Path, body: &Value) -> Value {
    let Some(name) = body.get("name").and_then(Value::as_str) else {
        return error("`read` needs a string `name`");
    };
    if let Some((spelling, text)) = layouts::built_ins().find(|(id, _)| layouts::names::same(id, name)) {
        return json!({"ok": true, "name": spelling, "built_in": true, "text": text});
    }
    match config::layouts::text_for_check(config, name) {
        Ok((folder, text)) => json!({"ok": true, "name": folder, "built_in": false, "text": text}),
        Err(why) => error(&Languages::english(&why.says.into())),
    }
}

/// Validate and atomically save a custom layout on the config worker thread.
pub(super) fn write_on_disk(config: &Path, body: &Value) -> Value {
    let Some(name) = body.get("name").and_then(Value::as_str) else {
        return error("`write` needs a string `name`");
    };
    let Some(text) = body.get("text").and_then(Value::as_str) else {
        return error("`write` needs a string `text`");
    };
    if let Err(why) = new_name(name) {
        return match why {
            NameRefused::Yoris => error(&format!("`{name}` is a built-in layout name and is read-only")),
            NameRefused::NotAName => error(&format!("`{name}` is not a valid layout name")),
        };
    }
    let checked = validate(name, text);
    if checked["ok"] != true {
        return checked;
    }
    let canonical = match config::layouts::save_text(config, name, text) {
        Ok(folder) => folder,
        Err(why) => return error(&Languages::english(&why)),
    };
    let path = config.join(config::layouts::FOLDER).join(&canonical).join(FILE);
    let mut reply = checked;
    reply["name"] = json!(canonical);
    reply["path"] = json!(path.to_string_lossy());
    reply
}

/// Run on the connection/worker thread so a file read never holds up a frame.
pub(super) fn check(config: &Path, body: &Value) -> Value {
    match (body.get("text"), body.get("name")) {
        (Some(Value::String(text)), None) => validate(layouts::FILE, text),
        (None, Some(Value::String(name))) => match config::layouts::text_for_check(config, name) {
            Ok((folder, text)) => validate(&folder, &text),
            Err(why) => error(&Languages::english(&why.says.into())),
        },
        _ => error("`check-layout` needs exactly one string, `text` or `name`"),
    }
}

fn validate(name: &str, text: &str) -> Value {
    match layouts::read(text) {
        Ok(layout) => {
            let notices: Vec<_> = layout.notices.iter().map(|n| Languages::english(&n.said(name))).collect();
            let mut reply = json!({"ok": true, "notices": notices});
            if layout.more_notices > 0 {
                reply["more_notices"] = json!(layout.more_notices);
            }
            reply
        }
        Err(mistake) => {
            let mut reply = error(&Languages::english(&mistake.wrong.says.into()));
            if let Some(at) = mistake.at {
                reply["path"] = json!(at.path);
                reply["line"] = json!(at.line);
                reply["column"] = json!(at.column);
            }
            reply
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_layout_showing_and_separates_custom_names() {
        let (mut w, _) = crate::model::workspace::tests::connected_one();
        w.layouts_read(layouts::Found { names: vec!["desk".into()], ..Default::default() });
        w.switch_layout("GLASS").unwrap();
        let dir = Path::new("config");
        let reply = list(dir, &w);
        assert_eq!(reply["showing"], "glass");
        assert_eq!(reply["dir"], json!(dir.join("layouts")));
        assert_eq!(reply["custom"], json!(["desk"]));
        assert_eq!(
            reply["built_in"],
            json!(["yori", "focus", "agents", "scene", "zen-cockpit", "command-deck", "glass"])
        );
    }

    #[test]
    fn checks_one_source_and_reports_the_readers_location() {
        let check = |body| check(Path::new("config"), &body);
        for invalid in [
            json!({}),
            json!({"text":false}),
            json!({"name":null,"text":layouts::YORIS_FILE}),
            json!({"name":"desk","text":layouts::YORIS_FILE}),
        ] {
            assert_eq!(check(invalid)["ok"], false);
        }
        assert_eq!(check(json!({"text":layouts::YORIS_FILE})), json!({"ok":true,"notices":[]}));
        let syntax = check(json!({"text":"{"}));
        assert_eq!(syntax["path"], "");
        assert!(syntax["error"].as_str().unwrap().contains("JSON"));
        let duplicate = r#"{"format":1,"root":{"type":"row","id":"x","children":[
{"type":"panes","id":"x"}]}}"#;
        let reply = check(json!({"text":duplicate}));
        assert_eq!(
            reply,
            json!({"ok":false, "error":"`id` is `x` on two blocks: each needs its own",
            "path":"root.children[0].id","line":2,"column":22})
        );
        let over = check(json!({"text":" ".repeat(layouts::MAX_FILE as usize + 1)}));
        assert_eq!(over["ok"], false);
        assert!(over["error"].as_str().unwrap().contains("4 MiB"));
        assert!(over.get("line").is_none());
    }

    #[test]
    fn counts_only_the_notices_beyond_the_readers_limit() {
        let text = r#"{"format":1,"root":{"type":"panes"},"a":1,"b":2,"c":3,"d":4,"e":5,"f":6,"g":7}"#;
        let reply = validate("desk", text);
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["notices"].as_array().unwrap().len(), 5);
        assert_eq!(reply["more_notices"], 2);
    }

    #[test]
    fn reads_built_ins_and_validates_before_writing_custom_layouts() {
        let built_in = read(Path::new("config"), &json!({"name": "GLASS"}));
        assert_eq!(built_in["ok"], true);
        assert_eq!(built_in["built_in"], true);
        assert_eq!(built_in["name"], "glass");
        assert!(built_in["text"].as_str().unwrap().contains("\"behind\""));

        let refused = write_on_disk(Path::new("config"), &json!({"name": "glass", "text": layouts::YORIS_FILE}));
        assert_eq!(refused["ok"], false);
        assert!(refused["error"].as_str().unwrap().contains("built-in"));

        for illegal in ["CON", "nul.txt", "foo.", "a:b", " lead", "trail ", ".hidden"] {
            let reply = write_on_disk(Path::new("config"), &json!({"name": illegal, "text": layouts::YORIS_FILE}));
            assert_eq!(reply["ok"], false, "{illegal} should be refused: {reply}");
        }
    }

    #[test]
    fn write_resolves_case_repairs_corrupt_files_rejects_links_and_caps_new_layouts() {
        let dir = std::env::temp_dir().join(format!("yori-test-layouts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let created = write_on_disk(&dir, &json!({"name": "my-deck", "text": layouts::YORIS_FILE}));
        assert_eq!(created["ok"], true, "{created}");
        assert_eq!(created["name"], "my-deck");

        // Corrupt existing file with invalid UTF-8 and verify write repairs it cleanly.
        std::fs::write(dir.join("layouts/my-deck/layout.json"), [0xff, 0xfe]).unwrap();
        let repaired =
            write_on_disk(&dir, &json!({"name": "My-Deck", "text": r#"{"format":1,"root":{"type":"panes"}}"#}));
        assert_eq!(repaired["ok"], true, "{repaired}");
        assert_eq!(repaired["name"], "my-deck");
        let entries: Vec<_> = std::fs::read_dir(dir.join("layouts")).unwrap().collect();
        assert_eq!(entries.len(), 1, "must overwrite canonical folder without duplicating");

        // Symlinked folder must be refused rather than creating a differently-cased twin.
        #[cfg(unix)]
        {
            let ext = dir.join("external-layout");
            std::fs::create_dir_all(&ext).unwrap();
            std::fs::write(ext.join("layout.json"), layouts::YORIS_FILE).unwrap();
            std::os::unix::fs::symlink(&ext, dir.join("layouts/Linked")).unwrap();
            let linked = write_on_disk(&dir, &json!({"name": "linked", "text": layouts::YORIS_FILE}));
            assert_eq!(linked["ok"], false, "{linked}");
            assert!(!dir.join("layouts/linked").exists() || dir.join("layouts/Linked").is_symlink());
            let _ = std::fs::remove_file(dir.join("layouts/Linked"));
        }

        // Fill up to MAX_LAYOUTS (256) and ensure creating a 257th fails while overwriting succeeds.
        for i in 1..256 {
            std::fs::create_dir_all(dir.join("layouts").join(format!("l-{i:03}"))).unwrap();
        }
        let over = write_on_disk(&dir, &json!({"name": "one-too-many", "text": layouts::YORIS_FILE}));
        assert_eq!(over["ok"], false, "{over}");
        let overwrite_ok = write_on_disk(&dir, &json!({"name": "MY-DECK", "text": layouts::YORIS_FILE}));
        assert_eq!(overwrite_ok["ok"], true, "{overwrite_ok}");
        assert_eq!(overwrite_ok["name"], "my-deck");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
