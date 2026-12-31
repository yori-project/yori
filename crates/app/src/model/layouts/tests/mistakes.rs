//! A file for each rule, with where its mistake is; and what isn't one.

use super::*;
use crate::language::{Languages, Said};

/// Each root, the kind of its mistake, its column (all are on line 1) and the
/// way to it.
pub(super) const MISTAKES: &[(&str, &str, &str)] = &[
    (r#"[]"#, "not-an-object", "root"),
    (r#"{ "id": "a" }"#, "missing-field", "root"),
    (r#"{ "type": 4 }"#, "wrong-value", "root.type"),
    (r#"{ "type": "panes", "type": "panes" }"#, "field-twice", "root"),
    (r#"{ "type": "panes", "id": "Pan es" }"#, "wrong-value", "root.id"),
    (r#"{ "type": "row" }"#, "missing-field", "root"),
    (r#"{ "type": "row", "children": [] }"#, "wrong-value", "root.children"),
    (
        r#"{ "type": "row", "children": [{ "type": "panes", "id": "a" }, { "type": "chat", "id": "a" }] }"#,
        "id-twice",
        "root.children[1].id",
    ),
    (r#"{ "type": "row", "children": [{ "type": "chat", "size": "wide" }] }"#, "wrong-value", "root.children[0].size"),
    (r#"{ "type": "row", "children": [{ "type": "chat", "size": -1 }] }"#, "wrong-value", "root.children[0].size"),
    (r#"{ "type": "row", "children": [{ "type": "chat", "size": 10001 }] }"#, "wrong-value", "root.children[0].size"),
    (r#"{ "type": "row", "children": [{ "type": "chat", "size": 1e999 }] }"#, "wrong-value", "root.children[0].size"),
    (
        r#"{ "type": "row", "children": [{ "type": "chat", "size": { "rest": 0 } }] }"#,
        "wrong-value",
        "root.children[0].size",
    ),
    (
        r#"{ "type": "row", "children": [{ "type": "agents", "size": { "content": 0.4 } }] }"#,
        "wrong-value",
        "root.children[0].size",
    ),
    (
        r#"{ "type": "column", "children": [{ "type": "panes", "size": { "content": 0.4 } }] }"#,
        "wrong-value",
        "root.children[0].size",
    ),
    (
        r#"{ "type": "column", "children": [{ "type": "agents", "size": { "content": 1.1 } }] }"#,
        "wrong-value",
        "root.children[0].size",
    ),
    (
        r#"{ "type": "row", "children": [{ "type": "chat", "min": 400, "max": 300 }] }"#,
        "min-over-max",
        "root.children[0]",
    ),
    (
        r#"{ "type": "row", "children": [{ "type": "chat", "priority": 1.5 }] }"#,
        "wrong-value",
        "root.children[0].priority",
    ),
    (
        r#"{ "type": "column", "children": [{ "type": "files", "gap": 4 }, { "type": "panes" }] }"#,
        "field-means-nothing",
        "root.children[0].gap",
    ),
    (r#"{ "type": "row", "children": [{ "type": "chat", "gap": 4 }] }"#, "field-means-nothing", "root.children[0].gap"),
    (
        r#"{ "type": "row", "children": [{ "type": "chat", "drag-edge": "right" }] }"#,
        "edge-with-nothing-beside",
        "root.children[0].drag-edge",
    ),
    (
        r#"{ "type": "row", "children": [{ "type": "chat", "drag-edge": "top" }, { "type": "panes" }] }"#,
        "wrong-value",
        "root.children[0].drag-edge",
    ),
    (r#"{ "type": "panes", "size": 300 }"#, "field-means-nothing", "root.size"),
    (r#"{ "type": "panes", "head": ["logo"] }"#, "field-means-nothing", "root.head"),
    (r#"{ "type": "panes", "children": [] }"#, "field-means-nothing", "root.children"),
    (
        r#"{ "type": "column", "head": ["logo", "logo"], "children": [{ "type": "panes" }] }"#,
        "wrong-value",
        "root.head",
    ),
    (r#"{ "type": "stack", "first": "b", "children": [{ "type": "panes" }] }"#, "no-such-child", "root.first"),
    (
        r#"{ "type": "stack", "children": [{ "type": "panes", "priority": 1 }] }"#,
        "field-means-nothing",
        "root.children[0].priority",
    ),
    (r#"{ "type": "panes", "floats": [{ "type": "chat", "width": 9 }] }"#, "missing-field", "root.floats[0]"),
    (
        r#"{ "type": "panes", "floats": [{ "type": "chat", "width": 9, "height": 9, "gap": 1 }] }"#,
        "field-means-nothing",
        "root.floats[0].gap",
    ),
    (
        r#"{ "type": "panes", "floats": [{ "type": "chat", "width": 9, "height": 9, "at": "middle" }] }"#,
        "wrong-value",
        "root.floats[0].at",
    ),
    (r#"{ "type": "panes", "narrow": [{ "hidden": true }] }"#, "missing-field", "root.narrow[0]"),
    (r#"{ "type": "panes", "narrow": [{ "below": 0 }] }"#, "wrong-value", "root.narrow[0].below"),
    (r#"{ "type": "panes", "narrow": [{ "below": 900, "size": 4 }] }"#, "wrong-value", "root.narrow[0]"),
    (r#"{ "type": "panes", "padding": { "left": 1, "middle": 2 } }"#, "wrong-value", "root.padding"),
    (r#"{ "type": "panes", "note": 4 }"#, "wrong-value", "root.note"),
    (r#"{ "type": "hologram" }"#, "no-known-block", "root"),
    (r#"{ "type": "row", "children": [{ "type": "hologram" }, { "type": "hologram" }] }"#, "no-known-block", "root"),
];

#[test]
fn each_broken_rule_is_said_where_it_is() {
    for (root, kind, path) in MISTAKES {
        let mistake = mistake(root);
        let at = mistake.at.expect("a place in the text");
        assert_eq!((mistake.wrong.kind, at.path.as_str(), at.line), (*kind, *path, 1), "{root}");
    }
}

fn shown(said: impl Into<Said>) -> String {
    Languages::default().show(&said.into()).text().to_string()
}

#[test]
fn a_mistake_says_what_is_there_what_would_be_right_and_its_line_and_column() {
    let text = "{\n  \"format\": 1,\n  \"root\": { \"type\": \"row\", \"children\": [\n    { \"type\": \"agents\", \"id\": \"lists\", \"size\": \"wide\" }\n  ] }\n}";
    let mistake = read(text).unwrap_err();
    let at = mistake.at.unwrap();
    assert_eq!((at.line, at.column), (4, 48));
    let said = shown(mistake.wrong.says);
    assert!(
        said.starts_with("`size` of `lists` is \"wide\". It can be a number of pixels, \"rest\", {\"rest\": 2}"),
        "{said}"
    );
}

#[test]
fn json_syntax_errors_count_characters_on_the_failing_line() {
    for token in ["!", "—"] {
        let text = format!("{{\n  \"note\": \"—’\" {token}}}");
        let mistake = read(&text).unwrap_err();
        assert_eq!(mistake.wrong.kind, "not-json");
        let at = mistake.at.unwrap();
        assert_eq!((at.line, at.column), (2, 16), "{text}");
    }
}

#[test]
fn text_that_is_no_layout_says_so() {
    let kind = |text: &str| read(text).unwrap_err().wrong.kind;
    assert_eq!(kind(""), "not-json");
    assert_eq!(kind("{ \"format\": 1, }"), "not-json");
    assert_eq!(kind("{}"), "missing-field");
    assert_eq!(kind(r#"{ "format": 2, "root": { "type": "panes" } }"#), "newer-format");
    assert_eq!(kind(r#"{ "format": "1", "root": { "type": "panes" } }"#), "wrong-value");
    assert_eq!(kind(r#"{ "format": 1 }"#), "missing-field");
}

#[test]
fn what_a_later_version_knows_is_passed_over_and_named() {
    let layout = read(&file(
        r#"{ "type": "row", "glow": true, "children": [
            { "type": "panes" }, { "type": "hologram", "size": [] }, { "type": "panes", "id": "two" },
            { "type": "terminal" }, { "type": "terminal", "shows": "chosen" }, { "type": "terminal", "shows": "picked" }
        ] }"#,
    ))
    .unwrap();
    let of: Vec<_> = layout.notices.iter().map(|notice| notice.of.clone()).collect();
    let expected = [NoticeOf::Type("hologram".into()), NoticeOf::Later("terminal"), NoticeOf::Field("glow".into())];
    assert_eq!(of, expected);
    assert_eq!(layout.tree(&LookNumbers::default()).nodes().len(), 4);
}

#[test]
fn a_stack_may_name_first_a_block_a_later_version_draws() {
    let root = r#"{ "type": "stack", "first": "log", "children": [{ "type": "hologram", "id": "log" }, { "type": "agents" }] }"#;
    assert_eq!(tree(root).nodes().len(), 1);
}

/// Every field a file may have, and that none of them names a program, a
/// script or an address: a layout runs nothing. A field added to `KNOWN`
/// fails here until it is looked at.
#[test]
fn no_field_runs_or_fetches_anything() {
    let looked_at = [
        "at",
        "bar",
        "card",
        "children",
        "drag-edge",
        "drop-order",
        "first",
        "floats",
        "folded",
        "folders",
        "gap",
        "head",
        "height",
        "hidden",
        "id",
        "if-no-room",
        "lists",
        "max",
        "min",
        "narrow",
        "note",
        "padding",
        "pieces",
        "priority",
        "shows",
        "size",
        "switcher",
        "type",
        "width",
        "x",
        "y",
    ];
    let mut known = super::super::read::KNOWN.to_vec();
    known.sort_unstable();
    assert_eq!(known, looked_at);
}
