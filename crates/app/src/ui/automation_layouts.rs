//! Read-only layout discovery and validation for the automation socket.
use crate::automation::error;
use crate::config;
use crate::language::Languages;
use crate::model::layouts::{self, GUIDE, SCHEMA};
use crate::model::workspace::Workspace;
use serde_json::{Value, json};
use std::path::Path;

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

/// Run on the connection thread so a file read never holds up a frame.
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
        assert!(reply["notices"][0].as_str().unwrap().contains("layout desk, line 1"));
        assert_eq!(reply["more_notices"], 2);
    }
}
