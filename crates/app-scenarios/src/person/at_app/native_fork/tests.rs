use super::*;

fn listing() -> Value {
    json!({"panes": [{}], "sidebar": {
        "machines": [{"id": "studio", "state": "local", "sessions": 2}],
        "sessions": [
            {"machine": "studio", "shared": false, "terminals": [
                {"id": "#0000000000000001"}, {"id": "#0000000000000002"}
            ]},
            {"machine": "studio", "shared": false, "terminals": [{"id": "#0000000000000003"}]},
            {"machine": "another", "shared": false, "terminals": [{"id": "#0000000000000004"}]}
        ]
    }})
}

#[test]
fn daemon_terminal_set_includes_unopened_sessions_but_not_other_machines() {
    let expected = ["#0000000000000001", "#0000000000000002", "#0000000000000003"];
    assert_eq!(listed_ids(&listing(), &json!("studio")), Some(expected.map(str::to_owned).into()));
}

#[test]
fn only_the_exact_child_may_be_added_and_no_original_removed() {
    let before = listed_ids(&listing(), &json!("studio")).unwrap();
    let child = "#0000000000000005";
    let mut after = before.clone();
    assert!(!only_child_added(&before, &after, child));
    after.insert(child.to_owned());
    assert!(only_child_added(&before, &after, child));
    after.insert("#0000000000000006".into());
    assert!(!only_child_added(&before, &after, child));
    after.remove("#0000000000000001");
    assert_eq!(after.len(), before.len() + 1);
    assert!(!only_child_added(&before, &after, child));
    assert!(!only_child_added(&before, &before, "#0000000000000001"));
}

#[test]
fn unavailable_or_incomplete_listing_never_qualifies() {
    for pointer in [
        "/sidebar/machines",
        "/sidebar/machines/0/sessions",
        "/sidebar/machines/0/state",
        "/sidebar/sessions",
        "/sidebar/sessions/0/shared",
        "/sidebar/sessions/0/terminals",
        "/sidebar/sessions/0/terminals/0/id",
    ] {
        let mut state = listing();
        *state.pointer_mut(pointer).unwrap() = Value::Null;
        assert_eq!(listed_ids(&state, &json!("studio")), None, "{pointer}");
    }
    let mut state = listing();
    state["sidebar"]["machines"][0]["sessions"] = json!(3);
    assert_eq!(listed_ids(&state, &json!("studio")), None);
    for id in ["", "#1", "not-an-id", "#0000000000000002"] {
        let mut state = listing();
        state["sidebar"]["sessions"][0]["terminals"][0]["id"] = json!(id);
        assert_eq!(listed_ids(&state, &json!("studio")), None);
    }
}

#[test]
fn privacy_requires_the_exact_machine_and_explicit_false_fact() {
    let pane = json!({"machine": "studio", "session": "#0000000000000001", "terminal": "#0000000000000002"});
    let mut state = json!({"sidebar": {"sessions": [{
        "machine": "studio", "id": "#0000000000000001", "shared": false,
        "terminals": [{"id": "#0000000000000002"}]
    }]}});
    assert!(listed(&state, &pane).is_some());
    for shared in [Value::Null, json!(true), json!("false")] {
        state["sidebar"]["sessions"][0]["shared"] = shared;
        assert!(listed(&state, &pane).is_none());
    }
    state["sidebar"]["sessions"][0]["shared"] = json!(false);
    state["sidebar"]["sessions"][0]["machine"] = json!("another");
    assert!(listed(&state, &pane).is_none());
}
