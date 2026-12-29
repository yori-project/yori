//! A shared session left with no tabs: closed here, or emptied by someone
//! else.

use super::super::tests::{T, connected, listed_again, structured};
use super::tests::{lists, pane_of, raw, sends_nothing, shown};
use super::*;
use crate::model::commands::Command;
use yori_client::{Arrange, Role, Session};

/// `api`, shared, as its machine lists it with no tabs.
fn emptied(api: &Session) -> Session {
    let mut s = api.clone();
    s.structure.tabs.clear();
    s
}

/// The model showing `api`, shared since before it opened: one tab, of
/// `api-1`, that this person closes with its window. The close is sent, its
/// edit's id, and not answered.
fn closing_shared_api() -> (T, Session, u64) {
    let mut api = structured("api", &["api-1"], &[&["api-1"]]);
    api.shared = true;
    api.role = Role::Owner;
    let mut w = connected(None, vec![api.clone()]);
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [["api-1"]]);
    let pane = pane_of(&w, "api-1");
    let (place, sp) = w.strip.pane_keys[&pane].clone();
    w.push_op(place, Op::ClosePane(sp));
    let sent = raw(&mut w).into_iter().find_map(|e| match e {
        Effect::Arrange { op, .. } => Some(op),
        _ => None,
    });
    (w, api, sent.expect("the close is sent"))
}

fn with_others(w: &T, api: Session) -> Vec<Session> {
    let others = w.local_sessions().iter().filter(|s| s.id != api.id).cloned().collect::<Vec<_>>();
    listed_again(&others).into_iter().chain([api]).collect()
}

#[test]
fn a_shared_sessions_last_pane_closed_here_stays_closed_now_and_at_the_next_launch() {
    let (mut w, api, op) = closing_shared_api();
    // Listed once more as it was before the close got there.
    let before = with_others(&w, api.clone());
    lists(&mut w, before);
    let after = with_others(&w, emptied(&api));
    lists(&mut w, after.clone());
    sends_nothing(&raw(&mut w));
    w.on_arranged(op, Ok(()));
    lists(&mut w, after.clone());
    sends_nothing(&raw(&mut w));
    assert!(shown(&w, "api").is_empty());
    let mut w = connected(Some(w.saved()), after);
    sends_nothing(&raw(&mut w));
    assert!(shown(&w, "api").is_empty(), "nor at the next launch");
    // Opened again from the sidebar, or by somebody else.
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    assert_eq!(shown(&w, "api"), [["api-1"]]);
    let (mut w, api, op) = closing_shared_api();
    w.on_arranged(op, Ok(()));
    let theirs = with_others(&w, api);
    lists(&mut w, theirs);
    assert_eq!(shown(&w, "api"), [["api-1"]]);
}

#[test]
fn a_shared_session_emptied_by_someone_else_is_given_this_owners_layout() {
    let (mut w, api, op) = closing_shared_api();
    // Refused, so still this device's too.
    w.on_arranged(op, Err("no".into()));
    raw(&mut w);
    let after = with_others(&w, emptied(&api));
    lists(&mut w, after);
    let given = raw(&mut w).into_iter().any(|e| matches!(e, Effect::Arrange { edit: Arrange::Begin(_), .. }));
    assert!(given && shown(&w, "api") == [["api-1"]]);
}
