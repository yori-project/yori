//! Every row of the launch's table (`docs/designs/layout-state.md`).

use super::super::made::{are, mark, save, state, tabs, text, windows, with};
use super::*;
use crate::language::Theirs;

/// A file no version reads.
fn damaged() -> Found {
    Found::Text("{\"version\": 3,".into())
}

/// One a later release wrote.
fn newer() -> Found {
    Found::Text("{\"version\": 9}".into())
}

/// One the system doesn't give.
fn unreadable() -> Found {
    Found::Unreadable(NotUsable::NotRead(Theirs::error("Permission denied")))
}

/// Every file this version can't use.
fn unusable() -> [Found; 3] {
    [damaged(), newer(), unreadable()]
}

fn holds(text: &str) -> Found {
    Found::Text(text.into())
}

/// What an older version makes of `text`: `saved`, with the save's id it
/// found, which it writes back.
fn by_an_older_version(text: &str, saved: &Saved) -> String {
    let was: serde_json::Value = serde_json::from_str(text).unwrap();
    let new = match was.get("save") {
        Some(save) => with(saved, "", "save", save.clone()),
        None => saved.clone(),
    };
    serde_json::to_string(&new).unwrap()
}

#[test]
fn with_neither_file_it_is_a_first_launch() {
    let first = launch(&Found::Nothing, &Found::Nothing);
    let want = Launch {
        saved: None,
        writes: Writes::Both,
        copies: Vec::new(),
        replaced: None,
        left_out: LeftOut::default(),
        notice: None,
    };
    assert_eq!(first, want);
}

#[test]
fn with_only_the_copy_it_is_read_and_both_are_written_from_then_on() {
    let old = by_an_older_version("{}", &state(&[("w1", &["a"]), ("w2", &["b"])]));
    let it = launch(&Found::Nothing, &holds(&old));
    assert_eq!(windows(it.saved.as_ref().unwrap()), are(&[("w1", "a"), ("w2", "b")]));
    assert_eq!((it.writes, it.notice, it.replaced), (Writes::Both, None, None));
    assert_eq!(it.copies, [CopyMark { save: None, sha256: sha256_of(&old), at: None }]);
}

#[test]
fn a_window_of_settings_alone_in_an_older_versions_file_doesnt_come_back_as_it_never_did() {
    let old = by_an_older_version("{}", &state(&[("w1", &["a"]), ("w2", &[])]));
    let it = launch(&Found::Nothing, &holds(&old));
    assert_eq!(windows(&it.saved.unwrap()), are(&[("w1", "a")]));
}

#[test]
fn with_the_copy_gone_the_state_is_read() {
    let it = launch(&holds(&text(1, &[], &state(&[("w1", &["a"]), ("w2", &[])]))), &Found::Nothing);
    assert_eq!(windows(&it.saved.unwrap()), are(&[("w1", "a"), ("w2", "")]));
    assert_eq!((it.writes, it.notice, it.copies), (Writes::Both, None, Vec::new()));
}

#[test]
fn a_copy_the_state_knows_of_changes_nothing_whichever_save_it_is() {
    let (now, before) = (state(&[("w1", &["a", "b"])]), state(&[("w1", &["a"])]));
    let (latest, earlier) = (text(2, &[], &now), text(1, &[], &before));
    let known = [mark(1, &earlier, Some(7)), mark(2, &latest, Some(9))];
    let file = holds(&text(2, &known, &now));
    // The earlier: a crash, or a full disk, between the two writes.
    for (copy, mark) in [(&earlier, &known[0]), (&latest, &known[1])] {
        let it = launch(&file, &holds(copy));
        assert_eq!(tabs(it.saved.as_ref().unwrap()), "ab");
        assert_eq!((it.writes, it.notice, it.replaced), (Writes::Both, None, None));
        assert_eq!(it.copies, std::slice::from_ref(mark), "the one on the disk");
    }
}

#[test]
fn a_change_to_the_latest_copy_is_merged_without_a_word() {
    let mine = state(&[("w1", &["a"]), ("w2", &["b"])]);
    let latest = text(2, &[], &mine);
    let file = text(2, &[mark(2, &latest, Some(9))], &mine);
    let theirs = by_an_older_version(&latest, &state(&[("w1", &["a", "c"])]));
    let it = launch(&holds(&file), &holds(&theirs));
    assert_eq!(windows(it.saved.as_ref().unwrap()), are(&[("w1", "ac")]), "w2 was closed there");
    assert_eq!((it.writes, it.notice, it.replaced), (Writes::Both, None, None));
    assert_eq!(it.copies, [mark(2, &theirs, None)]);
}

#[test]
fn a_change_to_a_stale_copy_is_a_guess_which_is_said_and_the_state_it_replaces_set_aside() {
    let before = text(1, &[], &state(&[("w1", &["a"])]));
    let mine = state(&[("w1", &["a"]), ("w2", &["b"])]);
    let file = text(2, &[mark(1, &before, Some(7)), mark(2, "never written", Some(9))], &mine);
    let theirs = by_an_older_version(&before, &state(&[("w1", &["a", "c"])]));
    let it = launch(&holds(&file), &holds(&theirs));
    assert_eq!(windows(it.saved.as_ref().unwrap()), are(&[("w2", "b"), ("w1", "ac")]), "w2 isn't lost");
    assert_eq!(it.writes, Writes::Both);
    assert_eq!(it.notice, Some(Notice::Guessed(Some(7))), "when the copy it was used on was written");
    assert_eq!(it.replaced, Some(Replaced { save: save(2), text: file }));
}

#[test]
fn a_change_to_a_copy_of_no_save_is_a_guess_too() {
    let mine = state(&[("w1", &["a"]), ("w2", &["b"])]);
    let theirs = by_an_older_version("{}", &state(&[("w1", &["a"])]));
    let it = launch(&holds(&text(2, &[], &mine)), &holds(&theirs));
    assert_eq!(windows(it.saved.as_ref().unwrap()), are(&[("w2", "b"), ("w1", "a")]));
    assert_eq!(it.notice, Some(Notice::Guessed(None)));
    // Nor is one with no save the state's own when the state has none.
    let none = by_an_older_version("{}", &mine);
    let it = launch(&holds(&none), &holds(&theirs));
    assert_eq!(it.notice, Some(Notice::Guessed(None)));
    assert_eq!(it.replaced.unwrap().save, sha256_of(&none)[..16], "set aside under a name of its own");
}

#[test]
fn a_save_that_could_name_another_file_isnt_used_as_a_name() {
    let mine = with(&state(&[("w1", &["a"])]), "", "save", "../settings".into());
    let file = serde_json::to_string(&mine).unwrap();
    let theirs = by_an_older_version("{}", &state(&[("w1", &["c"])]));
    let it = launch(&holds(&file), &holds(&theirs));
    assert!(is_save(&it.replaced.unwrap().save));
}

#[test]
fn with_a_copy_that_cant_be_read_the_state_is_and_the_copy_is_left_alone() {
    let mine = state(&[("w1", &["a"])]);
    let known = [mark(1, "the last one", Some(7))];
    for copy in unusable() {
        let it = launch(&holds(&text(1, &known, &mine)), &copy);
        assert_eq!(tabs(it.saved.as_ref().unwrap()), "a");
        assert_eq!(it.writes, Writes::StateOnly);
        assert!(matches!(it.notice, Some(Notice::CopyLeftAlone(_))), "{:?}", it.notice);
        // Not taken for one of its own at the next launch either.
        assert_eq!(it.copies, known);
    }
}

#[test]
fn with_a_state_that_cant_be_read_the_copy_is_and_neither_is_written() {
    let copy = text(1, &[], &state(&[("w1", &["a"]), ("w2", &[])]));
    for file in unusable() {
        let it = launch(&file, &holds(&copy));
        assert_eq!(windows(it.saved.as_ref().unwrap()), are(&[("w1", "a"), ("w2", "")]));
        assert_eq!(it.writes, Writes::Nothing);
        assert!(matches!(it.notice, Some(Notice::NothingSaved(File::State, _))), "{:?}", it.notice);
    }
}

#[test]
fn with_a_state_that_cant_be_read_and_no_copy_a_fresh_window_opens_and_nothing_is_written() {
    for file in unusable() {
        for copy in unusable().into_iter().chain([Found::Nothing]) {
            let it = launch(&file, &copy);
            assert_eq!((it.saved, it.writes), (None, Writes::Nothing));
            assert!(matches!(it.notice, Some(Notice::NothingSaved(File::State, _))), "{:?}", it.notice);
        }
    }
}

#[test]
fn with_only_a_copy_that_cant_be_read_a_fresh_window_opens_and_nothing_is_written() {
    for copy in unusable() {
        let it = launch(&Found::Nothing, &copy);
        assert_eq!((it.saved, it.writes), (None, Writes::Nothing));
        assert!(matches!(it.notice, Some(Notice::NothingSaved(File::Copy, _))), "{:?}", it.notice);
    }
}

/// Both files as 0.2.0 left them, which knows only `layout.json`: this
/// version saved a window without tabs (w9) with the others and quit; 0.2.0
/// moved a tab from w1 to w2, closed w3 and quit.
const LATEST: [&str; 2] = [
    include_str!("../../../../golden/0.2.0/latest/window-state.json"),
    include_str!("../../../../golden/0.2.0/latest/layout.json"),
];

/// As [`LATEST`], from a `layout.json` that couldn't be written as this
/// version opened a window (w10): 0.2.0 opened one too, by the same id.
const STALE: [&str; 2] = [
    include_str!("../../../../golden/0.2.0/stale/window-state.json"),
    include_str!("../../../../golden/0.2.0/stale/layout.json"),
];

/// Each window's id with how many tabs it has.
fn sizes(it: &Launch) -> Vec<(&str, usize)> {
    it.saved.as_ref().unwrap().windows.iter().map(|w| (w.id.as_str(), w.tabs.len())).collect()
}

#[test]
fn what_0_2_0_did_with_the_latest_copy_is_kept_and_the_window_without_tabs_too() {
    let it = launch(&holds(LATEST[0]), &holds(LATEST[1]));
    assert_eq!(sizes(&it), [("w9", 0), ("w1", 1), ("w2", 2)]);
    assert_eq!((it.writes, it.notice, it.replaced), (Writes::Both, None, None));
}

#[test]
fn what_0_2_0_did_with_a_stale_copy_costs_neither_its_tab_nor_the_ones_it_lacked() {
    let it = launch(&holds(STALE[0]), &holds(STALE[1]));
    assert_eq!(sizes(&it), [("w9", 0), ("w2", 2), ("w1", 1), ("w10", 2)]);
    assert!(matches!(it.notice, Some(Notice::Guessed(Some(_)))), "{:?}", it.notice);
    assert_eq!(it.replaced.unwrap().text, STALE[0]);
}
