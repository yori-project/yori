//! The chat button on a session's panes: when it shows, from the chat's status
//! and the session's listing alone; its count, the same on every pane of the
//! session; pressed while the panel is open; and what a click does.

use super::super::super::super::machines::Source;
use super::super::super::Workspace;
use super::*;
use yori_client::Role;

/// `pane`'s chat button as `(unread, pressed)`, if its bar shows one.
fn button(w: &T, pane: PaneId) -> Option<(u64, bool)> {
    w.chat_button(&w.panes[&pane]).map(|b| (b.unread, b.pressed))
}

/// This machine lists every session with this home's role there `role` and `shared`,
/// as its daemon tells it.
fn listed_as(w: &mut T, role: Role, shared: bool) {
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for s in &mut sessions {
        s.role = role;
        s.shared = shared;
    }
    Workspace::on_sessions(w, sessions);
}

/// `pane`'s session's chat opened by the app (as the bridge would, for a
/// chat this home holds), and told where this home stands.
fn told(w: &mut T, pane: PaneId, standing: Standing) -> ChatKey {
    let key = ChatKey { machine: w.panes[&pane].machine.clone(), session: w.panes[&pane].session.clone().unwrap() };
    w.open_chat(&key);
    let mut told = status(3);
    told.standing = standing;
    tell(w, &key, ChatEvent::Status(told));
    key
}

#[test]
fn a_member_has_the_button_from_the_listing_in_every_standing() {
    let (mut w, pane) = connected_one();
    listed_as(&mut w, Role::Editor, true);
    assert_eq!(button(&w, pane), Some((0, false)), "listed with a role: before anything is told");
    let key = told(&mut w, pane, Standing::Unopened);
    assert_eq!(button(&w, pane), Some((3, false)), "no chat yet");
    for standing in [
        Standing::Waiting,
        Standing::Offered { by: KAI, the_machine: true },
        Standing::Joining,
        Standing::Inside,
        Standing::Behind,
    ] {
        let mut told = status(3);
        told.standing = standing;
        tell(&mut w, &key, ChatEvent::Status(told));
        assert_eq!(button(&w, pane), Some((3, false)), "{standing:?}");
    }
}

#[test]
fn solo_owner_sessions_hide_the_chat_button_while_shared_sessions_and_viewers_show_it() {
    let (mut w, pane) = connected_one();
    listed_as(&mut w, Role::Owner, false);
    assert_eq!(button(&w, pane), None, "solo session hides the pane-bar chat button");
    listed_as(&mut w, Role::Owner, true);
    assert_eq!(button(&w, pane), Some((0, false)), "shared owner session shows chat button");
    listed_as(&mut w, Role::Viewer, true);
    assert_eq!(button(&w, pane), Some((0, false)), "a role the daemon lowered is still a role");
    let local = w.machines.local_id().clone();
    for s in &mut w.machines.get_mut(&local).unwrap().sessions {
        s.source = Source::LaunchCache;
    }
    assert_eq!(button(&w, pane), None, "kept by the launch cache: no role, and nothing told");
}

#[test]
fn every_pane_of_the_session_shows_the_same_count_and_is_pressed_while_its_panel_is_open() {
    let (mut w, a, key) = opened();
    listed_as(&mut w, Role::Owner, true);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    assert_eq!(w.panes[&b].session, w.panes[&a].session, "a split of the same session");
    drawn(&mut w);
    tell(&mut w, &key, ChatEvent::Status(status(4)));
    assert_eq!(w.chat_shown().map(|(k, _)| k), Some(key.clone()), "focused on b, the session's panel");
    assert_eq!((button(&w, a), button(&w, b)), (Some((4, true)), Some((4, true))));
    w.run(Command::CollapseChat, &[]).unwrap();
    assert_eq!((button(&w, a), button(&w, b)), (Some((4, false)), Some((4, false))), "closed: both stay");
}

#[test]
fn a_click_opens_the_panel_for_its_pane_and_a_pressed_one_closes_it() {
    let (mut w, a, key) = opened();
    w.run(Command::CollapseChat, &[]).unwrap();
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    w.run(Command::NewSession, &[]).unwrap();
    let other = started(&mut w);
    assert_ne!(w.panes[&other].session, w.panes[&a].session);
    // Mark only `a`'s session as shared; `other` stays solo and hides the chat button.
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for s in &mut sessions {
        s.shared = Some(&s.id) == w.panes[&a].session.as_ref();
    }
    Workspace::on_sessions(&mut w, sessions);
    assert_eq!(button(&w, other), None, "solo session hides the chat button");
    w.focus(other);
    w.chat_button_click(a);
    assert_eq!(w.layout.stored_focus(), Some(a), "its pane focused, so the panel is its session's");
    assert_eq!(w.chat_shown().map(|(k, p)| (k, p.shows)), Some((key.clone(), Shows::Open)));
    assert!(w.chat_typing(), "the composer has the keyboard");
    assert_eq!(button(&w, b), Some((0, true)), "pressed on the session's other pane too");
    w.chat_button_click(b);
    assert!(w.chat_shown().is_none(), "pressed: it closes");
    assert!(!w.chat_typing());
}
