//! Tests of reading the app's state: fields there by their key, and a sidebar
//! drawn once every row has a place.

use super::has_field;
use serde_json::json;

#[test]
fn a_field_is_there_by_its_key_even_null_or_empty() {
    let s = json!({"sidebar": {"machines": []}, "tabs": [], "panes": [{"predicted": null}, {"id": "p2"}]});
    assert!(has_field(&s, "sidebar.machines"));
    assert!(!has_field(&s, "sidebar.agents"));
    assert!(has_field(&s, "tabs[].group"), "no tabs: nothing says it isn't drawn");
    assert!(has_field(&s, "panes[].predicted"), "null is there");
    assert!(!has_field(&s, "panes[].bar"));
    assert!(!has_field(&json!({"tabs": [{"id": "t1"}]}), "tabs[].group"));
}

#[test]
fn a_sidebar_is_drawn_once_every_row_it_lists_has_a_place() {
    use super::sidebar_drawn;
    let r = |y: f64| json!({"x": 33.0, "y": y, "width": 219.0, "height": 30.0});
    let machines = |studio_y: f64| {
        json!([
            {"id": "l", "name": "laptop", "collapsed": false, "rect": r(74.0)},
            {"id": "s", "name": "studio", "collapsed": false, "rect": r(studio_y)},
        ])
    };
    let state = |machines: serde_json::Value, sessions: serde_json::Value| json!({"sidebar": {"visible": true, "rail": false, "machines": machines, "sessions": sessions}});
    // As a run saw it: api drawn at 195, studio at 139...
    let api = json!({"id": "#api", "machine": "s", "name": "api", "rect": r(195.0)});
    assert!(sidebar_drawn(&state(machines(139.0), json!([api]))));
    // ...then the laptop's own session listed, not drawn yet: the next
    // frame puts studio's row at 194, where a click on api would land.
    let home = json!({"id": "#home", "machine": "l", "name": "home"});
    assert!(!sidebar_drawn(&state(machines(139.0), json!([home, api]))));
    let home = json!({"id": "#home", "machine": "l", "name": "home", "rect": r(157.0)});
    let api = json!({"id": "#api", "machine": "s", "name": "api", "rect": r(232.0)});
    assert!(sidebar_drawn(&state(machines(194.0), json!([home, api]))));
    // A collapsed machine's sessions aren't drawn, and needn't be.
    let collapsed = json!([{"id": "s", "name": "studio", "collapsed": true, "rect": r(139.0)}]);
    assert!(sidebar_drawn(&state(collapsed, json!([{"id": "#api", "machine": "s"}]))));
    // A machine listed with no place yet isn't drawn.
    assert!(!sidebar_drawn(&state(json!([{"id": "b", "name": "build", "collapsed": false}]), json!([]))));
    // A machine that only shares with you has no row of its own; its
    // rows under "Shared with you" each need theirs.
    let kai = json!([{"id": "k", "name": "kai-box", "kind": "shared", "collapsed": false}]);
    let shared = |rect: Option<serde_json::Value>| {
        let mut row = json!({"id": "#pair", "machine": "k", "name": "pair"});
        if let Some(r) = rect {
            row["rect"] = r;
        }
        json!({"sidebar": {"visible": true, "rail": false, "machines": kai, "sessions": [], "shared": [row]}})
    };
    assert!(sidebar_drawn(&shared(Some(r(125.0)))));
    assert!(!sidebar_drawn(&shared(None)));
    // Hidden, or the rail, there is nothing to wait for.
    assert!(sidebar_drawn(&json!({"sidebar": {"visible": false, "machines": [{"id": "b"}]}})));
    assert!(sidebar_drawn(&json!({"sidebar": {"visible": true, "rail": true, "machines": [{"id": "b"}]}})));
}
