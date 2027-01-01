//! Tabs a later release added to `window-state.json`, through a restore and
//! the next write: kept while their session lasts, and the tab a window
//! showed, if one of them, kept as shown until the person shows another.

use super::super::super::commands::Command;
use super::super::super::persist::{Saved, SavedTabRef};
use super::super::tests::{connected, started_as};
use yori_client::Session;
use yori_proto::keeping::{OrUnknown, OtherKeys};

/// The id of the tab a later release added.
const KEPT: &str = "#00000000000000f1";

/// What this release wrote of this machine's first session, two tabs of
/// its own, with a tab a later release added after them, in the window
/// and shown there; and the sessions listed.
fn with_kept_tab() -> (Saved, Vec<Session>) {
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    w.run(Command::NewTab, &[]).unwrap();
    started_as(&mut w, Some(false));
    let sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let mut saved = w.saved();
    let layout = &mut saved.layouts[0];
    let tab = serde_json::json!({"id": KEPT, "root": {"canvas": {"id": "#00000000000000f2"}}});
    layout.tabs.push(OrUnknown::Unknown(tab));
    let kept = SavedTabRef {
        machine: layout.machine.clone(),
        session: layout.session.clone(),
        tab: KEPT.into(),
        other: OtherKeys::default(),
    };
    saved.windows[0].tabs.push(kept.clone());
    saved.windows[0].selected = Some(kept.clone());
    saved.selected = Some(kept);
    (saved, sessions)
}

#[test]
fn a_kept_tab_a_window_showed_stays_shown_until_the_person_shows_another() {
    let (saved, sessions) = with_kept_tab();
    let mut w = connected(Some(saved), sessions);
    let again = w.saved();
    assert_eq!(again.windows[0].selected, None, "none written: the write keeps the kept one");
    assert_eq!(again.selected, None);
    w.run(Command::NextTab, &[]).unwrap();
    let picked = w.saved();
    assert!(picked.windows[0].selected.is_some(), "the person's, fresh");
    assert_eq!(picked.selected, picked.windows[0].selected);
}

#[test]
fn a_sessions_layout_holding_only_kept_tabs_is_written_while_the_session_lasts() {
    let (mut saved, sessions) = with_kept_tab();
    // Not in the strip either, so nothing of it is this device's own.
    saved.layouts[0].tabs.retain(|t| matches!(t, OrUnknown::Unknown(_)));
    saved.groups.clear();
    let session = saved.layouts[0].session.clone();
    let mut w = connected(Some(saved), sessions);
    let written: Vec<String> = w.saved().layouts.iter().map(|l| l.session.clone()).collect();
    assert_eq!(written, std::slice::from_ref(&session), "written, for the write to keep its tabs");
    // Its session ended: its layout goes, the kept tabs with it.
    w.on_sessions(Vec::new());
    assert!(w.saved().layouts.iter().all(|l| l.session != session));
}
