//! Tests of when an app has done launching on its machine.

use super::launched;
use serde_json::json;

fn state(tabs: serde_json::Value, sessions: serde_json::Value) -> serde_json::Value {
    json!({
        "daemon": {"state": "connected", "sessions": true},
        "tabs": tabs,
        "sidebar": {
            "machines": [{"id": "l", "kind": "local", "name": "laptop"}, {"id": "s", "kind": "owner", "name": "studio"}],
            "sessions": sessions,
        },
    })
}

#[test]
fn an_app_has_launched_once_its_own_new_session_is_listed() {
    let home = json!([{"id": "t2", "group": {"machine": "l", "session": "#home", "label": "home"}}]);
    let api = json!({"id": "#api", "machine": "s", "name": "api"});
    // Connected, before its machine answered: no tab yet.
    assert!(!launched(&state(json!([]), json!([api]))));
    // The first launch's tab is open, its terminal still starting: in
    // no session yet, its row still to come.
    let starting = json!([{"id": "t2", "group": null, "state": "starting"}]);
    assert!(!launched(&state(starting, json!([api]))));
    // Its session made, not listed yet: its row is still to come, above studio's.
    assert!(!launched(&state(home.clone(), json!([api]))));
    assert!(launched(&state(home, json!([{"id": "#home", "machine": "l", "name": "home"}, api]))));
    // A tab kept of another machine's session waits for nothing here.
    let kept = json!([{"id": "t1", "group": {"machine": "s", "session": "#api", "label": "api · studio"}}]);
    assert!(launched(&state(kept, json!([]))));
    // A daemon without sessions lists none.
    let mut old = state(json!([{"id": "t1", "group": null}]), json!([]));
    old["daemon"]["sessions"] = json!(false);
    assert!(launched(&old));
}
