//! The schema editors check a layout by, `layouts/layout-schema-1.json` in
//! the app's sources: made here by the reader's own limits and words, and
//! compared with the reader.

mod look;
mod made;

use super::super::read::{BLOCKS, KNOWN};
use super::mistakes::MISTAKES;
use super::*;
use made::{Site, schema};
use serde_json::{Value, json};

fn validator() -> jsonschema::Validator {
    let schema = serde_json::from_str(SHIPPED).unwrap();
    // Building a Draft 7 validator also validates against its meta-schema.
    jsonschema::draft7::new(&schema).unwrap()
}

const SHIPPED: &str = include_str!("../../../../layouts/layout-schema-1.json");

/// The mistakes only the reader finds: JSON Schema can't say them.
const READER_ONLY: [&str; 5] = ["field-twice", "id-twice", "min-over-max", "edge-with-nothing-beside", "no-such-child"];

fn as_file(schema: &Value) -> String {
    serde_json::to_string_pretty(schema).unwrap() + "\n"
}

#[test]
fn the_shipped_schema_is_the_one_the_reader_goes_by() {
    assert!(SHIPPED == as_file(&schema()), "out of date: `just layout-schema` writes it");
}

#[test]
#[ignore = "writes the shipped schema: just layout-schema"]
fn write_the_shipped_schema() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/layouts/layout-schema-1.json");
    std::fs::write(path, as_file(&schema())).unwrap();
}

/// Whether the reader takes `text` and knows all of it.
fn reads(text: &str) -> Result<(), String> {
    match read(text) {
        Ok(layout) if layout.notices.is_empty() => Ok(()),
        Ok(layout) => Err(format!("{:?}", layout.notices)),
        Err(mistake) => Err(mistake.wrong.kind.into()),
    }
}

#[test]
fn a_file_with_a_mistake_is_wrong_by_the_schema_too_but_for_what_it_cant_say() {
    let validator = validator();
    for (root, kind, _) in MISTAKES {
        // Some of them no parser takes.
        let valid = serde_json::from_str(&file(root)).is_ok_and(|file| validator.is_valid(&file));
        assert_eq!(valid, READER_ONLY.contains(kind), "{kind}: {root}");
    }
    for (text, valid) in [
        (r#"{ "root": { "type": "panes" } }"#, false),
        (r#"{ "format": 1 }"#, false),
        (r#"{ "format": 2, "root": { "type": "panes" } }"#, false),
        (r#"{ "format": 1, "root": { "type": "panes" }, "glow": 1 }"#, false),
        (r#"{ "format": 1, "$schema": "a", "note": "b", "root": { "type": "panes" } }"#, true),
    ] {
        assert_eq!(validator.is_valid(&serde_json::from_str(text).unwrap()), valid, "{text}");
        assert_eq!(reads(text).is_ok(), valid, "{text}");
    }
}

/// Values of every kind a field takes, and beside each one it doesn't.
fn values() -> Vec<Value> {
    let words = ["rest", "gap", "inset", "left", "right", "top", "bottom", "center", "top-left", "none", "all"];
    let more = ["picked", "chosen", "window", "shrink", "fold", "close", "a", "Not an id", ""];
    let words = words.into_iter().chain(more).map(|word| json!(word));
    let others = [
        json!(-1),
        json!(0),
        json!(0.5),
        json!(1),
        json!(100),
        json!(101),
        json!(10000),
        json!(10001),
        json!(true),
        json!(null),
        json!({ "rest": 2 }),
        json!({ "rest": 0 }),
        json!({ "rest": 1001 }),
        json!({ "rest": 1, "content": 1 }),
        json!({ "content": 0.4 }),
        json!({ "content": 1.1 }),
        json!({ "inside": 0 }),
        json!({ "inside": "a" }),
        json!({ "cover": 684 }),
        json!({ "cover": -1 }),
        json!({ "share": 0.5 }),
        json!({ "share": 0 }),
        json!({}),
        json!({ "left": 1, "top": "gap" }),
        json!({ "middle": 1 }),
        json!([]),
        json!(["logo", "collapse"]),
        json!(["logo", "logo"]),
        json!([{ "below": 900 }]),
        json!([{ "below": 0 }]),
        json!([{ "below": 900, "hidden": true }]),
        json!([{ "below": 900, "size": 300, "folded": true }]),
        json!([{ "below": 900, "size": { "content": 0.5 } }]),
        json!([{ "below": 900, "width": 300, "height": { "share": 1 } }]),
        json!([{ "hidden": true }]),
        json!([{ "below": 900, "glow": 1 }]),
        json!([{ "type": "empty" }]),
        json!([{ "type": "empty", "width": 9, "height": 9 }]),
        json!(vec![json!({ "below": 900 }); 17]),
    ];
    words.chain(others).collect()
}

/// A file whose node of the type `kind` has `field` said as `value`, where
/// `site` says, with a node on each side.
fn with_field(site: Site, kind: &str, field: &str, value: &Value) -> Value {
    let mut node = json!({ "type": kind });
    if ["row", "column", "stack"].contains(&kind) {
        node["children"] = json!([{ "type": "empty", "id": "a" }]);
    }
    if site == Site::Over {
        node["width"] = json!(100);
        node["height"] = json!(100);
    }
    node[field] = value.clone();
    let beside = json!({ "type": "empty" });
    let root = match site {
        Site::Window => node,
        Site::Row => json!({ "type": "row", "children": [beside, node, beside] }),
        Site::Column => json!({ "type": "column", "children": [beside, node, beside] }),
        Site::Stack => json!({ "type": "stack", "children": [beside, node, beside] }),
        Site::Over => json!({ "type": "empty", "floats": [node] }),
    };
    json!({ "format": 1, "root": root })
}

#[test]
fn the_schema_and_the_reader_take_the_same_of_every_field_wherever_it_is() {
    let validator = validator();
    let kinds: Vec<&str> = ["row", "column", "stack"].into_iter().chain(BLOCKS.map(|block| block.as_str())).collect();
    let mut values = values();
    let mut taken = std::collections::HashSet::new();
    values.dedup();
    for site in Site::ALL {
        for kind in &kinds {
            for field in KNOWN.iter().chain([&"look"]).filter(|field| **field != "type") {
                for value in &values {
                    let file = with_field(site, kind, field, value);
                    let read = reads(&file.to_string());
                    if read.is_ok() {
                        taken.insert(*field);
                    }
                    let only_reader = read.as_ref().is_err_and(|kind| READER_ONLY.contains(&kind.as_str()));
                    assert_eq!(validator.is_valid(&file), read.is_ok() || only_reader, "{read:?}: {file}");
                    if read.is_err_and(|kind| kind == "field-means-nothing") {
                        break;
                    }
                }
            }
        }
    }
    let unmet: Vec<_> = KNOWN.iter().filter(|field| !taken.contains(*field) && **field != "type").collect();
    assert!(unmet.is_empty(), "no example of {unmet:?}");
}

#[test]
fn every_example_in_the_guide_is_a_complete_layout() {
    let guide = include_str!("../../../../layouts/guide-1.md");
    let validator = validator();
    let examples = guide.split("```json\n").skip(1);
    assert!(examples.clone().count() > 0);
    for example in examples {
        let (text, _) = example.split_once("```").unwrap();
        reads(text).unwrap();
        assert!(validator.is_valid(&serde_json::from_str(text).unwrap()), "{text}");
    }
}

#[test]
fn numeric_bounds_are_checked_before_rounding() {
    let validator = validator();
    for size in [json!(10000), json!({"rest":1e-45}), json!({"rest":1000}), json!({"content":1})] {
        let file = with_field(Site::Column, "agents", "size", &size);
        reads(&file.to_string()).unwrap();
        assert!(validator.is_valid(&file), "{file}");
    }
    for size in [json!(10000.0001), json!({"rest":1e-60}), json!({"rest":1000.00001}), json!({"content":1.00000001})] {
        let file = with_field(Site::Column, "agents", "size", &size);
        assert!(reads(&file.to_string()).is_err(), "{file}");
        assert!(!validator.is_valid(&file), "{file}");
    }
}

#[test]
fn every_builtin_passes_the_schema_and_reader_without_notices() {
    let validator = validator();
    for (name, text) in built_ins() {
        let file: Value = serde_json::from_str(text).unwrap();
        assert_eq!(file["$schema"], format!("../{SCHEMA}"), "{name}");
        assert!(validator.is_valid(&file), "{name}");
        let layout = read(text).unwrap_or_else(|why| panic!("{name}: {why:?}"));
        assert_eq!(layout.notices, [], "{name}");
        assert_eq!(layout.more_notices, 0, "{name}");
    }
}

#[test]
fn root_looks_agree_with_the_reader() {
    let validator = validator();
    let root =
        json!({"type":"row","children":[{"type":"panes"},{"type":"panes"},{"type":"terminal","shows":"chosen"}]});
    let check = |look: Value, expected| {
        let mut file = json!({"format":1,"root":root});
        file["root"]["look"] = look;
        assert_eq!(reads(&file.to_string()).is_ok(), expected, "{file}");
        assert_eq!(validator.is_valid(&file), expected, "{file}");
    };
    check(
        json!({"theme":"system","colors":{"ui.pane":"#111111","look.cursor":"ui.text"},
        "background":{"dark":[{"image":"sky/day.svg","fit":"center","scale":0.01}],"light":"none"},
        "each-pane":{"background":{"color":"ui.pane","opacity":0.5},"program-background":{"light":0.6}}}),
        true,
    );
    check(
        json!({"background":{"gradient":"radial","from":[0.5,0.3],"radius":2,
        "stops":[{"color":"#12345678","at":0},{"color":{"light":"ui.accent","dark":"none"}}]}}),
        true,
    );
    for look in [
        json!({"border":{"width":201,"color":"none"}}),
        json!({"corners":{"bottom-right":10001}}),
        json!({"shadow":vec![json!({"color":"none"});17]}),
        json!({"shadow":{"color":"none","blur":401}}),
        json!({"each-pane":{"focused":{"blur-behind":201}}}),
        json!({"sizes":{"pane.gap":-1}}),
        json!({"background":{"image":"sky.png","blur":1.01}}),
        json!({"theme":"../other"}),
        json!({"colors":{"look.palette":[]}}),
        json!({"colors":{"ui.unknown":"none"}}),
        json!({"background":{"light":{"image":"../sky.png"}}}),
        json!({"background":{"image":"one","color":"none"}}),
        json!({"background":{"gradient":"linear","stops":[{"color":"none"}]}}),
        json!({"background":{"image":"one","scale":0}}),
        json!({"background":{"image":"one","plays":false}}),
        json!({"background":{"image":"one","plays":"sometimes"}}),
        json!({"background":{"image":"sky/Com2.png"}}),
        json!({"each-pane":{"program-background":1.00000001}}),
        json!({"background":"#12345"}),
        json!({"background":vec!["none";65]}),
        json!({"each-pane":{"program-background":1.1}}),
        json!({"each-pane":{"theme":"light"}}),
        json!({"background":{"gradient":"conic"}}),
    ] {
        check(look, false);
    }
}

#[test]
fn s252_covers_every_look_field() {
    use std::collections::BTreeSet;
    fn keys(v: &Value, out: &mut BTreeSet<String>, schema: bool) {
        match v {
            Value::Object(fields) => {
                let properties = if schema { v.get("properties").and_then(Value::as_object) } else { Some(fields) };
                if let Some(props) = properties {
                    out.extend(props.keys().cloned());
                }
                for (name, value) in fields {
                    if name != "colors" {
                        keys(value, out, schema);
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| keys(item, out, schema)),
            _ => {}
        }
    }
    let text = include_str!("every-look.json");
    reads(text).unwrap();
    let layout: Value = serde_json::from_str(text).unwrap();
    for key in schema()["properties"]["window"]["properties"].as_object().unwrap().keys() {
        assert!(layout["window"].get(key).is_some(), "window.{key}");
    }
    assert!(validator().is_valid(&layout));
    let mut defs = serde_json::Map::new();
    look::add_to(&mut defs);
    let (mut required, mut used) = (BTreeSet::new(), BTreeSet::new());
    // Repeated names such as border must be present in all three positions.
    let node = &layout["root"];
    assert!(node["head"].is_array());
    for child in node["children"].as_array().unwrap() {
        if matches!(child["type"].as_str(), Some("panes" | "terminal")) {
            assert!(child["bar"].is_array() && child["drop-order"].is_array(), "{child}");
        } else {
            assert!(child["pieces"].is_array(), "{child}");
        }
    }
    let fields = &defs["look"]["properties"];
    let panes = &fields["each-pane"]["properties"];
    let used_panes = &node["look"]["each-pane"];
    for key in fields.as_object().unwrap().keys() {
        assert!(
            node["look"].get(key).is_some()
                || node["children"].as_array().unwrap().iter().any(|n| n["look"].get(key).is_some()),
            "look.{key}"
        );
    }
    for key in panes.as_object().unwrap().keys() {
        assert!(used_panes.get(key).is_some(), "each-pane.{key}");
    }
    for key in panes["focused"]["properties"].as_object().unwrap().keys() {
        assert!(used_panes["focused"].get(key).is_some(), "focused.{key}");
    }
    keys(&Value::Object(defs), &mut required, true);
    keys(&layout, &mut used, false);
    assert!(required.is_subset(&used), "missing {:?}", required.difference(&used));
}

#[test]
fn theme_names_in_utf8() {
    let validator = validator();
    for (name, accepted) in [(format!("{}a", "あ".repeat(21)), true), ("あ".repeat(22), false)] {
        let value = json!({"format":1,"root":{"type":"panes","look":{"theme":name}}});
        assert!(validator.is_valid(&value));
        assert_eq!(read(&value.to_string()).is_ok(), accepted);
    }
    assert!(SHIPPED.contains("64 UTF-8 bytes"));
}

#[test]
fn window_words_are_forward_compatible_but_types_are_checked() {
    let validator = validator();
    let file = |window| json!({"format":1, "window":window, "root":{"type":"empty"}});
    for window in [json!(null), json!([]), json!({"title-bar":false}), json!({"behind":{}}), json!({"if-no-blur":1})] {
        let text = file(window);
        assert!(read(&text.to_string()).is_err(), "{text}");
        assert!(!validator.is_valid(&text), "{text}");
    }
    let future = file(json!({"behind":"glass","title-bar":"left","if-no-blur":"dim","children":{"x":0}}));
    assert_eq!(read(&future.to_string()).unwrap().notices.len(), 4);
    assert!(!validator.is_valid(&future));
    for behind in ["see-through", "blur"] {
        for bar in ["hidden", "shown"] {
            for fallback in ["solid", "see-through"] {
                let text = file(json!({"behind":behind, "title-bar":bar, "if-no-blur":fallback}));
                reads(&text.to_string()).unwrap();
                assert!(validator.is_valid(&text), "{text}");
            }
        }
    }
}

#[test]
fn piece_names_and_drop_order_are_specific_to_the_block() {
    let schema = validator();
    for (root, valid) in [
        (json!({"type":"panes","bar":["branch","title","close"],"drop-order":["branch"]}), true),
        (json!({"type":"terminal","bar":[]}), true),
        (json!({"type":"tabs","pieces":["spacer","mic","spacer"]}), true),
        (json!({"type":"panes","bar":["title","title"]}), false),
        (json!({"type":"panes","bar":["branch"],"drop-order":["folder"]}), false),
        (json!({"type":"terminal","drop-order":["driver"]}), false),
        (json!({"type":"tabs","pieces":["driver"]}), false),
        (json!({"type":"account","pieces":["settings","settings"]}), false),
        (json!({"type":"machines","pieces":["heading"]}), false),
        (json!({"type":"files","pieces":["sessions"]}), false),
        (json!({"type":"agents","pieces":["shared"]}), false),
    ] {
        let file = json!({"format":1,"root":root});
        assert_eq!(reads(&file.to_string()).is_ok(), valid, "{file}");
        assert_eq!(schema.is_valid(&file), valid, "{file}");
    }
}

#[test]
fn a_spacer_does_not_allow_other_pieces_to_repeat() {
    let file = r#"{"format":1,"root":{"type":"panes","bar":["title","spacer","title"]}}"#;
    assert!(read(file).is_err());
}
