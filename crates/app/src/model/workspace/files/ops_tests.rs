//! Unit tests for sidebar file-ops helpers, context menu gating, and open
//! viewer retargeting/closing on rename and delete.

use super::entry_path::{join_tree_path, parent_tree_path, rename_stem_end, validate_entry_name};
use super::ops::{DeleteAsk, DropOutcome, FileOpEffect, FileOpError, FileOpNotice, RenameAsk};
use super::sidebar_menu::{SidebarMenuAction, SidebarMenuTarget};
use crate::language::Said;
use crate::model::files::{InTree, Top};
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::MachineId;
use crate::model::viewer::prepare;
use crate::model::workspace::files::Asker;
use crate::model::workspace::{Effect, Workspace};
use std::path::{Path, PathBuf};
use yori_client::files::test_stamp;
use yori_client::files::{Entry, EntryKind, Listing};

fn test_workspace() -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "dev".into(), None);
    w.daemon = crate::model::workspace::Daemon::Connected;
    w.on_sessions(Vec::new());
    w
}

#[test]
fn entry_name_validation_rejects_empty_dots_and_separators() {
    assert_eq!(validate_entry_name("notes.md").unwrap(), "notes.md");
    assert_eq!(validate_entry_name("  .env  ").unwrap(), ".env");
    assert!(validate_entry_name("").is_err());
    assert!(validate_entry_name("   ").is_err());
    assert!(validate_entry_name(".").is_err());
    assert!(validate_entry_name("..").is_err());
    assert!(validate_entry_name("a/b").is_err());
    assert!(validate_entry_name("bad\0name").is_err());
}

#[test]
fn rename_stem_selects_stem_for_files_and_full_for_dotfiles_and_folders() {
    assert_eq!(rename_stem_end("report.final.md", false), "report.final".len());
    assert_eq!(rename_stem_end("README", false), "README".len());
    assert_eq!(rename_stem_end(".gitignore", false), ".gitignore".len());
    assert_eq!(rename_stem_end("dir.v1", true), "dir.v1".len());
}

#[test]
fn tree_paths_join_and_come_apart() {
    assert_eq!(join_tree_path("", "a.txt"), "a.txt");
    assert_eq!(join_tree_path("src", "main.rs"), "src/main.rs");
    assert_eq!(join_tree_path("/tmp/proj", "lib.rs"), "/tmp/proj/lib.rs");
    assert_eq!(parent_tree_path("src/main.rs"), "src");
    assert_eq!(parent_tree_path("main.rs"), "");
}

#[test]
fn sidebar_menu_dims_file_ops_on_older_daemons_and_enables_when_supported() {
    let mut w = test_workspace();
    let local = w.machines.local_id().clone();
    let at = InTree { machine: local.clone(), pin: None, path: "src/main.rs".into() };

    w.open_sidebar_menu(SidebarMenuTarget::File(at.clone()), (40.0, 40.0));
    let items = w.sidebar_menu_items();
    let rename = items.iter().find(|i| i.action == SidebarMenuAction::Rename).unwrap();
    let delete = items.iter().find(|i| i.action == SidebarMenuAction::Delete).unwrap();
    let hidden = items.iter().find(|i| i.action == SidebarMenuAction::ToggleHidden).unwrap();
    assert!(rename.dimmed.is_some(), "file-ops dimmed without capability");
    assert!(delete.dimmed.is_some(), "file-ops dimmed without capability");
    assert!(hidden.dimmed.is_none(), "hidden toggle works without file-ops");

    w.on_file_op(FileOpNotice::Capability { machine: local.clone(), supported: true });
    let items = w.sidebar_menu_items();
    let rename = items.iter().find(|i| i.action == SidebarMenuAction::Rename).unwrap();
    let delete = items.iter().find(|i| i.action == SidebarMenuAction::Delete).unwrap();
    assert!(rename.dimmed.is_none());
    assert!(delete.dimmed.is_none());
}

#[test]
fn pinned_folder_menu_offers_delete_and_deleting_folder_unpins_it() {
    let (mut w, local) = at_home();
    let folder = PathBuf::from("/home/u/proj");
    let pin = pinned(&mut w, "/home/u/proj");
    w.on_file_op(FileOpNotice::Capability { machine: local.clone(), supported: true });

    w.open_sidebar_menu(SidebarMenuTarget::Pin { machine: local.clone(), pin, folder: folder.clone() }, (20.0, 20.0));
    let items = w.sidebar_menu_items();
    let delete = items.iter().find(|i| i.action == SidebarMenuAction::Delete).expect("Delete item on pinned folder");
    assert!(delete.dimmed.is_none());

    w.effects.clear();
    w.on_file_op(FileOpNotice::DeletedPath {
        asked: DeleteAsk {
            machine: local.clone(),
            path: folder.display().to_string(),
            parent: "/home/u".into(),
            is_folder: true,
        },
        result: Ok(()),
    });
    assert!(w.effects.iter().any(|e| matches!(
        e,
        Effect::EditPins { edit: yori_client::PinEdit::Unpin(yori_client::PinItem::Pin(p)), .. } if *p == pin
    )));
    assert!(w.shown_pins(&local).is_empty(), "deleted pinned folder is unpinned immediately");
}

#[test]
fn rename_retargets_open_viewer_and_delete_closes_clean_but_keeps_dirty() {
    let mut w = test_workspace();
    let local = w.machines.local_id().clone();
    w.files.tree(&local).home = Some(PathBuf::from("/home/u"));

    w.open_file(&local, "src/a.rs").unwrap();
    let pane_a = w.shown_viewer().unwrap().0;
    let doc_a = prepare(Path::new("/home/u/src/a.rs"), b"fn a() {}\n", 10, false, &Default::default());
    w.viewers.get_mut(&pane_a).unwrap().take_read(PathBuf::from("/home/u/src/a.rs"), test_stamp(1), doc_a);

    let op = w.rename_entry(&local, "src", "pkg", true).unwrap().unwrap();
    let asked = RenameAsk { op, machine: local.clone(), from: "src".into(), to: "pkg".into(), is_folder: true };
    w.on_file_op(FileOpNotice::RenamedPath { asked, result: Ok("/home/u/pkg".into()) });
    assert_eq!(w.viewers[&pane_a].file, Some(PathBuf::from("/home/u/pkg/a.rs")));

    // Clean viewer closes when deleted.
    w.on_file_op(FileOpNotice::DeletedPath {
        asked: DeleteAsk { machine: local.clone(), path: "pkg/a.rs".into(), parent: "pkg".into(), is_folder: false },
        result: Ok(()),
    });
    assert!(!w.viewers.contains_key(&pane_a));

    // Dirty viewer stays open with a conflict banner when deleted.
    w.open_file(&local, "pkg/b.rs").unwrap();
    let pane_b = w.shown_viewer().unwrap().0;
    let doc_b = prepare(Path::new("/home/u/pkg/b.rs"), b"fn b() {}\n", 10, false, &Default::default());
    let v = w.viewers.get_mut(&pane_b).unwrap();
    v.take_read(PathBuf::from("/home/u/pkg/b.rs"), test_stamp(2), doc_b);
    v.edit(|e| e.insert_text("// dirty\n"));
    assert!(v.is_dirty());

    w.on_file_op(FileOpNotice::DeletedPath {
        asked: DeleteAsk { machine: local, path: "pkg/b.rs".into(), parent: "pkg".into(), is_folder: false },
        result: Ok(()),
    });
    assert!(w.viewers.contains_key(&pane_b), "dirty viewer must stay open");
    assert!(w.viewers[&pane_b].conflict.is_some());
}

/// This machine's tree, its home `/home/u` listed.
fn at_home() -> (Workspace, MachineId) {
    let mut w = test_workspace();
    let local = w.machines.local_id().clone();
    w.on_file_op(FileOpNotice::Capability { machine: local.clone(), supported: true });
    listed(&mut w, "", "/home/u");
    (w, local)
}

fn listed(w: &mut Workspace, path: &str, folder: &str) {
    let machine = w.machines.local_id().clone();
    let entries = vec![Entry { name: "src".into(), kind: EntryKind::Folder, size: 0, link: false }];
    let listing = Listing { folder: folder.into(), entries, cut: false };
    w.on_listed(&machine, path, Asker::Sidebar, Ok(listing));
}

fn pinned(w: &mut Workspace, folder: &str) -> yori_client::PinId {
    let id = yori_client::PinId::fresh();
    let pin = yori_client::Pinned::Pin(yori_client::Pin { id, folder: folder.into() });
    let machine = w.machines.local_id().clone();
    w.on_machine_pins(&machine, Some(yori_client::Pins { pinned: vec![pin], read_only: None, kept_unseen: 0 }));
    id
}

fn entry(machine: &MachineId, path: &str) -> InTree {
    InTree { machine: machine.clone(), pin: None, path: path.into() }
}

fn file_ops(w: &mut Workspace) -> Vec<FileOpEffect> {
    let ops = |e| if let Effect::FileOp(op) = e { Some(op) } else { None };
    std::mem::take(&mut w.effects).into_iter().filter_map(ops).collect()
}

#[test]
fn a_new_entrys_folder_is_opened_and_never_closed() {
    let (mut w, local) = at_home();
    let pin = pinned(&mut w, "/home/u/web");
    for _ in 0..2 {
        w.show_in_folder(&local, Some(pin), "/home/u/web");
        assert!(w.files.trees[&local].is_open(pin), "the pin's own folder");
    }
    for _ in 0..2 {
        w.show_in_folder(&local, Some(pin), "/home/u/web/src");
        assert!(w.files.trees[&local].is_expanded(Top::Pin(pin), "/home/u/web/src"));
    }
    for _ in 0..2 {
        w.show_in_folder(&local, None, "");
        assert!(w.folders_shown(&local));
        w.show_in_folder(&local, None, "src");
        assert!(w.files.trees[&local].is_expanded(Top::Home, "src"));
    }
}

#[test]
fn each_operation_is_answered_by_its_own_number() {
    let (mut w, local) = at_home();
    let file = w.create_file_in(&local, "", "a").unwrap();
    let folder = w.create_folder_in(&local, "", "a", None).unwrap();
    let renamed = w.rename_entry(&local, "b", "c", false).unwrap().unwrap();
    assert!(file < folder && folder < renamed);
    let refused = || FileOpError { already_exists: true, message: Said::AsSent("taken".into()) };
    let answer =
        FileOpNotice::CreatedFile { op: file, machine: local.clone(), parent: String::new(), result: Err(refused()) };
    assert_eq!(answer.op(), Some(file));
    let asked = RenameAsk { op: renamed, machine: local, from: "b".into(), to: "c".into(), is_folder: false };
    assert_eq!(FileOpNotice::RenamedPath { asked, result: Err(refused()) }.op(), Some(renamed));
}

#[test]
fn a_rename_to_the_same_name_asks_nothing() {
    let (mut w, local) = at_home();
    assert_eq!(w.rename_entry(&local, "src/a.rs", "a.rs", false), Ok(None));
    assert!(file_ops(&mut w).is_empty());
    assert!(w.rename_entry(&local, "src/a.rs", "a/b", false).is_err());
}

#[test]
fn a_folder_isnt_moved_into_itself_however_it_is_reached() {
    let (mut w, local) = at_home();
    // `~/link` leads to `~/src`.
    listed(&mut w, "link", "/home/u/src");
    w.effects.clear();
    let src = entry(&local, "src");
    for inside in ["src", "src/sub", "/home/u/src", "/home/u/src/sub", "link", "link/sub"] {
        let why = w.move_entry_into(&src, true, (&local, inside)).unwrap_err().in_english();
        assert!(why.contains("src"), "{inside}: {why}");
    }
    assert!(file_ops(&mut w).is_empty());
    // One whose name only starts the same.
    w.move_entry_into(&src, true, (&local, "src2")).unwrap();
    let [FileOpEffect::RenamePath(ask)] = &file_ops(&mut w)[..] else { panic!("one move") };
    assert_eq!((ask.from.as_str(), ask.to.as_str()), ("src", "src2/src"));
}

#[test]
fn a_move_to_the_folder_it_is_in_does_nothing() {
    let (mut w, local) = at_home();
    let file = entry(&local, "src/a.rs");
    for same in ["src", "/home/u/src"] {
        w.move_entry_into(&file, false, (&local, same)).unwrap();
    }
    assert!(file_ops(&mut w).is_empty());
    assert!(w.move_entry_into(&file, false, (&MachineId::new("other"), "")).is_err());
}

#[test]
fn a_drop_says_what_was_added_and_what_wasnt() {
    let words = |o: DropOutcome| o.words().map(|s| s.in_english()).unwrap_or_default();
    assert_eq!(words(DropOutcome::default()), "");
    let taken = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let one = DropOutcome { added: 2, taken: taken(&["a.txt"]), ..DropOutcome::default() };
    let said = words(one);
    assert!(said.contains('2') && said.contains("a.txt"), "{said}");
    let failed = vec![("b".to_string(), Said::AsSent("the disk is full".into()))];
    let said = words(DropOutcome { failed, ..DropOutcome::default() });
    assert!(said.contains("b") && said.contains("the disk is full"), "{said}");
}

#[test]
fn a_markdown_link_opens_a_file_beside_it_and_only_web_pages_go_outside() {
    let (mut w, local) = at_home();
    w.open_file(&local, "docs/README.md").unwrap();
    let pane = w.shown_viewer().unwrap().0;
    w.viewers.get_mut(&pane).unwrap().file = Some("/home/u/docs/README.md".into());
    let mut follow = |href: &str| w.follow_markdown_link(pane, href).map_err(|why| why.in_english());
    assert_eq!(follow("https://example.com/a"), Ok(Some("https://example.com/a".into())));
    assert_eq!(follow("#section"), Ok(None));
    for refused in ["smb://host/share", "javascript:alert(1)", "vscode://file/x"] {
        assert!(follow(refused).is_err(), "{refused}");
    }
    assert_eq!(follow("../src/main.rs#L4"), Ok(None));
    let (_, opened) = w.shown_viewer().unwrap();
    assert_eq!(opened.path, "/home/u/src/main.rs");
}

#[test]
fn a_read_by_the_old_name_is_dropped_and_asked_again_by_the_new() {
    let (mut w, local) = at_home();
    w.open_file(&local, "a.rs").unwrap();
    let pane = w.shown_viewer().unwrap().0;
    let asked = RenameAsk { op: 1, machine: local, from: "a.rs".into(), to: "b.rs".into(), is_folder: false };
    w.on_file_op(FileOpNotice::RenamedPath { asked, result: Ok("/home/u/b.rs".into()) });
    w.effects.clear();
    let read = |file: &str| {
        let doc = prepare(Path::new(file), b"fn a() {}\n", 10, false, &Default::default());
        Ok(super::Read { file: file.into(), stamp: test_stamp(1), doc: Some(doc) })
    };
    w.on_read(pane, read("/home/u/a.rs"));
    assert_eq!(w.viewers[&pane].file.as_deref(), Some(Path::new("/home/u/b.rs")));
    let again = |e: &Effect| matches!(e, Effect::ReadFile { path, .. } if path.ends_with("b.rs"));
    assert!(w.effects.iter().any(again), "{:?}", w.effects);
    w.on_read(pane, read("/home/u/b.rs"));
    assert!(w.viewers[&pane].doc().is_some());
}
