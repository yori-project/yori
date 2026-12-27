use super::*;

#[test]
fn a_commands_path_is_kept_from_home() {
    assert_eq!(tree_path("~/src/"), "src");
    assert_eq!(tree_path("~"), "");
    assert_eq!(tree_path("."), "");
    assert_eq!(tree_path("/etc/hosts"), "/etc/hosts");
}

#[test]
fn split_command_keeps_the_host_and_highlights_without_selecting() {
    use crate::model::commands::Command;
    use crate::model::workspace::tests::{connected, started_as};
    let mut w = connected(None, vec![]);
    let host = started_as(&mut w, Some(false));
    let args = ["box", "src/main.rs", "2-3", "--split", "--background"].map(String::from);
    w.run(Command::OpenFile, &args).unwrap();
    assert_eq!(w.layout.focused(), Some(host));
    let pane = w.layout.active().unwrap().root.panes()[1];
    let path = std::path::Path::new("/src/main.rs");
    let doc = crate::model::viewer::prepare(path, b"a\nb\nc", 5, false);
    let stamp = yori_client::files::test_stamp(1);
    w.on_read(pane, Ok(super::Read { file: path.into(), stamp, doc: Some(doc) }));
    let viewer = &w.viewers[&pane];
    assert_eq!(viewer.highlight_lines, Some((1, 2)));
    assert!(viewer.selection.is_none());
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
