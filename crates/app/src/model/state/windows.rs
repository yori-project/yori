//! The app's windows as `state` says them, and its frames' performance.

use super::super::workspace::Workspace;
use super::UiFacts;
use crate::language::Said;
use serde_json::{Value, json};

/// Every window, in the order they were opened (`windows[]`).
pub(super) fn windows_json(w: &Workspace) -> Vec<Value> {
    w.windows()
        .map(|(id, v)| {
            let tabs = w.layout.tabs_in(id);
            json!({
                "id": id.to_string(),
                "current": id == w.layout.current(),
                "focused": v.window_focused,
                "shown": v.window_shown,
                "size": {"width": v.window.0, "height": v.window.1},
                "position": v.window_position.map(|(x, y)| json!({"x": x, "y": y})),
                "full_screen": v.full_screen,
                "title": w.layout.active_in(id).map(|t| w.languages.show(&w.tab_title(t.id)).text().to_string()),
                "sidebar": w.sidebar_json(v),
                "tabs": tabs.iter().map(|t| t.id.to_string()).collect::<Vec<_>>(),
                "selected": w.layout.active_in(id).map(|t| t.id.to_string()),
            })
        })
        .collect()
}

/// The window the request acted in (`window`): the focused one, else the
/// last acted in.
pub(super) fn window_json(w: &Workspace, ui: &UiFacts) -> Value {
    json!({
        "id": w.layout.current().to_string(),
        "width": w.win().window.0,
        "height": w.win().window.1,
        "scale": ui.scale,
        "focused": ui.focused,
        "sidebar": w.sidebar_json(w.win()),
        "layout": layout_json(w),
        // macOS's own buttons over the window, as measured.
        "buttons": w.win().window_buttons.map(|b| json!({"x": b.x, "y": b.y, "w": b.w, "h": b.h})),
    })
}

/// The window's layout: the person's pick, the one whose blocks show, those
/// they can pick, and the card about one.
fn layout_json(w: &Workspace) -> Value {
    let words = |said: &Said| w.languages.show(said).text().to_string();
    let layout = &w.win().layout;
    json!({
        "name": layout.name,
        "showing": layout.showing(),
        "notice": w.win().layout_notice.as_ref().map(words),
        "names": w.layout_names().collect::<Vec<_>>(),
        "card": w.win().layout_card.as_ref().map(|card| json!({
            "layout": card.layout,
            "title": words(&card.title()),
            "sentence": words(&card.sentence()),
            "place": card.place().as_ref().map(words),
        })),
    })
}

/// How drawing goes (`perf`): frames, rows, keys' latency and what asked
/// for the last frames.
pub(super) fn perf_json(w: &Workspace, ui: &UiFacts) -> Value {
    json!({
        "frames": ui.frames,
        "frame_ms": ui.frame_ms.map(|(p50, p95, max)| json!({"p50": p50, "p95": p95, "max": max})),
        "rows_drawn": ui.rows_drawn,
        "rows_shaped": ui.rows_shaped,
        "rows_shaped_total": ui.rows_shaped_total,
        "key_ms": ui.key_ms.map(|(p50, p95, max, n)| json!({"p50": p50, "p95": p95, "max": max, "keys": n})),
        "predicted_key_ms": ui.predicted_key_ms.map(|(p50, p95, max, n)| json!({"p50": p50, "p95": p95, "max": max, "keys": n})),
        "torn_frames": ui.torn_frames,
        "frame_wanted": ui.frame_wanted,
        "wakes_in_ms": ui.wakes_in_ms,
        "machine_changes": w.machine_changes,
        "resizes_sent": ui.resizes_sent,
        "reads_pending": w.reads_pending(),
        "frame_causes": ui.frame_causes.iter().map(|(frame, why)| json!({"frame": frame, "why": why})).collect::<Vec<_>>(),
        "refresh_ms": ui.refresh_ms,
        "atlas": {"glyphs": ui.atlas.0, "resets": ui.atlas.1},
    })
}
