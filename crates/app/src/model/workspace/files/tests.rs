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

fn listing(folder: &str, entries: &[(&str, yori_client::files::EntryKind)]) -> Listing {
    Listing {
        folder: PathBuf::from(folder),
        entries: entries
            .iter()
            .map(|(name, kind)| yori_client::files::Entry { name: (*name).into(), kind: *kind, size: 0, link: false })
            .collect(),
        cut: false,
    }
}

#[test]
fn per_machine_default_folder_persists_lists_and_recovers_with_go_to_home() {
    use crate::model::sidebar::{Row, rows};
    use crate::model::workspace::CardField;
    let (mut w, _) = crate::model::workspace::tests::connected_one();
    let local = w.machines.local_id().clone();
    w.home = Some(PathBuf::from("/Users/alice"));

    // Configure per-machine default folder via machine card field.
    w.type_in_card(&local, CardField::DefaultFolder).unwrap();
    w.type_card_text("~/projects");
    w.apply_card_field().unwrap();
    assert_eq!(w.default_folder(&local), "projects");
    assert_eq!(w.saved().files.folder_homes.get(local.as_str()).map(String::as_str), Some("projects"));

    // Opening folders lists the configured default folder (not `""`).
    w.take_effects();
    w.run(Command::ToggleFolders, &[local.to_string()]).unwrap();
    let effects = w.take_effects();
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::ListFolder { machine, path, .. } if machine == &local && path == "projects")),
        "{effects:?}"
    );

    // If the configured default folder is missing on that machine, show refusal + "Go to ~".
    let missing = Refusal::NotThere(Said::AsSent("not there".into()));
    w.on_listed(&local, "projects", Asker::Sidebar, Err(missing));
    let (placed, _) = rows(&w);
    assert!(placed.iter().any(|p| matches!(&p.row, Row::EntryGoHome { machine, pin: None, .. } if machine == &local)));

    // Clicking "Go to ~" switches to OS home without erasing the saved setting.
    w.take_effects();
    w.browse_go_os_home(&local, None).unwrap();
    assert_eq!(w.active_folder(&local), "");
    assert_eq!(w.default_folder(&local), "projects");
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::ListFolder { path, .. } if path.is_empty())));

    // Resetting default folder clears it back to `~`.
    w.reset_default_folder(&local).unwrap();
    assert_eq!(w.default_folder(&local), "");
    assert!(w.saved().files.folder_homes.is_empty());
}

fn setup_browse_workspace() -> (crate::model::workspace::tests::T, MachineId) {
    use crate::model::settings::FolderMode;
    use crate::model::workspace::CardField;
    let (mut w, _) = crate::model::workspace::tests::connected_one();
    let local = w.machines.local_id().clone();
    w.home = Some(PathBuf::from("/Users/alice"));
    w.set_folder_mode(FolderMode::Browse);
    w.type_in_card(&local, CardField::DefaultFolder).unwrap();
    w.type_card_text("projects");
    w.apply_card_field().unwrap();
    w.run(Command::ToggleFolders, &[local.to_string()]).unwrap();
    w.take_effects();
    (w, local)
}

#[test]
fn browse_mode_navigates_into_folders_and_back_via_breadcrumbs() {
    use crate::model::sidebar::{Row, rows};
    use yori_client::files::EntryKind;
    let (mut w, local) = setup_browse_workspace();
    w.on_listed(
        &local,
        "projects",
        Asker::Sidebar,
        Ok(listing("/Users/alice/projects", &[("yori", EntryKind::Folder), ("README.md", EntryKind::File)])),
    );
    let (placed, _) = rows(&w);
    assert!(placed.iter().any(|p| matches!(&p.row, Row::FolderNav { current, .. } if current == "projects")));
    assert!(placed.iter().any(|p| matches!(
        &p.row,
        Row::Entry { path, folder: true, expanded: false, depth: 0, .. } if path == "projects/yori"
    )));

    // Drill into `projects/yori`: shows flat children of `projects/yori` only.
    w.browse_open(&local, None, "projects/yori").unwrap();
    w.on_listed(
        &local,
        "projects/yori",
        Asker::Sidebar,
        Ok(listing("/Users/alice/projects/yori", &[("Cargo.toml", EntryKind::File)])),
    );
    let (placed, _) = rows(&w);
    assert!(placed.iter().any(|p| matches!(&p.row, Row::FolderNav { current, .. } if current == "projects/yori")));
    assert!(placed.iter().any(|p| matches!(
        &p.row,
        Row::Entry { path, depth: 0, .. } if path == "projects/yori/Cargo.toml"
    )));
    assert!(!placed.iter().any(|p| matches!(&p.row, Row::Entry { path, .. } if path == "projects/README.md")));

    // Click ancestor breadcrumb segments backwards (`projects`, then `~`).
    w.browse_open(&local, None, "projects").unwrap();
    assert_eq!(w.active_folder(&local), "projects");
    w.browse_open(&local, None, "").unwrap();
    assert_eq!(w.active_folder(&local), "");
    assert_eq!(w.saved().files.folder_homes.get(local.as_str()).map(String::as_str), Some("projects"));
}
