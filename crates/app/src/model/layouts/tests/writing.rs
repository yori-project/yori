//! What a person changed, written into their layout's text.

use super::*;

const WORK: &str = r#"{
  "format": 1,
  "note": "mine",
  "root": {
    "type": "row",
    "children": [
      { "type": "hologram", "glow": [1,  2] },
      {
        "type": "stack", "id": "lists", "size": 320, "drag-edge": "right",
        "narrow": [{ "below": 900, "size": 240 }, { "below": 640, "hidden": true }],
        "children": [{ "type": "agents" }, { "type": "machines" }]
      },
      { "type": "panes", "floats": [{ "type": "files", "width": 200, "height": 100 }] },
      { "type": "agents", "size": 300 }
    ]
  }
}
"#;

fn changed(node: &str, below: Option<f32>, says: Says) -> Changed {
    Changed { node: node.into(), below, says }
}

fn assert_written(changes: &[Changed], edits: &[(&str, &str)]) {
    let expected = edits.iter().fold(WORK.to_string(), |text, (from, to)| {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text.replace(from, to)
    });
    assert_eq!(with_changes(WORK, changes), expected);
}

#[test]
fn only_what_changed_is_written_and_every_other_byte_stays() {
    assert_written(&[changed("lists", None, Says::Size(287.4))], &[(r#""size": 320"#, r#""size": 287"#)]);
    assert_written(
        &[changed("lists", Some(900.0), Says::Size(200.0)), changed("lists", Some(640.0), Says::Hidden(false))],
        &[(r#""size": 240"#, r#""size": 200"#), (r#""hidden": true"#, r#""hidden": false"#)],
    );
}

#[test]
fn a_new_field_goes_after_the_nodes_last_and_is_spaced_as_it_is() {
    assert_written(
        &[
            changed("lists", None, Says::Folded(true)),
            changed("panes", None, Says::Hidden(true)),
            changed("lists", Some(640.0), Says::Folded(false)),
        ],
        &[
            (r#"{ "type": "machines" }]"#, "{ \"type\": \"machines\" }],\n        \"folded\": true"),
            (r#""hidden": true }"#, r#""hidden": true, "folded": false }"#),
            (r#""height": 100 }]"#, r#""height": 100 }], "hidden": true"#),
        ],
    );
}

#[test]
fn a_stack_turned_names_what_it_shows_which_has_a_name_then() {
    // The first list of agents met is `agents`, the other `agents-2`.
    assert_written(
        &[changed("lists", None, Says::First("machines".into())), changed("agents-2", None, Says::Size(310.0))],
        &[
            (
                r#"{ "type": "machines" }]"#,
                "{ \"type\": \"machines\", \"id\": \"machines\" }],\n        \"first\": \"machines\"",
            ),
            (r#""size": 300"#, r#""size": 310"#),
        ],
    );
}

#[test]
fn what_the_file_says_already_or_has_no_words_for_is_left_out() {
    let changes = [
        changed("lists", None, Says::Size(320.0)),
        changed("lists", None, Says::Folded(false)),
        changed("panes", None, Says::Hidden(false)),
        changed("gone", None, Says::Size(300.0)),
        changed("lists", Some(700.0), Says::Size(300.0)),
        // One over another node isn't folded, nor sized as those in a row.
        changed("files", None, Says::Folded(true)),
        changed("panes", None, Says::First("files".into())),
    ];
    assert_written(&changes, &[]);
}

#[test]
fn a_node_said_to_start_folded_is_a_strip_until_it_is_unfolded() {
    let root = r#"{ "type": "row", "children": [{ "type": "agents", "folded": true, "if-no-room": "shrink" }, { "type": "panes" }] }"#;
    let node = tree(root).nodes()[0].clone();
    assert!(node.starts_folded && node.folded.size > 0.0);
}
