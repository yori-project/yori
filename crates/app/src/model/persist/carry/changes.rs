use super::*;
use serde_json::json;

fn window(changes: serde_json::Value) -> Saved {
    let window = json!({ "id": "w1", "width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true,
        "layout_changes": changes });
    serde_json::from_value(json!({
        "version": 3,
        "window": { "width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true },
        "windows": [window],
    }))
    .unwrap()
}

#[test]
fn a_change_only_a_later_release_can_read_stays_once_and_the_others_go_when_undone() {
    let last = window(json!([
        { "layout": "work", "node": "list", "size": 350.0, "was": "300" },
        { "layout": "work", "node": "list", "glow": 4 },
    ]));
    let new = window(json!([{ "layout": "work", "node": "list", "folded": true, "below": 900.0 }]));
    let written = carried(carried(new, &last).0, &last).0;
    assert_eq!(
        serde_json::to_value(&written.windows[0].layout_changes).unwrap(),
        json!([
            { "layout": "work", "node": "list", "folded": true, "below": 900.0 },
            { "layout": "work", "node": "list", "glow": 4 },
        ])
    );
}

#[test]
fn later_fields_share_the_window_budget_and_survive_eviction() {
    let future = json!({"layout":"work","node":"list","glow":4});
    let last = window(json!([future]));
    let now = window(json!(
        (0..1000).map(|i| json!({"layout":"work","node":format!("n{i}"),"size":350.0,"was":"300"})).collect::<Vec<_>>()
    ));
    let written = carried(now, &last).0;
    let changes = serde_json::to_value(&written.windows[0].layout_changes).unwrap();
    assert_eq!(changes.as_array().unwrap().len(), 1000);
    assert_eq!(changes[0]["node"], "n1");
    assert_eq!(changes[999], future);
}
