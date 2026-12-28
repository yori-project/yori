//! Unit tests for the lossless multi-cursor inline editor and its workspace
//! save/conflict/dirty-close lifecycle.

use super::super::highlight::Role;
use super::*;
use crate::model::commands::Command;
use crate::model::workspace::{Effect, Read, Workspace, WriteError, WrittenFile};

fn test_stamp(n: u64) -> Stamp {
    yori_client::files::test_stamp(n)
}

#[test]
fn lossless_round_trip_preserves_crlf_bom_utf16_tabs_and_trailing_newline() {
    let cases: &[(&str, &[u8])] = &[
        ("empty", b""),
        ("single lf", b"\n"),
        ("lf with trailing", b"one\n\ttwo\n"),
        ("lf no trailing", b"one\n\ttwo"),
        ("crlf with trailing", b"one\r\ntwo\r\n"),
        ("crlf no trailing", b"one\r\ntwo"),
        ("utf8 bom", b"\xEF\xBB\xBFhello\n"),
        ("utf16le", b"\xFF\xFEh\0i\0\n\0"),
        ("utf16be", b"\xFE\xFF\0h\0i\0\n"),
    ];
    for (name, bytes) in cases {
        let doc = prepare(Path::new("f.txt"), bytes, bytes.len() as u64, false, &Default::default());
        assert!(doc.is_editable(), "{name} should be editable");
        let ed = Editor::new(doc.raw.as_deref().unwrap(), doc.encoding, doc.bom);
        assert_eq!(ed.to_bytes(), *bytes, "round-trip mismatch for {name}");
        assert!(!ed.is_dirty());
    }
}

#[test]
fn binary_cut_not_utf8_and_read_only_viewers_stay_read_only() {
    let id = MachineId::new("build");
    for (name, bytes, size, cut) in [
        ("logo.bin", &[0u8, 1, 2][..], 3u64, false),
        ("big.log", b"abc\n", 9 << 20, true),
        ("latin1.txt", b"caf\xe9\n", 5, false),
    ] {
        let mut v = Viewer::new(id.clone(), name.into(), None);
        let doc = prepare(Path::new(name), bytes, size, cut, &Default::default());
        v.take_read(PathBuf::from(name), test_stamp(1), doc);
        assert!(!v.is_editable(), "{name} must stay read-only");
    }
    let mut ro = Viewer::new_read_only(id, "main.rs".into(), None);
    let doc = prepare(Path::new("main.rs"), b"fn main() {}\n", 13, false, &Default::default());
    ro.take_read(PathBuf::from("main.rs"), test_stamp(1), doc);
    assert!(!ro.is_editable(), "worktrees preview must stay read-only");
}

#[test]
fn multi_cursor_typing_merging_and_undo_redo_restore_all_cursors() {
    let mut ed = Editor::new("foo = 1\nfoo = 2\nfoo = 3\n", Encoding::Utf8, false);
    // Select first "foo", then next two occurrences with Cmd/Ctrl+D.
    assert!(ed.select_next_occurrence());
    assert_eq!(ed.selection_text().as_deref(), Some("foo"));
    assert!(ed.select_next_occurrence());
    assert!(ed.select_next_occurrence());
    assert_eq!(ed.cursor_count(), 3);
    assert!(!ed.select_next_occurrence(), "no 4th occurrence");

    // Replace all three in one go, then type another character (coalesced).
    ed.insert_text("b");
    ed.insert_text("a");
    ed.insert_text("r");
    assert_eq!(ed.text(), "bar = 1\nbar = 2\nbar = 3");
    assert_eq!(ed.to_bytes(), b"bar = 1\nbar = 2\nbar = 3\n");
    assert!(ed.is_dirty());

    // Undo restores all three selections and clears dirty flag.
    assert!(ed.undo());
    assert_eq!(ed.text(), "foo = 1\nfoo = 2\nfoo = 3");
    assert_eq!(ed.cursor_count(), 3);
    assert_eq!(ed.selection_text().as_deref(), Some("foo\nfoo\nfoo"));
    assert!(!ed.is_dirty());

    // Redo reapplies all three edits cleanly.
    assert!(ed.redo());
    assert_eq!(ed.text(), "bar = 1\nbar = 2\nbar = 3");
    assert!(ed.is_dirty());

    // Escape collapses back to one cursor.
    assert!(ed.collapse_cursors());
    assert_eq!(ed.cursor_count(), 1);
    assert!(!ed.collapse_cursors());
}

#[test]
fn add_cursor_vertical_alt_click_and_line_matched_paste() {
    let mut ed = Editor::new("alpha\nb\ngamma", Encoding::Utf8, false);
    // Start at (0, 4) -> add cursor below on short line "b" (clamps to 1) and "gamma" (restores col 4).
    ed.click(0, 4, false, false);
    ed.add_cursor_vertical(1);
    ed.add_cursor_vertical(1);
    assert_eq!(ed.cursor_count(), 3);

    // Line-matched 3-line paste distributes one piece per cursor.
    ed.paste("1\n2\n3");
    assert_eq!(ed.text(), "alph1a\nb2\ngamm3a");

    // Alt+click toggles an existing cursor off when multiple exist.
    let (l, c) = ed.primary_visual();
    ed.click(l, c, false, true);
    assert_eq!(ed.cursor_count(), 2);
}

#[test]
fn auto_indent_tab_outdent_and_grapheme_deletion() {
    let mut ed = Editor::new("    let x = 1;\n", Encoding::Utf8, false);
    ed.move_line_end(false);
    ed.insert_newline();
    ed.insert_text("let y = 2;");
    assert_eq!(ed.text(), "    let x = 1;\n    let y = 2;");

    // Select both lines, indent and outdent.
    ed.select_all();
    ed.indent();
    assert_eq!(ed.text(), "        let x = 1;\n        let y = 2;");
    ed.outdent();
    assert_eq!(ed.text(), "    let x = 1;\n    let y = 2;");

    // Grapheme-aware backspace removes a whole combining cluster or emoji.
    let mut g = Editor::new("a\u{0301}b", Encoding::Utf8, false);
    g.move_right(false);
    assert_eq!(g.primary_visual(), (0, 2)); // 'a' + combining acute
    g.backspace();
    assert_eq!(g.text(), "b");
}

fn open_main_rs_workspace() -> (Workspace, crate::model::layout::PaneId) {
    let mut w = Workspace::new(
        crate::model::keymap::Keymap::defaults(crate::model::keymap::Platform::Mac),
        None,
        "local".into(),
        None,
    );
    w.on_connected();
    let local = w.machines.local_id().clone();
    w.open_file(&local, "src/main.rs").unwrap();
    let pane = w.shown_viewer().unwrap().0;
    let doc = prepare(Path::new("main.rs"), b"fn main() {}\n", 13, false, &Default::default());
    w.on_read(pane, Ok(Read { file: PathBuf::from("/h/src/main.rs"), stamp: test_stamp(1), doc: Some(doc) }));
    w.take_effects();
    (w, pane)
}

#[test]
fn viewer_live_highlights_and_dirty_close_prompts() {
    let (mut w, pane) = open_main_rs_workspace();
    let v = w.viewers.get_mut(&pane).unwrap();
    v.edit(|e| {
        e.move_line_end(false);
        e.insert_newline();
        e.insert_text("let x = 42;");
    });
    assert!(v.is_dirty());
    assert!(!v.rereads());
    let roles = roles_of(v.doc().unwrap(), 1);
    assert!(roles.iter().any(|(t, r)| t == "let" && *r == Role::Keyword), "{roles:?}");

    w.close_pane(pane).unwrap();
    assert!(w.viewers.contains_key(&pane), "dirty viewer waits for confirmation");
    assert!(w.win().prompt.is_some());
    w.answer(false);
    assert!(w.viewers.contains_key(&pane));
}

#[test]
fn workspace_save_conflict_and_overwrite_lifecycle() {
    let (mut w, pane) = open_main_rs_workspace();
    w.viewers.get_mut(&pane).unwrap().edit(|e| {
        e.move_line_end(false);
        e.insert_newline();
        e.insert_text("let x = 42;");
    });

    w.run(Command::ViewerSave, &[]).unwrap();
    let effects = w.take_effects();
    let save = effects.iter().find_map(|e| match e {
        Effect::WriteFile { path, bytes, unchanged, generation, .. } => {
            Some((path.clone(), bytes.clone(), *unchanged, *generation))
        }
        _ => None,
    });
    let (path, bytes, unchanged, generation) = save.expect("WriteFile effect");
    assert_eq!(path, "/h/src/main.rs");
    assert_eq!(bytes, b"fn main() {}\nlet x = 42;\n");
    assert_eq!(unchanged, Some(test_stamp(1)));

    w.on_written(
        pane,
        generation,
        Err(WriteError { message: "changed since it was read".into(), changed_on_disk: true }),
    );
    assert!(w.viewers.get(&pane).unwrap().conflict.is_some());
    assert!(w.win().prompt.is_some());
    w.answer(true);
    let force_effects = w.take_effects();
    let forced = force_effects.iter().find_map(|e| match e {
        Effect::WriteFile { unchanged, generation, .. } => Some((*unchanged, *generation)),
        _ => None,
    });
    assert_eq!(forced, Some((None, generation)));

    w.on_written(
        pane,
        generation,
        Ok(WrittenFile { file: PathBuf::from("/h/src/main.rs"), stamp: test_stamp(2), size: 25 }),
    );
    let v = w.viewers.get(&pane).unwrap();
    assert!(!v.is_dirty());
    assert!(v.conflict.is_none());
    assert_eq!(v.stamp, Some(test_stamp(2)));
    assert!(v.rereads());
}
