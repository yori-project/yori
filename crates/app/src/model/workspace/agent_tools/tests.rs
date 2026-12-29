use super::*;
use crate::model::commands::Command;
use crate::model::workspace::{
    Effect, Read, TabSlot,
    tests::{T, connected, started, structured},
};
use yori_client::{OpenFile, OpenPlacement};

fn session() -> yori_client::Session {
    let mut session = structured("work", &["#000000000000000a", "#000000000000000b"], &[]);
    session.shared = false;
    session.terminals[1].parent = Some(session.terminals[0].id.clone());
    session
}

fn opened(session: yori_client::Session) -> (T, PaneId) {
    let mut w = connected(None, vec![session]);
    started(&mut w);
    w.run(Command::OpenSession, &["work".into()]).unwrap();
    w.take_effects();
    w.win_mut().window_focused = true;
    w.win_mut().window_shown = true;
    let host = w.layout.stored_focus().unwrap();
    (w, host)
}

fn ask(w: &mut Workspace, id: u64, file: OpenFile) -> PaneId {
    let machine = w.machines.local_id().clone();
    let path = file.path.clone();
    w.on_app_action(&machine, OpenAsked { terminal_id: Some(id), target: OpenInApp::File(file) });
    *w.viewers.iter().find(|(_, v)| v.path == path).unwrap().0
}

fn file(path: &str) -> OpenFile {
    OpenFile { path: path.into(), line: Some(2), end_line: Some(3), ..Default::default() }
}

fn read(text: &str, n: u64) -> Read {
    let path = std::path::Path::new("/work/file");
    let doc = crate::model::viewer::prepare(path, text.as_bytes(), text.len() as u64, false, &Default::default());
    Read { file: path.into(), stamp: yori_client::files::test_stamp(n), doc: Some(doc) }
}

#[test]
fn helper_uses_ancestor_without_inheriting_its_focus_and_local_divider_stays_local() {
    let (mut w, host) = opened(session());
    let pane = ask(&mut w, 11, OpenFile { focus: Some(true), ..file("one") });
    assert!(!w.tab_bell(w.layout.active().unwrap().id));
    assert_eq!(w.viewer_host(pane), Some((host, 0.5)));
    assert_eq!(w.layout.stored_focus(), Some(host));
    assert!(w.pane_lifts(host));
    assert!(!crate::model::panebar::bar(&w, &w.panes[&host]).to_tab);
    assert!(!w.pane_lifts(pane));
    assert!(w.pane_to_tab(host, TabSlot::End).is_err());
    let saved = w.saved();
    w.drag_divider(&[], 700.);
    assert!(w.viewer_host(pane).unwrap().1 < 0.5);
    w.rebuild();
    assert!(w.viewer_host(pane).unwrap().1 < 0.5);
    assert_eq!(w.saved().layouts, saved.layouts);
    assert!(w.saved().files.viewers.is_empty());
    assert!(!Workspace::take_effects(&mut w).iter().any(|e| matches!(e, Effect::Arrange { .. })));
}

#[test]
fn second_file_preserves_focus_and_orphans_keep_edits() {
    let (mut w, host) = opened(session());
    let a = ask(&mut w, 10, OpenFile { focus: Some(true), ..file("one") });
    assert_eq!(w.layout.stored_focus(), Some(a));
    let b = ask(&mut w, 10, file("two"));
    assert_eq!(w.layout.stored_focus(), Some(a));
    assert_eq!(w.viewer_host(a), None);
    assert_eq!(w.viewer_host(b), Some((host, 0.5)));
    w.on_read(b, Ok(read("one\ntwo\nthree", 1)));
    w.viewers.get_mut(&b).unwrap().edit(|ed| ed.insert_text("draft"));
    w.close_pane(host).unwrap();
    assert!(w.viewer_host(b).is_none());
    assert!(w.viewers[&b].is_dirty());
    assert_eq!(w.layout.stored_focus(), Some(a));
}

#[test]
fn closing_a_viewer_never_ends_its_terminal() {
    let (mut w, host) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    w.on_read(pane, Ok(read("one\ntwo\nthree", 1)));
    w.focus(pane);
    w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.insert_text("draft"));
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.win().prompt.is_some());
    w.answer(false);
    assert!(w.viewers[&pane].is_dirty());
    w.close_pane(pane).unwrap();
    w.answer(true);
    assert!(w.viewers.is_empty());
    assert_eq!(w.layout.stored_focus(), Some(host));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::EndChecked { .. })));
}

#[test]
fn focused_orphan_keeps_its_window_and_clean_background_orphan_closes() {
    for focused in [false, true] {
        let (mut w, host) = opened(session());
        let pane = ask(&mut w, 10, file("one"));
        if focused {
            w.focus(pane);
        }
        w.close_pane(host).unwrap();
        assert_eq!(w.viewers.contains_key(&pane), focused);
        assert_eq!(w.layout.stored_focus() == Some(pane), focused);
        assert!(w.viewer_host(pane).is_none());
    }
}

#[test]
fn zoom_blocks_focus_and_shared_narrow_and_missing_hosts_use_tabs() {
    let (mut w, host) = opened(session());
    w.toggle_zoom(Some(host)).unwrap();
    let pane = ask(&mut w, 10, OpenFile { focus: Some(true), ..file("zoom") });
    assert_eq!(w.zoomed_pane(), Some(host));
    assert!(w.tab_bell(w.layout.active().unwrap().id));
    assert!(w.viewer_host(pane).is_some());
    w.toggle_zoom(None).unwrap();
    assert!(!w.tab_bell(w.layout.active().unwrap().id));
    let mut g = w.win().geometry.unwrap();
    g.pane_area.as_mut().unwrap().w = 200.;
    w.set_geometry(g);
    let narrow = ask(&mut w, 10, file("narrow"));
    assert_eq!(w.viewer_host(narrow), None);
    let mut s = session();
    s.shared = true;
    let (mut w, host) = opened(s);
    for id in [10, 12] {
        let tab = ask(&mut w, id, file(&id.to_string()));
        assert_eq!(w.viewer_host(tab), None);
        assert_eq!(w.layout.stored_focus(), Some(host));
    }
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Resize { .. })));
}

#[test]
fn reasks_coalesce_and_unchanged_reads_jump_without_replacing_text() {
    let (mut w, host) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    assert_eq!(
        ask(&mut w, 10, OpenFile { line: Some(90), end_line: Some(u32::MAX), column: Some(u32::MAX), ..file("one") }),
        pane
    );
    w.on_read(pane, Ok(read(&"abc\n".repeat(150), 1)));
    assert!(w.viewers[&pane].reading);
    w.on_read(pane, Ok(Read { doc: None, ..read("", 1) }));
    let v = &w.viewers[&pane];
    assert_eq!(w.layout.stored_focus(), Some(host));
    assert_eq!(v.highlight_lines, Some((89, v.doc().unwrap().lines.len() - 1)));
    assert_eq!(v.top, 89 - v.rows / 3);
    assert_eq!(v.selection_text(), None);
    assert_eq!(v.editor.as_ref().unwrap().primary_visual(), (89, 3));
    w.files_on_focus();
    assert!(w.viewers[&pane].reading);
    w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.insert_text("draft"));
    w.on_read(pane, Ok(read("replacement", 2)));
    assert!(w.viewers[&pane].editor.as_ref().unwrap().text().contains("abcdraft"));
    assert_eq!(w.viewers[&pane].highlight_lines, None);
}

#[test]
fn visible_viewer_is_protected_at_capacity_and_replacement_is_clean() {
    let (mut w, host) = opened(session());
    let first = ask(&mut w, 10, file("one"));
    let split = ask(&mut w, 10, file("two"));
    assert!(!w.viewers.contains_key(&first));
    for i in 0..crate::model::viewer::MAX_VIEWERS {
        ask(&mut w, 10, OpenFile { placement: OpenPlacement::Tab, ..file(&format!("tab{i}")) });
    }
    assert_eq!(w.viewers.len(), crate::model::viewer::MAX_VIEWERS);
    assert_eq!(w.viewer_host(split), Some((host, 0.5)));
    assert!(!w.viewers.values().any(|v| v.path == "tab0"));
}

#[test]
fn other_windows_and_overlays_do_not_lose_focus() {
    let (mut w, host) = opened(session());
    let first = w.layout.current();
    let other = w.tab_to_new_window(None).unwrap();
    w.enter(first);
    w.take_raise();
    w.enter(first);
    let before = w.layout.stored_focus();
    let pane = ask(&mut w, 10, OpenFile { focus: Some(true), placement: OpenPlacement::Tab, ..file("one") });
    assert_eq!(w.layout.window_of_pane(pane), Some(other));
    assert_eq!(w.layout.stored_focus(), before);
    assert_eq!(w.take_raise(), None);
    assert_eq!(w.layout.active_in(other).unwrap().stored_focus(), host);
    assert_eq!(w.viewers[&pane].place.as_ref(), w.place_of_pane(host));
    w.enter(other);
    w.win_mut().window_focused = true;
    w.win_mut().window_shown = true;
    w.connect.open = true;
    let split = ask(&mut w, 10, OpenFile { focus: Some(true), ..file("two") });
    assert_eq!(w.layout.stored_focus(), Some(host));
    assert_eq!(w.viewer_host(split), Some((host, 0.5)));
}

#[test]
fn sharing_a_session_releases_local_leaves_and_never_serializes_a_viewer() {
    let (mut w, host) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    w.focus(pane);
    let mut listed = crate::model::workspace::tests::listed_again(w.local_sessions());
    listed.iter_mut().find(|s| s.name == "work").unwrap().shared = true;
    Workspace::on_sessions(&mut w, listed);
    assert_eq!(w.viewer_host(pane), None);
    assert_eq!(w.layout.stored_focus(), Some(pane));
    assert_eq!(w.layout.tab_of(host).unwrap().root.panes(), [host]);
    assert!(w.presentation.splits.is_empty());
}

#[test]
fn reasking_a_focused_file_preserves_the_editing_position() {
    let (mut w, _) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    w.on_read(pane, Ok(read("first\nsecond\nlast", 1)));
    w.focus(pane);
    w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.click(0, 1, false, false));
    ask(&mut w, 10, OpenFile { line: Some(u32::MAX), ..file("one") });
    w.on_read(pane, Ok(Read { doc: None, ..read("", 1) }));
    let v = &w.viewers[&pane];
    assert_eq!(v.highlight_lines, Some((2, 2)));
    assert_eq!(v.editor.as_ref().unwrap().primary_visual(), (0, 1));
}

#[test]
fn root_resolution_keeps_one_changes_tab_and_its_draft() {
    use crate::model::changes::{GitDone, GitJob};
    use yori_client::{
        OpenChanges,
        git::{Changes, ChangesRead, Compare},
    };
    let (mut w, host) = opened(session());
    let machine = w.machines.local_id().clone();
    for folder in ["/work", "/work/sub"] {
        let changes = OpenChanges { folder: folder.into(), file: Some("/work/sub/f".into()), ..Default::default() };
        w.on_app_action(&machine, OpenAsked { terminal_id: Some(10), target: OpenInApp::Changes(changes) });
        let pane = *w.changes.keys().next_back().unwrap();
        let mut read = Changes::default();
        read.status_mut().root = "/work".into();
        let job = GitJob::Changes { folder: folder.into(), compare: Compare::Uncommitted };
        w.on_git_done(Some(pane), &machine, job, Ok(GitDone::Changes(ChangesRead::Repository(Box::new(read)))));
        assert_eq!(w.layout.stored_focus(), Some(host));
        if folder == "/work" {
            w.changes.get_mut(&pane).unwrap().message = "draft".into();
        }
    }
    assert_eq!(w.changes.len(), 1);
    let view = w.changes_view().unwrap().1;
    assert_eq!(view.message, "draft");
    assert_eq!(view.place.as_ref(), w.place_of_pane(host));
}

#[test]
fn a_confirmed_reload_behind_a_refresh_only_discards_the_confirmed_generation() {
    for edit_again in [false, true] {
        let (mut w, host) = opened(session());
        let pane = ask(&mut w, 10, file("one"));
        w.on_read(pane, Ok(read("original", 1)));
        if edit_again {
            w.step_pane(1).unwrap();
        } else {
            w.focus(pane);
        }
        assert!(!w.tab_bell(w.layout.active().unwrap().id));
        ask(&mut w, 10, file("one"));
        let marked = w.tab_bell(w.layout.active().unwrap().id);
        w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.insert_text("draft"));
        w.run(Command::ViewerReload, &[]).unwrap();
        w.answer(true);
        if edit_again {
            w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.insert_text("later"));
        }
        w.focus(host);
        assert!(w.tab_has_edits(w.layout.active().unwrap().id));
        w.on_read(pane, Ok(Read { doc: None, ..read("", 1) }));
        if edit_again {
            assert!(w.viewers[&pane].is_dirty());
            assert!(!w.viewers[&pane].reading);
        } else {
            assert!(w.viewers[&pane].reading);
            w.on_read(pane, Ok(read("disk", 2)));
            assert!(!w.viewers[&pane].is_dirty());
            assert_eq!(w.viewers[&pane].editor.as_ref().unwrap().text(), "disk");
        }
        assert!(!marked);
    }
}

#[test]
fn closing_a_solo_tab_preserves_its_dirty_split_even_when_confirming_an_end() {
    use crate::model::workspace::end_question::tests::{ends, member};
    use yori_client::{PersonId, Role, Watcher};
    for watched in [true, false] {
        let mut solo = session();
        if watched {
            let mut other = member(7, "laptop", Role::Owner);
            other.is_you = true;
            other.counted_as = Some(Watcher { id: PersonId::Connection(other.id), name: other.name.clone() });
            solo.terminals[0].watchers.push(other);
        }
        let (mut w, host) = opened(solo);
        let pane = ask(&mut w, 10, file("one"));
        w.on_read(pane, Ok(read("first\nsecond", 1)));
        w.viewers.get_mut(&pane).unwrap().edit(|e| e.insert_text("draft"));
        let tab = w.layout.tab_of(host).unwrap().id;
        w.close_tab(tab).unwrap();
        assert_eq!(w.win().prompt.is_some(), watched);
        if watched {
            assert!(ends(&w.take_effects()).is_empty());
            w.answer(true);
        }
        let asked = ends(&w.take_effects());
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].2.len(), usize::from(watched));
        assert!(w.layout.tab(tab).is_none());
        assert_eq!(w.layout.tab_of(pane).unwrap().root.panes(), [pane]);
        assert!(w.viewers[&pane].is_dirty());
        assert_eq!(w.viewers[&pane].editor.as_ref().unwrap().text(), "first\ndraftsecond");
    }
}

#[test]
fn changed_reads_keep_the_focused_selection_and_viewport_even_when_another_file_opens() {
    let (mut w, _) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    let body = "abcdefghij\n".repeat(150);
    w.on_read(pane, Ok(read(&body, 1)));
    w.focus(pane);
    let v = w.viewers.get_mut(&pane).unwrap();
    v.edit(|ed| {
        ed.click(80, 8, false, false);
        ed.drag_to(80, 5);
    });
    v.top = 75;
    v.left = 3;
    ask(&mut w, 10, file("one"));
    w.on_read(pane, Ok(read(&format!("longer first line\n{body}"), 2)));
    let v = &w.viewers[&pane];
    assert_eq!(v.editor.as_ref().unwrap().primary_visual(), (80, 5));
    assert_eq!(v.selection_text().as_deref(), Some("fgh"));
    assert_eq!((v.top, v.left), (75, 3));
    assert_eq!(v.highlight_lines, Some((1, 2)));
    ask(&mut w, 10, file("two"));
    assert!(w.viewers[&pane].reading);
    w.on_read(pane, Ok(read("one\ntwo\nend", 3)));
    let v = &w.viewers[&pane];
    assert_eq!(v.editor.as_ref().unwrap().primary_visual(), (2, 3));
    assert_eq!(v.selection_text(), None);
    assert_eq!(v.highlight_lines, Some((1, 2)));
    assert_eq!(v.top, 0);
}

#[test]
fn a_standalone_viewer_does_not_override_a_pending_tab_selection() {
    let (mut w, host) = opened(session());
    let tab = w.layout.tab_of(host).unwrap().id;
    let pane = ask(&mut w, 10, OpenFile { placement: OpenPlacement::Tab, focus: Some(true), ..file("one") });
    assert_eq!(w.layout.stored_focus(), Some(pane));
    w.strip.selected = Some(w.strip.tab_keys[&tab].clone());
    w.rebuild();
    assert_eq!(w.layout.stored_focus(), Some(host));
}

#[test]
fn replacing_a_saving_split_keeps_it_and_respects_capacity() {
    let (mut w, _) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    w.on_read(pane, Ok(read("original", 1)));
    w.viewers.get_mut(&pane).unwrap().saving = true;
    for i in 1..crate::model::viewer::MAX_VIEWERS {
        ask(&mut w, 10, OpenFile { placement: OpenPlacement::Tab, ..file(&format!("tab{i}")) });
    }
    ask(&mut w, 10, file("two"));
    assert!(w.viewers[&pane].saving);
    assert_eq!(w.viewer_host(pane), None);
    assert_eq!(w.viewers.len(), crate::model::viewer::MAX_VIEWERS);
}

#[test]
fn an_inactive_dirty_split_gets_a_tint_without_scrolling() {
    let (mut w, _) = opened(session());
    let pane = ask(&mut w, 10, file("one"));
    w.on_read(pane, Ok(read(&"line\n".repeat(150), 1)));
    let viewer = w.viewers.get_mut(&pane).unwrap();
    viewer.edit(|ed| ed.insert_text("draft"));
    viewer.top = 50;
    ask(&mut w, 10, file("one"));
    assert_eq!(w.viewers[&pane].highlight_lines, Some((1, 2)));
    assert_eq!(w.viewers[&pane].top, 50);
}

#[test]
fn an_agent_uses_another_window_with_panes_without_taking_focus() {
    let (mut w, host) = opened(session());
    let caller = w.layout.current();
    let other = w.new_window().unwrap();
    w.enter(caller);
    super::super::layouts::tests::show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
    let pane = ask(&mut w, 10, OpenFile { focus: Some(true), ..file("notes") });
    assert_eq!(w.layout.window_of_pane(pane), Some(other));
    assert_eq!(w.layout.current(), caller);
    assert_eq!(w.layout.stored_focus(), Some(host));
    assert!(w.win().layout_card.is_none());
}

#[test]
fn without_any_panes_an_agent_gets_no_tab_or_card_and_the_person_hears_why() {
    let (mut w, _) = opened(session());
    super::super::layouts::tests::show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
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
    super::super::layouts::tests::show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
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
    super::super::layouts::tests::show(&mut w, r#"{"format":1,"root":{"type":"agents"}}"#);
    w.win_mut().layout_notice = None;
    w.take_effects();
    w.on_app_action(&machine, request());
    assert!(w.win().layout_notice.is_some());
    assert_eq!(w.changes[&pane].message, "draft");
    assert!(w.take_effects().is_empty());
}
