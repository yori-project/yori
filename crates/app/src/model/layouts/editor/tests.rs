use super::*;
use crate::model::blocks::{LayoutPiece::*, LookNumbers};
use crate::model::layouts::{Over, YORIS_FILE, names};

fn prepared(text: &str, edit: Edit) -> Result<Prepared, WriteError> {
    prepare(&NewFile {
        source: None,
        name: names::new_name("mine").unwrap(),
        id: 1,
        text: text.into(),
        edit: Some(edit),
        changes: vec![].into(),
        over: Over::Asked(text.into()),
    })
}

fn apply(text: &str, edit: Edit) -> String {
    prepared(text, edit).unwrap().layout.text.to_string()
}

fn moved(from: &str, to: &str, side: Side) -> Edit {
    Edit::Move { from: from.into(), to: to.into(), side }
}

#[test]
fn content_caps_are_checked_against_the_axis_kind_and_range() {
    for (axis, kind, share, valid) in [
        ("column", "files", 0.35, true),
        ("column", "account", 1., true),
        ("row", "files", 0.35, false),
        ("column", "terminal", 0.35, false),
        ("column", "agents", 0., false),
        ("column", "agents", 1.2, false),
    ] {
        let text = format!(r#"{{"format":1,"root":{{"type":"{axis}","children":[{{"type":"{kind}"}}]}}}}"#);
        let result = prepared(&text, set(kind, Property::Content(share)));
        assert_eq!(result.is_ok(), valid, "{axis} {kind} {share}");
        if let Ok(saved) = result {
            let cap = root(&saved.layout.text)["children"][0]["size"]["content"].as_f64().unwrap();
            assert_eq!(cap as f32, share);
        }
    }
}

fn set(id: &str, field: Property) -> Edit {
    Edit::Change { id: id.into(), field, below: None }
}

fn root(text: &str) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(text).unwrap()["root"].take()
}

#[test]
fn only_the_requested_value_changes_even_with_unknown_siblings_and_look() {
    let before = r#"{"format":1, "note":"ok","root":{"type":"row","children":[
        {"type":"future","children":{"kept":0.50}},
        {"type":"panes","note":"notes","look":{"theme":"system"},"x-new":[true,1.00],"size":100}
    ]}}"#;
    let after = apply(before, set("panes", Property::Fixed(320.)));
    assert_eq!(after, before.replace("100", "320"));
    let more = apply(&after, Edit::Add("panes".into(), Block::Agents, crate::model::blocks::Side::Right));
    assert!(more.contains(r#"{"type":"future","children":{"kept":0.50}}"#));
    assert!(more.contains(r#""look":{"theme":"system"},"x-new":[true,1.00]"#));
}

#[test]
fn a_move_keeps_names_and_fixes_obsolete_edges_and_gaps() {
    let before = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes","drag-edge":"right"},{"type":"panes","gap":12,"drag-edge":"left"}]}}"#;
    let after = apply(before, moved("panes", "panes-2", Side::Right));
    let tree = read(&after).unwrap().tree(&LookNumbers::default());
    assert_eq!(tree.nodes()[0].id.as_str(), "panes-2");
    assert_eq!(tree.nodes()[1].id.as_str(), "panes");
    assert!(!after.contains("drag-edge") && !after.contains("gap"));
}

#[test]
fn wrapping_a_target_on_either_axis_and_pruning_the_source() {
    let text = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"column","children":[{"type":"files"}]},{"type":"panes"}]}}"#;
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let after = apply(text, moved("files", "panes", side));
        let row = root(&after);
        let vertical = matches!(side, Side::Top | Side::Bottom);
        let parent = if vertical { &row["children"][0] } else { &row };
        assert_eq!(parent["type"], if vertical { "column" } else { "row" });
        assert_eq!(parent["children"].as_array().unwrap().len(), 2);
        let index = usize::from(matches!(side, Side::Right | Side::Bottom));
        assert_eq!(parent["children"][index]["type"], "files");
    }
}

#[test]
fn a_stack_forgets_a_removed_first_and_a_float_can_land_in_the_row() {
    let text = r#"{"format":1,"root":{"type":"stack","first":"a","children":[
        {"type":"agents","id":"a"},{"type":"panes"}],"floats":[{"type":"files","width":200,"height":80}]}}"#;
    let without = apply(text, Edit::Remove("a".into()));
    assert!(root(&without)["first"].is_null());
    let after = apply(&without, moved("files", "panes", Side::Left));
    assert_eq!(root(&after)["children"][0]["children"][0]["type"], "files");
    assert!(!after.contains("width"));
}

#[test]
fn invalid_placements_and_unverified_undo_never_reach_the_writer() {
    for edit in [
        moved("main", "panes", Side::Right),
        moved("window", "main", Side::Top),
        set("panes", Property::Fixed(10001.)),
        set("window", Property::Rest),
        set("main", Property::Edge(Some(Side::Right))),
        Edit::Undo("not json".into()),
    ] {
        assert_eq!(prepared(YORIS_FILE, edit), Err(Verification));
    }
    let empty = apply(YORIS_FILE, Edit::Remove("window".into()));
    assert_eq!(root(&empty)["type"], "empty");
    for block in BLOCKS {
        let added = apply(&empty, Edit::Add("empty".into(), block, crate::model::blocks::Side::Right));
        assert_eq!(root(&added)["children"][1]["type"], block.as_str());
    }
}

#[test]
fn controls_follow_the_blocks_vocabulary_and_prune_drop_order() {
    let mut text = YORIS_FILE.to_string();
    for (id, field) in [
        ("sidebar", Property::Card(false)),
        ("sidebar", Property::Pieces(vec![Collapse, Spacer, Spacer, Logo])),
        ("sidebar", Property::Edge(None)),
        ("sidebar", Property::Rest),
        ("machines", Property::Folders(false)),
        ("machines", Property::Pieces(vec![Sessions, Pins])),
        ("agents", Property::Lists(super::Agents::All)),
        ("agents", Property::Pieces(vec![Idle, Heading])),
        ("account", Property::Pieces(vec![Status, Settings])),
        ("tabs", Property::Pieces(vec![NewTab, Tabs])),
        ("panes", Property::Hidden(true)),
    ] {
        text = apply(&text, set(id, field));
    }
    let tree = read(&text).unwrap().tree(&LookNumbers::default());
    assert!(!tree.nodes()[0].draws.card);
    assert!(tree.nodes()[0].nodes()[1].draws.every_agent);
    assert!(tree.nodes()[0].nodes()[0].draws.without_folders);
    let text = r#"{"format":1,"root":{"type":"terminal","bar":["title","folder"],"drop-order":["folder"]}}"#;
    let chosen = apply(text, set("terminal", Property::Shows(Terminal::Chosen)));
    let hidden = apply(&chosen, set("terminal", Property::Pieces(vec![])));
    assert_eq!(root(&hidden)["shows"], "chosen");
    for field in ["bar", "drop-order"] {
        assert_eq!(root(&hidden)[field], serde_json::json!([]));
    }
}

#[test]
fn an_empty_root_keeps_its_look_and_unrecognized_values() {
    let text = r#"{"format":1,"root":{"type":"column","note":"keep","look":{"theme":"system"},"new":1.00,"children":[{"type":"files"}]}}"#;
    for id in ["column", "files"] {
        let after = apply(text, Edit::Remove(id.into()));
        assert_eq!(root(&after)["type"], "empty");
        assert!(after.contains(r#""note":"keep","look":{"theme":"system"},"new":1.00"#));
    }
}

#[test]
fn wrapping_cannot_steal_an_existing_implicit_name() {
    let text = r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"}]}}"#;
    let more = apply(text, Edit::Add("row".into(), Block::Tabs, crate::model::blocks::Side::Right));
    let tree = read(&more).unwrap().tree(&LookNumbers::default());
    assert_eq!(tree.nodes()[0].id.as_str(), "row");
    assert!(!addable(&tree, Block::Tabs));
    assert!(addable(&tree, Block::Panes));
}

const FLOATING: &str = r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"tabs"}],
"floats":[{"type":"files","width":320,"height":180,
"narrow":[{"below":700,"width":100},{"below":500,"height":80,"hidden":true}]}]}}"#;

#[test]
fn leaving_a_float_preserves_only_applicable_narrow_rules() {
    for side in [Side::Left, Side::Top] {
        let after = apply(FLOATING, moved("files", "panes", side));
        let files = read(&after).unwrap().root.find(&"files".into()).unwrap().clone();
        assert_eq!(files.narrow.len(), 1);
        assert_eq!(files.narrow[0].hidden, Some(true));
        assert!(!after.contains("width") && !after.contains("height"));
    }
}

#[test]
fn wrapping_a_float_moves_its_breakpoints_to_the_wrapper() {
    let after = root(&apply(FLOATING, moved("tabs", "files", Side::Right)));
    let wrapper = &after["floats"][0];
    assert_eq!(wrapper["narrow"], root(FLOATING)["floats"][0]["narrow"]);
    assert!(wrapper["children"][0].get("narrow").is_none());
}

const CONTENT: &str = r#"{"format":1,"root":{"type":"column","children":[
{"type":"files","size":{"content":0.5},"narrow":[{"below":600,"size":{"content":0.25}}]},
{"type":"panes"}]}}"#;

#[test]
fn entering_a_row_removes_content_sizes_at_every_width() {
    let after = apply(CONTENT, moved("files", "panes", Side::Left));
    assert!(!after.contains("content") && !after.contains("narrow"));
}

#[test]
fn a_new_group_cannot_inherit_the_lists_content_size() {
    let after = apply(CONTENT, moved("panes", "files", Side::Right));
    assert!(!after.contains("content") && !after.contains("narrow"));
    let mixed = CONTENT.replace(r#"{"content":0.25}"#, "240");
    let after = root(&apply(&mixed, moved("panes", "files", Side::Right)));
    assert_eq!(after["children"][0]["narrow"][0]["size"], 240);
}

#[test]
fn additions_reserve_ids_even_in_opaque_subtrees() {
    let before = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"future","id":"agents","more":[{"id":"agents-2"}]},
        {"type":"future","id":"picked"},{"type":"panes"}]}}"#;
    for (kind, expected) in [(Block::Agents, "agents-3"), (Block::Terminal, "picked-2")] {
        let after = apply(before, Edit::Add("panes".into(), kind, crate::model::blocks::Side::Right));
        assert_eq!(root(&after)["children"][3]["id"], expected);
    }
}

#[test]
fn removing_the_only_known_block_leaves_opaque_siblings_beside_empty() {
    let before = r#"{"format":1,"root":{"type":"row","children":[{"type":"future"},{"type":"panes"}]}}"#;
    let after = apply(before, Edit::Remove("panes".into()));
    assert_eq!(root(&after)["children"], serde_json::json!([{"type":"future"},{"type":"empty"}]));
}

#[test]
fn removing_all_fields_keeps_an_object() {
    for text in ["{}", r#"{"size":10}"#] {
        assert_eq!(patch::without(text, &["size"]).unwrap(), "{}");
    }
}

#[test]
fn fixed_pixels_are_rounded_on_write() {
    let after = root(&apply(CONTENT, set("files", Property::Fixed(321.75))));
    assert_eq!(after["children"][0]["size"], 322);
}
