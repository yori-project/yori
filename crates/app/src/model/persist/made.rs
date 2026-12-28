//! Saved states made up for tests: windows holding tabs of one session.

use super::Saved;
use super::stamp::{CopyMark, sha256_of, text_of};
use serde_json::{Value, json};
use yori_proto::keeping::OrUnknown;

/// One window, by its id and the names of its tabs, of one letter each.
pub(super) type Window<'a> = (&'a str, &'a [&'a str]);

/// A save's id, from a digit.
pub(super) fn save(n: u8) -> String {
    format!("{n:016x}")
}

fn tab_id(name: &str) -> String {
    format!("#{:016x}", name.as_bytes()[0])
}

/// The windows given, back to front, every tab a terminal's of its own.
pub(super) fn state(windows: &[Window]) -> Saved {
    let names: Vec<&str> = windows.iter().flat_map(|(_, tabs)| tabs.iter().copied()).collect();
    let tab = |name: &str| json!({"id": tab_id(name), "root": {"pane": {"id": tab_id(name), "terminal": format!("t-{name}")}}});
    let tab_ref = |name: &str| json!({"machine": "m", "session": "s", "tab": tab_id(name)});
    let window = |(id, tabs): &Window| {
        json!({
            "id": id, "width": 900.0, "height": 700.0, "sidebar_width": 260.0, "sidebar_visible": true,
            "tabs": tabs.iter().map(|t| tab_ref(t)).collect::<Vec<_>>(),
            "selected": tabs.first().map(|t| tab_ref(t)),
        })
    };
    let all = json!({
        "version": 3,
        "window": {"width": 900.0, "height": 700.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "layouts": [{
            "machine": "m", "session": "s",
            "tabs": names.iter().map(|n| tab(n)).collect::<Vec<_>>(),
            "known": names.iter().map(|n| format!("t-{n}")).collect::<Vec<_>>(),
        }],
        "windows": windows.iter().map(window).collect::<Vec<_>>(),
    });
    serde_json::from_value(all).unwrap()
}

/// `saved` changed as JSON, at `at`.
pub(super) fn with(saved: &Saved, at: &str, key: &str, value: Value) -> Saved {
    let mut all = serde_json::to_value(saved).unwrap();
    all.pointer_mut(at).unwrap().as_object_mut().unwrap().insert(key.into(), value);
    serde_json::from_value(all).unwrap()
}

/// Every window's id, with the names of its tabs.
pub(super) fn windows(saved: &Saved) -> Vec<(String, String)> {
    let names = |w: &super::SavedAppWindow| w.tabs.iter().map(|t| name_of(&t.tab)).collect();
    saved.windows.iter().map(|w| (w.id.clone(), names(w))).collect()
}

/// The names of the session's tabs, in order.
pub(super) fn tabs(saved: &Saved) -> String {
    saved.layouts[0].tabs.iter().filter_map(OrUnknown::known).map(|t| name_of(&t.id)).collect()
}

fn name_of(id: &str) -> char {
    char::from(u8::from_str_radix(id.trim_start_matches('#'), 16).unwrap())
}

/// [`windows`], as they are expected.
pub(super) fn are(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(id, tabs)| (id.to_string(), tabs.to_string())).collect()
}

/// The text of a file of save `n`, knowing `copies`.
pub(super) fn text(n: u8, copies: &[CopyMark], saved: &Saved) -> String {
    text_of(&save(n), copies, saved).unwrap()
}

/// What `window-state.json` knows of `text`, save `n`'s, written at `at`.
pub(super) fn mark(n: u8, text: &str, at: Option<u64>) -> CopyMark {
    CopyMark { save: Some(save(n)), sha256: sha256_of(text), at }
}
