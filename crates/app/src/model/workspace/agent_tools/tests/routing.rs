use super::*;
use crate::model::workspace::layouts::tests::show;

#[test]
fn an_agent_uses_another_window_with_panes_without_taking_focus() {
    let (mut w, host) = opened(session());
    let caller = w.layout.current();
    let other = w.new_window().unwrap();
    w.enter(caller);
    show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
    let pane = ask(&mut w, 10, OpenFile { focus: Some(true), ..file("notes") });
    assert_eq!(w.layout.window_of_pane(pane), Some(other));
    assert_eq!(w.layout.current(), caller);
    assert_eq!(w.layout.stored_focus(), Some(host));
    assert!(w.win().layout_card.is_none());
}

#[test]
fn without_any_panes_an_agent_gets_no_tab_or_card_and_the_person_hears_why() {
    let (mut w, _) = opened(session());
    show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
    w.win_mut().layout_notice = None;
    let machine = w.machines.local_id().clone();
    w.on_app_action(&machine, OpenAsked { terminal_id: Some(10), target: OpenInApp::File(file("notes")) });
    assert!(w.viewers.is_empty());
    assert!(w.win().layout_card.is_none());
    assert!(w.win().layout_notice.is_some());
}

#[test]
fn rerouting_does_not_reopen_a_dirty_viewer_in_a_window_without_panes() {
    let (mut w, _) = opened(session());
    let caller = w.layout.current();
    let pane = ask(&mut w, 10, file("notes"));
    w.on_read(pane, Ok(read("original", 1)));
    w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.insert_text("draft"));
    w.new_window().unwrap();
    w.enter(caller);
    show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
    w.win_mut().layout_notice = None;
    let machine = w.machines.local_id().clone();
    w.take_effects();
    w.on_app_action(&machine, OpenAsked { terminal_id: Some(10), target: OpenInApp::File(file("notes")) });
    assert!(w.win().layout_notice.is_some());
    assert!(w.viewers[&pane].has_pending_edits());
    assert_eq!(w.viewers.len(), 1);
    assert!(w.take_effects().is_empty());
}

#[test]
fn rerouting_changes_leaves_the_hidden_draft_untouched() {
    let (mut w, _) = opened(session());
    let caller = w.layout.current();
    let machine = w.machines.local_id().clone();
    let request = || OpenAsked {
        terminal_id: Some(10),
        target: OpenInApp::Changes(yori_client::OpenChanges { folder: "/work".into(), ..Default::default() }),
    };
    w.on_app_action(&machine, request());
    let pane = *w.changes.keys().next().unwrap();
    w.changes.get_mut(&pane).unwrap().message = "draft".into();
    w.new_window().unwrap();
    w.enter(caller);
    show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
    w.win_mut().layout_notice = None;
    w.take_effects();
    w.on_app_action(&machine, request());
    assert!(w.win().layout_notice.is_some());
    assert_eq!(w.changes[&pane].message, "draft");
    assert!(w.take_effects().is_empty());
}
