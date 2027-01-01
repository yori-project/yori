//! The Share dialog's members: an answer reaches the dialog only while it
//! waits on that ask.

use super::super::super::super::share::{Asker, ShareEffect, ShareNotice};
use super::super::super::tests::{T, shares, sharing_far, terminal};
use crate::model::commands::Command;
use crate::model::machines::MachineId;
use crate::model::share::tests_support::previewed;
use yori_client::{Fingerprint, SessionId, TerminalState};

fn kai() -> Fingerprint {
    Fingerprint::parse("000000000000a002").unwrap()
}

/// Build listing `far` and `near`, `near` open and focused.
fn near_too() -> (T, MachineId) {
    let (mut w, build) = sharing_far();
    let both = vec![terminal("far", TerminalState::Running), terminal("near", TerminalState::Running)];
    w.on_machine_sessions(&build, both);
    w.run(Command::OpenSession, &["near".into(), "build".into()]).unwrap();
    w.take_effects();
    (w, build)
}

/// `session`'s tab on build in front.
fn open(w: &mut T, session: &SessionId) {
    w.run(Command::OpenSession, &[session.as_str().into(), "build".into()]).unwrap();
    w.take_effects();
    let pane = w.layout.stored_focus().unwrap();
    assert_eq!(w.panes[&pane].session.as_ref(), Some(session));
}

/// "Remove" in kai's row of the window's dialog: what it asked with.
fn ask_remove(w: &mut T) -> Asker {
    w.share_ask_remove(kai());
    match shares(w.take_effects()).as_slice() {
        [ShareEffect::Preview { by, .. }] => *by,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_preview_for_a_dialog_closed_and_opened_on_another_session_is_dropped() {
    let (mut w, build) = near_too();
    let far = SessionId::new("far");
    open(&mut w, &far);
    w.run(Command::Share, &[]).unwrap();
    let asked_on_far = ask_remove(&mut w);
    w.share_close();
    // The dialog opened again on near, asking too: far's answer comes first.
    let near = SessionId::new("near");
    open(&mut w, &near);
    w.run(Command::Share, &[]).unwrap();
    w.take_effects();
    let asked_on_near = ask_remove(&mut w);
    let result = Ok(previewed("kai", kai(), &far).await);
    w.on_share(ShareNotice::Previewed { machine: build.clone(), who: kai(), by: asked_on_far, result });
    let share = w.win().share.as_ref().unwrap();
    assert_eq!((share.session.as_str(), &share.removing), ("near", &None), "far's question isn't near's");
    assert!(share.is_busy(&kai()), "near's ask still waits");
    w.share_remove();
    assert_eq!(shares(w.take_effects()), vec![], "nothing removed from far");
    // Near's own answer asks, and removes from near.
    let result = Ok(previewed("kai", kai(), &near).await);
    w.on_share(ShareNotice::Previewed { machine: build.clone(), who: kai(), by: asked_on_near, result });
    w.share_remove();
    let removed = shares(w.take_effects());
    let [ShareEffect::Remove { preview, .. }] = removed.as_slice() else { panic!("{removed:?}") };
    assert_eq!(preview.sessions, ["near"]);
}
