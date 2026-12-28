//! The shown worktree's files: each answer taken only for what asked
//! for it.

use super::*;
use crate::language::InEnglish as _;

/// Tab `pane`'s `Read` effects, as the files asked for.
fn text_asks(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::ReadFile { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn text_of(lines: &str) -> Result<crate::model::workspace::Read, crate::language::Said> {
    let path = Path::new("/any");
    let doc = crate::model::viewer::prepare(path, lines.as_bytes(), lines.len() as u64, false, &Default::default());
    Ok(crate::model::workspace::Read { file: path.into(), stamp: yori_client::files::test_stamp(1), doc: Some(doc) })
}

#[test]
fn a_files_text_is_never_shown_as_another_worktrees_or_another_files() {
    let (mut w, _, pane) = opened();
    let shown = |w: &T| {
        let (path, viewer) = w.worktrees.views[&pane].detail.as_ref().unwrap().text.clone().unwrap();
        (path, viewer.doc().map(|d| d.lines.join("\n")))
    };
    // A file of /h/fix is being read when /h/draft is shown and a file of
    // it clicked.
    w.worktrees_click(pane, Hit::Row("/h/fix".into()));
    w.take_effects();
    w.worktrees_click(pane, Hit::Entry { path: "a.rs".into(), folder: false });
    assert_eq!(text_asks(&w.take_effects()), ["/h/fix/a.rs"]);
    w.worktrees_click(pane, Hit::Row("/h/draft".into()));
    w.worktrees_click(pane, Hit::Entry { path: "c.rs".into(), folder: false });
    assert!(text_asks(&w.take_effects()).is_empty(), "one read at a time: c.rs follows a.rs's");
    // a.rs's answer isn't c.rs's text; c.rs is asked for now.
    w.on_read(pane, text_of("from a.rs"));
    assert_eq!(shown(&w), ("c.rs".into(), None));
    assert_eq!(text_asks(&w.take_effects()), ["/h/draft/c.rs"]);
    w.on_read(pane, text_of("from c.rs"));
    assert_eq!(shown(&w), ("c.rs".into(), Some("from c.rs".into())));
}

/// The changes of the worktree at `root`, as a read gives them: the files
/// at `paths`, changed.
fn changes_of(root: &str, paths: &[&str], binary: bool) -> crate::model::changes::GitDone {
    use yori_client::git::diff::{Change, FileDiff};
    use yori_client::git::{Changes, ChangesRead, Status};
    let file = |path: &&str| FileDiff {
        path: path.to_string(),
        from: None,
        change: Change::Modified,
        old_id: Some("1".repeat(40)),
        new_id: Some("2".repeat(40)),
        mode: None,
        binary,
        hunks: Vec::new(),
        whole: true,
    };
    let status = Status { root: root.into(), ..Status::default() };
    let mut read = Changes::default();
    *read.status_mut() = status;
    *read.compare_mut() = tree_at(root);
    *read.branch_mut() = paths.iter().map(file).collect();
    crate::model::changes::GitDone::Changes(ChangesRead::Repository(Box::new(read)))
}

#[test]
fn a_changed_submodule_shows_its_diff_and_sizes_are_only_the_shown_worktrees() {
    use crate::model::changes::{GitDone, List};
    let (mut w, local, pane) = opened();
    let read = |root: &str| GitJob::Changes { folder: root.into(), compare: tree_at(root) };
    let detail = |w: &T| w.worktrees.views[&pane].detail.clone().unwrap();
    // A submodule at another commit: a folder that is itself the change.
    w.worktrees_click(pane, Hit::Row("/h/fix".into()));
    w.on_git_done(Some(pane), &local, read("/h/fix"), Ok(changes_of("/h/fix", &["a.rs", "vendor/lib"], false)));
    assert_eq!(detail(&w).selected(), Some("a.rs"), "the first changed file shows at once");
    w.worktrees_click(pane, Hit::Entry { path: "vendor/lib".into(), folder: true });
    assert_eq!(detail(&w).selected(), Some("vendor/lib"), "selected, not only opened");
    assert!(detail(&w).text.is_none(), "as its diff");
    // A binary file's sizes, asked for in /h/fix, come once /h/draft shows
    // a file of the same path: they aren't its sizes.
    w.on_git_done(Some(pane), &local, read("/h/fix"), Ok(changes_of("/h/fix", &["logo.png"], true)));
    w.bar_turn(Instant::now());
    let effects = w.take_effects();
    let sizes = effects.iter().find_map(|e| match e {
        Effect::Git { job: job @ GitJob::Sizes { .. }, .. } => Some(job.clone()),
        _ => None,
    });
    let sizes = sizes.expect("the binary file's sizes are asked for");
    w.worktrees_click(pane, Hit::Row("/h/draft".into()));
    w.on_git_done(Some(pane), &local, read("/h/draft"), Ok(changes_of("/h/draft", &["logo.png"], true)));
    w.on_git_done(Some(pane), &local, sizes, Ok(GitDone::Sizes(Some(1), Some(2))));
    assert!(!detail(&w).changes.sizes.contains_key(&(List::Branch, "logo.png".into())), "another worktree's");
}

#[test]
fn a_name_only_new_file_shown_at_once_is_read_as_its_text() {
    use crate::model::changes::GitDone;
    use yori_client::git::ChangesRead;
    use yori_client::git::diff::Change;
    let (mut w, local, pane) = opened();
    w.worktrees_click(pane, Hit::Row("/h/fix".into()));
    w.take_effects();
    // The read lists its one change, a new file, by name only.
    let mut done = changes_of("/h/fix", &["past.txt"], false);
    if let GitDone::Changes(ChangesRead::Repository(read)) = &mut done {
        read.branch_mut()[0].change = Change::New;
    }
    let job = GitJob::Changes { folder: "/h/fix".into(), compare: tree_at("/h/fix") };
    w.on_git_done(Some(pane), &local, job, Ok(done));
    assert_eq!(text_asks(&w.take_effects()), ["/h/fix/past.txt"], "its text is asked for, unclicked");
    w.on_read(pane, text_of("the new file"));
    let (path, viewer) = w.worktrees.views[&pane].detail.as_ref().unwrap().text.clone().unwrap();
    assert_eq!((path.as_str(), viewer.doc().map(|d| d.lines.join("\n"))), ("past.txt", Some("the new file".into())));
}

#[test]
fn n_more_under_a_folder_of_the_tree_shows_all_its_rows() {
    use crate::model::files::MAX_ROWS;
    use crate::model::worktrees::tree::TreeRow;
    use yori_client::files::{Entry, EntryKind, Listing};
    let (mut w, local, pane) = opened();
    w.worktrees_click(pane, Hit::Row("/h/fix".into()));
    let entries =
        (0..MAX_ROWS + 5).map(|n| Entry { name: format!("f{n:04}"), kind: EntryKind::File, size: 0, link: false });
    let listing = Listing { folder: "/h/fix".into(), entries: entries.collect(), cut: false };
    w.on_worktree_listed(pane, &local, "/h/fix", Ok(listing));
    let rows = |w: &T| w.worktrees.views[&pane].detail.as_ref().unwrap().tree_rows().to_vec();
    assert_eq!(rows(&w).len(), MAX_ROWS + 1);
    assert_eq!(rows(&w).last(), Some(&TreeRow::More { folder: String::new(), hidden: 5, depth: 0 }));
    w.worktrees_click(pane, Hit::More(String::new()));
    assert_eq!(rows(&w).len(), MAX_ROWS + 5, "all of them, with no row saying more");
}

#[test]
fn the_diff_starts_from_what_the_daemon_compared_the_worktree_with_and_follows_each_list() {
    let (mut w, local, pane) = opened();
    let reads = |effects: &[Effect]| -> Vec<GitJob> {
        let git = effects.iter().filter_map(|e| match e {
            Effect::Git { job: job @ GitJob::Changes { .. }, .. } => Some(job.clone()),
            _ => None,
        });
        git.collect()
    };
    w.take_effects();
    w.worktrees_click(pane, Hit::Row("/h/draft".into()));
    let base = |commit: &str| ComparedWith::MergeBase {
        branch: "main".into(),
        commit: commit.into(),
        counts: AgainstDefault { ahead: 1, behind: 0, files_changed: 1, insertions: 2, deletions: 0 },
    };
    let read = |with: ComparedWith| GitJob::Changes { folder: "/h/draft".into(), compare: Compare::WorkingTree(with) };
    assert_eq!(reads(&w.take_effects()), [read(base(BASE))], "from the merge base its list names");
    w.on_git_done(Some(pane), &local, read(base(BASE)), Ok(changes_of("/h/draft", &["a.rs"], false)));
    // The same facts again: nothing is read again for the list alone.
    listed_again(&mut w, &local, api());
    assert!(reads(&w.take_effects()).is_empty());
    // Main moved on and draft was rebased: its diff is read from the new
    // base.
    let moved = "9".repeat(40);
    let with = |fact: ComparedWith| {
        let mut list = api();
        list.repositories[0].worktrees[1].state =
            State::Read(Facts { last_commit_at: Some(9), compared_with: fact, uncommitted: 2 });
        list
    };
    listed_again(&mut w, &local, with(base(&moved)));
    assert_eq!(reads(&w.take_effects()), [read(base(&moved))]);
    // No default branch any more: against its own commit, as the daemon
    // says, once the read under way is answered.
    listed_again(&mut w, &local, with(ComparedWith::Head));
    w.on_git_done(Some(pane), &local, read(base(&moved)), Ok(changes_of("/h/draft", &["a.rs"], false)));
    assert_eq!(reads(&w.take_effects()), [read(ComparedWith::Head)]);
    // Git can't read it there: nothing to start a diff from, so none is read.
    let mut unreadable = api();
    unreadable.repositories[0].worktrees[1].state = State::Unreadable { reason: "index file corrupt".into() };
    listed_again(&mut w, &local, unreadable);
    let detail = w.worktrees.views[&pane].detail.clone().unwrap();
    assert_eq!(detail.unreadable.as_ref().in_english().as_deref(), Some("index file corrupt"));
}
