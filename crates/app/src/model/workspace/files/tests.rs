use super::*;

#[test]
fn a_commands_path_is_kept_from_home() {
    assert_eq!(tree_path("~/src/"), "src");
    assert_eq!(tree_path("~"), "");
    assert_eq!(tree_path("."), "");
    assert_eq!(tree_path("/etc/hosts"), "/etc/hosts");
}

fn open_split(w: &mut Workspace) -> PaneId {
    use crate::model::commands::Command;
    let host = w.layout.stored_focus();
    let args = ["box", "src/main.rs", "2-3", "--split", "--background"].map(String::from);
    w.run(Command::OpenFile, &args).unwrap();
    assert_eq!(w.layout.stored_focus(), host);
    let pane = w.layout.active().unwrap().root.panes()[1];
    let path = std::path::Path::new("/src/main.rs");
    let doc = crate::model::viewer::prepare(path, b"a\nb\nc", 5, false, &Default::default());
    let stamp = yori_client::files::test_stamp(1);
    w.on_read(pane, Ok(super::Read { file: path.into(), stamp, doc: Some(doc) }));
    pane
}

#[test]
fn split_command_keeps_the_host_and_highlights_without_selecting() {
    use crate::model::workspace::tests::{connected, started_as};
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    let pane = open_split(&mut w);
    let viewer = &w.viewers[&pane];
    assert_eq!(viewer.highlight_lines, Some((1, 2)));
    assert!(viewer.selection.is_none());
}

#[test]
fn cancelling_a_window_close_keeps_the_dirty_split_viewer() {
    use crate::model::workspace::tests::{connected, started_as};
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    w.new_window().unwrap();
    let host = started_as(&mut w, Some(false));
    let pane = open_split(&mut w);
    w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.insert_text("draft"));
    w.close_window(None).unwrap();
    assert!(w.win().prompt.is_some());
    w.answer(false);
    assert_eq!(w.viewer_host(pane), Some((host, 0.5)));
    assert!(w.viewers[&pane].is_dirty());
}

#[test]
fn focusing_a_viewer_during_a_background_read_protects_the_new_caret() {
    use crate::model::workspace::tests::{connected, started_as};
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    let pane = open_split(&mut w);
    let args = ["box", "src/main.rs", "1", "--background"].map(String::from);
    w.run(Command::OpenFile, &args).unwrap();
    w.focus(pane);
    w.viewers.get_mut(&pane).unwrap().edit(|ed| ed.click(2, 1, false, false));
    let path = Path::new("/src/main.rs");
    let doc = crate::model::viewer::prepare(path, b"aa\nb\nc", 6, false, &Default::default());
    let stamp = yori_client::files::test_stamp(2);
    w.on_read(pane, Ok(Read { file: path.into(), stamp, doc: Some(doc) }));
    let v = &w.viewers[&pane];
    assert_eq!(v.highlight_lines, Some((0, 0)));
    assert_eq!(v.editor.as_ref().unwrap().primary_visual(), (2, 1));
}

#[test]
fn invalid_file_options_never_open_a_viewer() {
    let (mut w, _) = crate::model::workspace::tests::connected_one();
    for bad in ["0", "2-1", "1-", "--tab --split", "--background --background", "2 3", "--bad"] {
        let args: Vec<_> = ["box", "file"].into_iter().chain(bad.split_whitespace()).map(String::from).collect();
        assert!(w.run(Command::OpenFile, &args).is_err());
        assert!(w.viewers.is_empty());
    }
}
