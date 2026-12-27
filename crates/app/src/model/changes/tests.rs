use super::words::words;
use super::writes::MAX_WRITES;
use super::*;
use crate::language::InEnglish as _;
use crate::language::messages;
use yori_client::git::Write;
use yori_client::git::changes::Side;
use yori_client::git::diff::{Change, Direction, Hunk, Line, LineKind};

fn hunk(old_start: u32, new_start: u32, lines: &[(&str, LineKind)]) -> Hunk {
    let old_len = lines.iter().filter(|(_, k)| *k != LineKind::Added).count() as u32;
    let new_len = lines.iter().filter(|(_, k)| *k != LineKind::Removed).count() as u32;
    Hunk {
        old_start,
        old_len,
        new_start,
        new_len,
        section: "impl SessionStore".into(),
        lines: lines
            .iter()
            .map(|(t, k)| Line { kind: *k, text: t.to_string(), no_newline: false, raw: None })
            .collect(),
    }
}

fn file(path: &str, change: Change, hunks: Vec<Hunk>) -> FileDiff {
    FileDiff {
        path: path.into(),
        from: (change == Change::Renamed).then(|| "src/token.rs".into()),
        change,
        old_id: Some("1111".into()),
        new_id: Some("2222".into()),
        mode: Some("100644".into()),
        binary: false,
        hunks,
        whole: true,
    }
}

/// The board's diff: src/session/store.rs, a renamed and a new file.
pub(crate) fn board() -> View {
    use LineKind::*;
    let store = file(
        "src/session/store.rs",
        Change::Modified,
        vec![
            hunk(
                38,
                38,
                &[
                    ("    }", Context),
                    ("    pub fn touch(&mut self, id: &SessionId) {", Removed),
                    ("    pub fn refresh(&mut self, id: &SessionId, token: Token) -> Result<()> {", Added),
                    ("        Ok(())", Added),
                    ("    }", Context),
                ],
            ),
            hunk(71, 86, &[("    fn expire(&mut self) {", Context), ("        // keep", Added)]),
        ],
    );
    let mut changes = Changes::default();
    *changes.status_mut() = yori_client::git::Status { root: "/home/me/api".into(), ..Default::default() };
    *changes.staged_mut() = vec![file("src/auth/refresh.rs", Change::Modified, vec![hunk(1, 1, &[("a", Added)])])];
    *changes.unstaged_mut() = vec![
        store,
        file("tests/auth.rs", Change::New, vec![hunk(0, 1, &[("new", Added)])]),
        file("src/auth/token.rs", Change::Renamed, Vec::new()),
    ];
    let mut v = View::new(MachineId::new("aaaa"), "studio".into(), "/home/me/api/src".into(), TabId(9), None);
    assert!(v.want_read().is_some());
    assert!(v.on_read(Ok(ChangesRead::Repository(Box::new(changes)))).is_none());
    v
}

#[test]
fn a_read_lists_staged_then_not_staged_and_shows_the_first_not_staged() {
    let v = board();
    assert_eq!(v.title().in_english(), "api · changes");
    assert_eq!(v.entries().len(), 4);
    assert_eq!(v.selected, Some((List::Unstaged, "src/session/store.rs".into())));
    assert_eq!(v.commit_label().in_english(), "Commit 1 staged file");
    let (_, f) = v.file().unwrap();
    assert_eq!(f.counts(), (3, 1));
}

#[test]
fn rows_fold_unchanged_lines_between_hunks_and_highlight_changed_words() {
    let v = board();
    let rows = v.rows(DiffLayout::Unified);
    // 37 lines before the first hunk, folded; then the hunk.
    assert_eq!(rows[0], Row::Fold { before: 0, lines: 37 });
    assert!(matches!(&rows[1], Row::Hunk { index: 0, header } if header == "@@ −38,3 +38,4 @@ impl SessionStore"));
    let Row::Line(removed) = &rows[3] else { panic!("{:?}", rows[3]) };
    let Row::Line(added) = &rows[4] else { panic!() };
    assert_eq!((removed.old, removed.new, added.old, added.new), (Some(39), None, None, Some(39)));
    let word = |c: &Cell, i: usize| c.text[c.words[i].0..c.words[i].1].to_string();
    assert_eq!(word(removed, 0), "touch");
    assert_eq!(word(added, 0), "refresh");
    // 41..=70 unchanged between the hunks.
    assert!(rows.contains(&Row::Fold { before: 1, lines: 30 }));
    assert_eq!(View::hunk_rows(&rows).len(), 2);
}

#[test]
fn side_by_side_puts_a_removed_run_beside_the_added_run_after_it() {
    let v = board();
    let rows = v.rows(DiffLayout::SideBySide);
    let pairs: Vec<&Row> = rows.iter().filter(|r| matches!(r, Row::Pair(..))).collect();
    let Row::Pair(Some(l), Some(r)) = pairs[1] else { panic!("{:?}", pairs[1]) };
    assert_eq!((l.kind, r.kind), (LineKind::Removed, LineKind::Added));
    let Row::Pair(None, Some(r)) = pairs[2] else { panic!("{:?}", pairs[2]) };
    assert_eq!(r.text, "        Ok(())");
}

#[test]
fn an_expanded_fold_shows_the_unchanged_lines_once_read() {
    let mut v = board();
    // Built once for what it shows: drawn again, the same rows.
    let folded = v.rows(DiffLayout::Unified);
    assert!(Rc::ptr_eq(&folded, &v.rows(DiffLayout::Unified)), "not rebuilt each frame");
    assert!(!Rc::ptr_eq(&folded, &v.rows(DiffLayout::SideBySide)), "another layout, other rows");
    let job = v.expand(1).unwrap();
    assert_eq!(job, GitJob::Blob { root: "/home/me/api".into(), id: "1111".into() });
    assert!(v.expand(1).is_none(), "asked once");
    let text: String = (1..=80).map(|i| format!("line {i}\n")).collect();
    v.on_blob("1111", Ok((text, false)));
    let rows = v.rows(DiffLayout::Unified);
    assert!(!Rc::ptr_eq(&folded, &rows), "an expanded fold builds them again");
    assert!(!rows.contains(&Row::Fold { before: 1, lines: 30 }));
    let shown: Vec<&Cell> = rows.iter().filter_map(|r| if let Row::Line(c) = r { Some(c) } else { None }).collect();
    let first = shown.iter().find(|c| c.old == Some(41)).unwrap();
    // Numbered in the new side by the next hunk's offset.
    assert_eq!((first.text.as_str(), first.new), ("line 41", Some(56)));
}

#[test]
fn staging_a_hunk_sends_its_patch_checked_against_the_file_as_read() {
    let v = board();
    let Write::Hunk { patch, path, direction, index_id, work_id, raw } =
        v.hunk_write(List::Unstaged, "src/session/store.rs", 1).unwrap()
    else {
        panic!()
    };
    assert_eq!((path.as_str(), direction, index_id.as_str()), ("src/session/store.rs", Direction::Stage, "1111"));
    assert_eq!((work_id.as_deref(), raw), (Some("2222"), false));
    let patch = String::from_utf8(patch).unwrap();
    assert!(patch.contains("@@ -71 +86,2 @@") && !patch.contains("touch"), "{patch}");
    // From the staged list it's unstaged, checked against the index.
    let Write::Hunk { direction, index_id, work_id, .. } =
        v.hunk_write(List::Staged, "src/auth/refresh.rs", 0).unwrap()
    else {
        panic!()
    };
    assert_eq!((direction, index_id.as_str(), work_id), (Direction::Unstage, "2222", None));
    assert!(
        v.hunk_write(List::Unstaged, "src/session/store.rs", 2).unwrap_err().in_english().ends_with("has no hunk 3")
    );
    assert_eq!(v.file_write(List::Unstaged, "tests/auth.rs"), Ok(Write::StageFile(vec!["tests/auth.rs".into()])));
    // A plain file is unstaged by its name.
    let staged = Write::UnstageFile(vec!["src/auth/refresh.rs".into()]);
    assert_eq!(v.file_write(List::Staged, "src/auth/refresh.rs"), Ok(staged));
}

#[test]
fn changes_run_one_at_a_time_in_order_and_each_is_followed_by_a_read() {
    let mut v = board();
    let stage = v.hunk_write(List::Unstaged, "src/session/store.rs", 0).unwrap();
    assert!(matches!(v.queue(stage).unwrap(), Some(GitJob::Write { .. })));
    assert_eq!(v.queue(Write::Commit("one hunk".into())).unwrap(), None, "waits for the stage");
    let jobs = v.on_written(Ok(Made::Whole));
    assert!(matches!(&jobs[0], GitJob::Write { write: Write::Commit(m), .. } if m == "one hunk"));
    assert!(matches!(&jobs[1], GitJob::Changes { .. }));
    v.message = "one hunk".into();
    let jobs = v.on_written(Ok(Made::Git("3f2a9c1".into())));
    assert!(jobs.is_empty(), "a read already runs: it follows");
    assert!(v.again);
    let committed = messages::changes::committed_as(Theirs::code("3f2a9c1")).into();
    assert_eq!(v.said, Some(WriteLine { ok: true, text: committed }));
    assert!(v.message.is_empty());
    // A refusal is said in git's words.
    v.queue(Write::Commit("x".into())).unwrap();
    v.on_written(Err("changed since it was read: read again".into()));
    assert_eq!(v.said.as_ref().map(|s| s.ok), Some(false));
    for _ in 0..=MAX_WRITES {
        let _ = v.queue(Write::Commit("x".into()));
    }
    assert!(v.queue(Write::Commit("x".into())).is_err(), "bounded");
}

#[test]
fn a_second_hunk_waits_for_the_read_after_the_first_so_its_patch_is_checked_against_that() {
    let mut v = board();
    let first = v.hunk_write(List::Unstaged, "src/session/store.rs", 0).unwrap();
    v.queue(first).unwrap();
    // While the first is staged: refused, saying why, never queued with
    // the blob ids from before it.
    let why = v.hunk_write(List::Unstaged, "src/session/store.rs", 1).unwrap_err().in_english();
    assert!(why.contains("still making the last change"), "{why}");
    let jobs = v.on_written(Ok(Made::Whole));
    assert!(matches!(&jobs[..], [GitJob::Changes { .. }]));
    // Staged, but not read again yet: still refused.
    assert!(v.hunk_write(List::Unstaged, "src/session/store.rs", 1).is_err());
    // A read asked before the change landed doesn't count either.
    let mut early = board();
    assert!(early.want_read().is_some());
    early.queue(early.hunk_write(List::Unstaged, "src/session/store.rs", 0).unwrap()).unwrap();
    early.on_written(Ok(Made::Whole));
    let mut read = early.read.clone().unwrap();
    early.on_read(Ok(ChangesRead::Repository(Box::new(read.clone()))));
    assert!(early.hunk_write(List::Unstaged, "src/session/store.rs", 1).is_err(), "read before the change");
    // The read after it: its ids, so the next hunk goes.
    read.unstaged_mut()[0].old_id = Some("3333".into());
    early.on_read(Ok(ChangesRead::Repository(Box::new(read))));
    let Write::Hunk { index_id, .. } = early.hunk_write(List::Unstaged, "src/session/store.rs", 1).unwrap() else {
        panic!()
    };
    assert_eq!(index_id, "3333");
    v.on_read(Ok(ChangesRead::Repository(Box::new(v.read.clone().unwrap()))));
    assert!(v.hunk_write(List::Unstaged, "src/session/store.rs", 1).is_ok());
}

#[test]
fn a_big_file_is_folded_until_opened_and_a_binary_one_says_its_sizes() {
    let mut v = board();
    let many: Vec<(String, LineKind)> = (0..2_001).map(|i| (format!("l{i}"), LineKind::Added)).collect();
    let refs: Vec<(&str, LineKind)> = many.iter().map(|(t, k)| (t.as_str(), *k)).collect();
    v.read.as_mut().unwrap().unstaged_mut()[0].hunks = vec![hunk(0, 1, &refs)];
    assert_eq!(*v.rows(DiffLayout::Unified), [Row::Big(2_001)]);
    v.opened.insert((List::Unstaged, "src/session/store.rs".into()));
    assert!(v.rows(DiffLayout::Unified).len() > 2_000);
    v.read.as_mut().unwrap().unstaged_mut()[0].binary = true;
    assert_eq!(*v.rows(DiffLayout::Unified), [Row::Note(messages::changes::binary_unsized())]);
    assert!(matches!(v.want_sizes(), Some(GitJob::Sizes { new: Side::File(_), .. })));
    let Some(GitJob::Sizes { list, path, .. }) = v.want_sizes() else { unreachable!() };
    // Answered after another file was picked: still kept under its own.
    v.select(List::Staged, "src/auth/refresh.rs").unwrap();
    v.on_sizes(list, path, (Some(2_300_000), Some(2_400_000)));
    assert!(v.sizes.keys().all(|k| k == &(List::Unstaged, "src/session/store.rs".to_string())));
    v.select(List::Unstaged, "src/session/store.rs").unwrap();
    let [Row::Note(note)] = &*v.rows(DiffLayout::Unified) else { panic!("one note") };
    assert_eq!(note.in_english(), "binary, 2.3 MB → 2.4 MB: not shown");
    assert!(v.want_sizes().is_none());
}

#[test]
fn keys_step_through_hunks_and_files() {
    let mut v = board();
    v.step_hunk(1).unwrap();
    assert_eq!(v.hunk, 1);
    v.step_hunk(1).unwrap();
    assert_eq!(v.selected, Some((List::Unstaged, "tests/auth.rs".into())));
    v.step_hunk(-1).unwrap();
    assert_eq!((v.selected.as_ref().map(|s| s.1.as_str()), v.hunk), (Some("src/session/store.rs"), 1));
    v.step_file(-1).unwrap();
    assert_eq!(v.selected, Some((List::Staged, "src/auth/refresh.rs".into())));
}

#[test]
fn no_git_and_not_a_repository_say_so_and_a_failed_read_keeps_what_showed() {
    let mut v = board();
    v.want_read();
    v.on_read(Err("git took longer than 10 s".into()));
    assert!(v.read.is_some() && v.problem.as_ref().is_some_and(|p| p.in_english().contains("10 s")));
    v.want_read();
    v.on_read(Ok(ChangesRead::NoGit));
    assert_eq!(v.problem.clone().in_english().as_deref(), Some("git isn't installed on studio"));
    v.want_read();
    v.on_read(Ok(ChangesRead::NotARepository));
    assert_eq!(v.problem.clone().in_english().as_deref(), Some("this folder isn't in a repository"));
}

#[test]
fn word_highlights_skip_lines_that_changed_whole_and_spaces() {
    assert_eq!(words("let a = 1;", "completely different text here"), None);
    let (a, b) = words("foo(bar, baz)", "foo(bar, qux)").unwrap();
    assert_eq!((&"foo(bar, baz)"[a[0].0..a[0].1], &"foo(bar, qux)"[b[0].0..b[0].1]), ("baz", "qux"));
    let (a, b) = words("a  b", "a b").unwrap();
    assert!(a.is_empty() && b.is_empty());
    assert_eq!(words(&"x".repeat(3_000), "y"), None);
}

#[test]
fn a_target_during_a_read_waits_for_the_latest_list_and_scrolls_to_a_deletion() {
    let mut v = board();
    let mut read = v.read.clone().unwrap();
    v.want_read();
    v.set_target(Some(read.status().root.join("gone").display().to_string()), false);
    assert!(v.want_read().is_none());
    assert!(v.on_read(Ok(ChangesRead::Repository(Box::new(read.clone())))).is_some());
    v.reveal_target();
    read.unstaged_mut().push(file("gone", Change::Deleted, vec![]));
    assert!(v.on_read(Ok(ChangesRead::Repository(Box::new(read)))).is_none());
    v.reveal_target();
    assert_eq!(v.selected, Some((List::Unstaged, "gone".into())));
    assert_eq!(v.list_scroll, 4);
    assert!(v.target_file.is_none());
}
