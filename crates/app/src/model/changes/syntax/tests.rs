use super::*;
use crate::model::changes::{DiffLayout, Row};
use crate::model::highlight::Role;
use crate::model::layout::TabId;
use crate::model::machines::MachineId;
use yori_client::git::diff::{Change, Hunk, Line, LineKind};
use yori_client::git::{Changes, ChangesRead, Status};

/// The old side: a function inside a block comment that opens far above
/// the hunk, so only the whole file says its line is a comment.
const OLD: &str = "/* retired\nconst A: u32 = 1;\nconst B: u32 = 2;\nconst C: u32 = 3;\nconst D: u32 = 4;\nfn total() -> u32 { 1 }\n*/\n";
/// The new side: the same line changed, the comment gone.
const NEW: &str = "// retired\nconst A: u32 = 1;\nconst B: u32 = 2;\nconst C: u32 = 3;\nconst D: u32 = 4;\nfn total() -> u32 { 2 }\n// end\n";

fn changed(path: &str, old_id: &str, new_id: &str) -> FileDiff {
    let line = |kind, text: &str| Line { kind, text: text.into(), no_newline: false, raw: None };
    let lines = vec![
        line(LineKind::Context, "const D: u32 = 4;"),
        line(LineKind::Removed, "fn total() -> u32 { 1 }"),
        line(LineKind::Added, "fn total() -> u32 { 2 }"),
    ];
    FileDiff {
        path: path.into(),
        from: None,
        change: Change::Modified,
        old_id: Some(old_id.into()),
        new_id: Some(new_id.into()),
        mode: None,
        binary: false,
        hunks: vec![Hunk { old_start: 5, old_len: 2, new_start: 5, new_len: 2, section: String::new(), lines }],
        whole: true,
    }
}

/// A view showing `file`, not staged.
fn view(file: FileDiff) -> View {
    let mut v = View::new(MachineId::new("aaaa"), "studio".into(), "/home/me/api".into(), TabId(9), None);
    v.want_read();
    let status = Status { root: "/home/me/api".into(), ..Default::default() };
    let mut read = Changes::default();
    *read.status_mut() = status;
    *read.unstaged_mut() = vec![file];
    v.on_read(Ok(ChangesRead::Repository(Box::new(read))));
    v
}

fn asks(jobs: Vec<GitJob>) -> Vec<SideAsk> {
    jobs.into_iter()
        .map(|job| match job {
            GitJob::Syntax(ask) => ask,
            other => panic!("{other:?}"),
        })
        .collect()
}

fn rust(text: &str) -> Result<GitDone, crate::language::Said> {
    Ok(GitDone::Syntax(SideSyntax::of(Language::Rust, SideText::Whole(text.into()))))
}

/// The cells of the file shown: the unchanged line, the removed, the added.
fn cells(v: &View) -> Vec<Cell> {
    let rows = v.rows(DiffLayout::Unified);
    rows.iter()
        .filter_map(|row| match row {
            Row::Line(cell) => Some(cell.clone()),
            _ => None,
        })
        .collect()
}

/// A line's highlighted words and their roles, or `None` for a plain line.
fn roles(v: &View, cell: &Cell) -> Option<Vec<(String, Role)>> {
    let spans = v.file_syntax()?.line(cell, Column::Old)?;
    Some(spans.iter().map(|s| (cell.text[s.start..s.end].to_string(), s.role)).collect())
}

#[test]
fn both_sides_of_the_file_shown_are_asked_for_once_each_by_blob_and_language() {
    let mut v = view(changed("src/lib.rs", "aa11", "bb22"));
    let asked = asks(v.want_syntax());
    let key = |id: &str| SideKey { id: id.into(), language: Language::Rust };
    assert_eq!(
        asked,
        [
            SideAsk { root: "/home/me/api".into(), source: Side::Blob("aa11".into()), key: key("aa11") },
            SideAsk { root: "/home/me/api".into(), source: Side::File("src/lib.rs".into()), key: key("bb22") },
        ]
    );
    assert!(v.want_syntax().is_empty(), "asked once");
    assert_eq!(v.file_syntax().unwrap().state(), Highlight::Reading);
    // A path that says no language, and a file with no lines, ask for nothing.
    let mut v = view(changed("notes.txt", "aa11", "bb22"));
    assert!(v.want_syntax().is_empty());
    assert_eq!(v.file_syntax().unwrap().state(), Highlight::Plain);
    let mut v = view(FileDiff { binary: true, hunks: Vec::new(), ..changed("src/lib.rs", "aa11", "bb22") });
    assert!(v.want_syntax().is_empty());
}

#[test]
fn the_diff_is_plain_until_both_sides_are_in_then_each_line_takes_its_sides_roles() {
    let mut v = view(changed("src/lib.rs", "aa11", "bb22"));
    let asked = asks(v.want_syntax());
    let [unchanged, removed, added] = &cells(&v)[..] else { panic!() };
    v.on_syntax(asked[0].key.clone(), rust(OLD));
    assert_eq!(v.file_syntax().unwrap().state(), Highlight::Reading);
    assert_eq!(roles(&v, removed), None, "one side in: still plain");
    v.on_syntax(asked[1].key.clone(), rust(NEW));
    assert_eq!(v.file_syntax().unwrap().state(), Highlight::Highlighted);
    assert!(v.file_syntax().unwrap().notes().is_empty());
    // The old side's line is inside its comment, which opens outside the hunk.
    assert_eq!(roles(&v, removed), Some(vec![("fn total() -> u32 { 1 }".into(), Role::Comment)]));
    assert_eq!(roles(&v, unchanged), Some(vec![("const D: u32 = 4;".into(), Role::Comment)]), "from the old side");
    // Side by side, the right column is the new side's file: the same line is code there.
    let right = v.file_syntax().unwrap().line(unchanged, Column::New).unwrap();
    assert_eq!(right[0].role, Role::Keyword);
    let added = roles(&v, added).unwrap();
    assert!(added.contains(&("fn".into(), Role::Keyword)), "{added:?}");
    assert!(added.contains(&("total".into(), Role::Function)), "{added:?}");
}

#[test]
fn a_side_over_1_mib_is_plain_and_says_so_and_the_other_side_is_coloured() {
    let mut v = view(changed("src/lib.rs", "aa11", "bb22"));
    let asked = asks(v.want_syntax());
    v.on_syntax(asked[0].key.clone(), Ok(GitDone::Syntax(SideSyntax::of(Language::Rust, SideText::TooBig))));
    v.on_syntax(asked[1].key.clone(), rust(NEW));
    let syntax = v.file_syntax().unwrap();
    let notes: Vec<_> = syntax.notes().iter().map(|note| note.in_english()).collect();
    assert_eq!((syntax.state(), notes), (Highlight::Highlighted, vec!["not highlighted: over 1 MiB".to_string()]));
    let [unchanged, removed, added] = &cells(&v)[..] else { panic!() };
    assert_eq!(roles(&v, removed), None, "the old side's line is plain");
    assert!(roles(&v, added).is_some());
    assert!(roles(&v, unchanged).is_some_and(|r| r.contains(&("const".into(), Role::Keyword))), "from the new side");
    // Both over: nothing is coloured, and it is said once.
    v.on_syntax(asked[1].key.clone(), Ok(GitDone::Syntax(SideSyntax::of(Language::Rust, SideText::TooBig))));
    let syntax = v.file_syntax().unwrap();
    let notes: Vec<_> = syntax.notes().iter().map(|note| note.in_english()).collect();
    assert_eq!((syntax.state(), notes), (Highlight::Plain, vec!["not highlighted: over 1 MiB".to_string()]));
}

#[test]
fn a_line_that_is_not_its_sides_line_stays_plain() {
    let mut v = view(changed("src/lib.rs", "aa11", "bb22"));
    let asked = asks(v.want_syntax());
    v.on_syntax(asked[0].key.clone(), rust(OLD));
    // The work tree's file changed after the diff was read.
    v.on_syntax(asked[1].key.clone(), rust(&NEW.replace("{ 2 }", "{ 3 }")));
    let [_, removed, added] = &cells(&v)[..] else { panic!() };
    assert!(roles(&v, removed).is_some());
    assert_eq!(roles(&v, added), None);
}

#[test]
fn a_side_that_could_not_be_read_says_why_and_is_asked_for_again_with_the_next_read() {
    let mut v = view(changed("src/lib.rs", "aa11", "bb22"));
    let asked = asks(v.want_syntax());
    v.on_syntax(asked[0].key.clone(), rust(OLD));
    v.on_syntax(asked[1].key.clone(), Err("the machine didn't answer".into()));
    let notes = v.file_syntax().unwrap().notes();
    assert_eq!(notes[0].in_english(), "not highlighted: the machine didn't answer");
    assert!(v.want_syntax().is_empty(), "not asked again until the view reads again");
    v.want_read();
    let status = Status { root: "/home/me/api".into(), ..Default::default() };
    let mut again = Changes::default();
    *again.status_mut() = status;
    *again.unstaged_mut() = vec![changed("src/lib.rs", "aa11", "bb22")];
    v.on_read(Ok(ChangesRead::Repository(Box::new(again))));
    let asked = asks(v.want_syntax());
    assert_eq!(asked.len(), 1, "only the side that failed");
    assert_eq!(asked[0].source, Side::File("src/lib.rs".into()));
}

#[test]
fn folded_lines_opened_later_are_coloured_from_the_old_side() {
    let mut v = view(changed("src/lib.rs", "aa11", "bb22"));
    let asked = asks(v.want_syntax());
    v.on_syntax(asked[0].key.clone(), rust(OLD));
    v.on_syntax(asked[1].key.clone(), rust(NEW));
    assert!(v.expand(0).is_some());
    v.on_blob("aa11", Ok((OLD.into(), false)));
    let opened = cells(&v);
    assert_eq!(opened[1].text, "const A: u32 = 1;");
    assert_eq!(roles(&v, &opened[1]), Some(vec![("const A: u32 = 1;".into(), Role::Comment)]));
}

#[test]
fn a_renamed_files_old_side_is_read_as_its_old_names_language_and_the_oldest_sides_go_first() {
    let renamed =
        FileDiff { from: Some("total.py".into()), change: Change::Renamed, ..changed("total.rs", "aa11", "bb22") };
    let mut v = view(renamed);
    let asked = asks(v.want_syntax());
    assert_eq!((asked[0].key.language, asked[1].key.language), (Language::Python, Language::Rust));
    v.on_syntax(asked[1].key.clone(), rust(NEW));
    assert!(v.want_syntax().is_empty(), "the new side is kept, the old still waited for");
    for n in 0..SIDES_KEPT {
        v.on_syntax(SideKey { id: format!("{n:04}"), language: Language::Rust }, rust(NEW));
    }
    let again = asks(v.want_syntax());
    assert_eq!(again.len(), 1, "the new side went as the oldest kept, and is asked for again");
    assert_eq!(again[0].key, asked[1].key);
}
