//! What is on the disk after each write, and after one that failed.

use super::super::made::{are, mark, save, state, text, windows, with};
use super::super::tests::{Folder, SAVED};
use super::*;
use crate::model::persist::stamp::Stamped;

/// Let nothing be written to `file`: where the new text goes first is a
/// folder.
fn cant_be_written(folder: &Folder, file: &str) {
    std::fs::create_dir(folder.0.join(format!("{file}.new"))).unwrap();
}

fn can_be_written(folder: &Folder, file: &str) {
    std::fs::remove_dir(folder.0.join(format!("{file}.new"))).unwrap();
}

fn stamped(folder: &Folder, file: &str) -> Stamped {
    serde_json::from_str(&folder.text(file)).unwrap()
}

/// What an older version does with `layout.json`: it reads `saved` from it
/// changed, and writes the keys it doesn't know back.
fn older_version_leaves(folder: &Folder, saved: &Saved) {
    let was: serde_json::Value = serde_json::from_str(&folder.text(COPY_FILE)).unwrap();
    folder.write(COPY_FILE, &serde_json::to_string(&with(saved, "", "save", was["save"].clone())).unwrap());
}

/// The states set aside, by save.
fn set_aside(folder: &Folder) -> Vec<String> {
    let names = std::fs::read_dir(&folder.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut saves: Vec<String> =
        names.filter_map(|n| Some(n.strip_prefix("window-state.")?.strip_suffix(".json")?.to_string())).collect();
    saves.sort();
    saves
}

#[test]
fn a_save_is_the_same_in_both_files_and_the_state_knows_the_copy() {
    let folder = Folder::new("both");
    let mut store = Store::open(&folder.0).store;
    assert_eq!(store.save(state(&[("w1", &["a"])])).unwrap(), SAVED);
    assert_eq!(store.save(state(&[("w1", &["a", "b"])])).unwrap(), SAVED);
    let (file, copy) = (stamped(&folder, STATE_FILE), stamped(&folder, COPY_FILE));
    assert_eq!((&file.save, &file.saved), (&copy.save, &copy.saved));
    assert!(copy.copies.is_empty());
    assert_eq!(file.copies.len(), 2, "the one that was on the disk, and this one");
    let last = file.copies.last().unwrap();
    assert_eq!((&last.save, &last.sha256), (&copy.save, &sha256_of(&folder.text(COPY_FILE))));
    assert_ne!(file.copies[0].save, last.save, "each save has an id of its own");
}

#[test]
fn a_crash_between_the_two_writes_loses_nothing_and_isnt_taken_for_an_older_version() {
    let folder = Folder::new("crash");
    let mut store = Store::open(&folder.0).store;
    store.save(state(&[("w1", &["a"])])).unwrap();
    let earlier = folder.text(COPY_FILE);
    store.save(state(&[("w1", &["a"]), ("w2", &["b"])])).unwrap();
    // `window-state.json` was renamed into place, `layout.json` not yet.
    folder.write(COPY_FILE, &earlier);
    let opened = Store::open(&folder.0);
    assert_eq!(windows(&opened.saved.unwrap()), are(&[("w1", "a"), ("w2", "b")]));
    assert!(opened.said.is_empty(), "{:?}", opened.said);
    assert!(set_aside(&folder).is_empty());
}

#[test]
fn a_crash_before_a_rename_leaves_the_file_as_it_was() {
    let folder = Folder::new("half");
    let mut store = Store::open(&folder.0).store;
    store.save(state(&[("w1", &["a"])])).unwrap();
    for half in ["window-state.json.new", "layout.json.new"] {
        folder.write(half, "{\"version\": 3, \"win");
        let opened = Store::open(&folder.0);
        assert_eq!((windows(&opened.saved.unwrap()), opened.said), (are(&[("w1", "a")]), Vec::new()));
    }
    assert_eq!(store.save(state(&[("w1", &["b"])])).unwrap(), SAVED, "a half-written one is no obstacle");
}

#[test]
fn the_copy_isnt_written_when_the_state_couldnt_be() {
    let folder = Folder::new("state-fails");
    let mut store = Store::open(&folder.0).store;
    store.save(state(&[("w1", &["a"])])).unwrap();
    let before = (folder.text(STATE_FILE), folder.text(COPY_FILE));
    cant_be_written(&folder, STATE_FILE);
    let why = store.save(state(&[("w1", &["b"])])).unwrap_err().in_english();
    assert!(why.contains(STATE_FILE) && why.contains("aren't being saved"), "{why}");
    assert_eq!((folder.text(STATE_FILE), folder.text(COPY_FILE)), before);
    can_be_written(&folder, STATE_FILE);
    assert_eq!(store.save(state(&[("w1", &["b"])])).unwrap(), SAVED);
}

#[test]
fn a_copy_that_cant_be_written_is_said_with_its_time_until_it_can() {
    let folder = Folder::new("copy-fails");
    let mut store = Store::open(&folder.0).store;
    store.save(state(&[("w1", &["a"])])).unwrap();
    let stale = folder.text(COPY_FILE);
    cant_be_written(&folder, COPY_FILE);
    for tabs in [&["a", "b"][..], &["a", "b", "c"]] {
        let Saving::Written { copy_behind: Some(why), .. } = store.save(state(&[("w1", tabs)])).unwrap() else {
            panic!("the copy was written")
        };
        let why = why.in_english();
        let says = "layout.json couldn't be written, so an older Yori would show your windows as they were at ";
        assert!(why.starts_with(says), "{why}");
        assert_eq!(folder.text(COPY_FILE), stale);
        // However many saves fail, the copy on the disk stays known.
        let known = stamped(&folder, STATE_FILE).copies;
        assert_eq!(known.len(), 2);
        assert_eq!(known[0].sha256, sha256_of(&stale));
        assert_eq!(windows(&folder.read().unwrap()), are(&[("w1", &tabs.concat())]), "nothing is lost");
    }
    can_be_written(&folder, COPY_FILE);
    assert_eq!(store.save(state(&[("w1", &["a"])])).unwrap(), SAVED, "the line goes");
}

#[test]
fn a_first_copy_that_cant_be_written_has_no_time_to_say() {
    let folder = Folder::new("copy-never");
    cant_be_written(&folder, COPY_FILE);
    let Saving::Written { copy_behind: Some(why), .. } =
        Store::open(&folder.0).store.save(state(&[("w1", &["a"])])).unwrap()
    else {
        panic!("the copy was written")
    };
    assert_eq!(why.in_english(), "layout.json couldn't be written, so an older Yori wouldn't show your windows");
}

#[test]
fn an_older_version_used_on_a_stale_copy_loses_nothing_and_what_it_replaced_is_kept() {
    let folder = Folder::new("stale");
    let mut store = Store::open(&folder.0).store;
    store.save(state(&[("w1", &["a"])])).unwrap();
    cant_be_written(&folder, COPY_FILE);
    store.save(state(&[("w1", &["a"]), ("w2", &["b"])])).unwrap();
    drop(store);
    can_be_written(&folder, COPY_FILE);
    let before = folder.text(STATE_FILE);
    let its_save = stamped(&folder, STATE_FILE).save.unwrap();
    older_version_leaves(&folder, &state(&[("w1", &["a", "c"])]));

    let Opened { mut store, saved, said } = Store::open(&folder.0);
    let saved = saved.unwrap();
    assert_eq!(windows(&saved), are(&[("w2", "b"), ("w1", "ac")]));
    let said: Vec<String> = said.iter().map(|s| s.in_english()).collect();
    assert!(said[0].starts_with("An older Yori was used with windows saved at "), "{said:?}");
    assert!(said[0].ends_with("so a tab you closed may be there again."), "{said:?}");
    assert_eq!(folder.text(STATE_FILE), before, "a launch alone writes nothing");
    assert!(set_aside(&folder).is_empty());

    assert_eq!(store.save(saved.clone()).unwrap(), SAVED);
    assert_eq!(set_aside(&folder), std::slice::from_ref(&its_save));
    assert_eq!(folder.text(&format!("window-state.{its_save}.json")), before);
    store.save(saved).unwrap();
    assert_eq!(set_aside(&folder), [its_save], "once");
    assert!(Store::open(&folder.0).said.is_empty(), "said once");
}

#[test]
fn nothing_is_saved_until_what_a_guess_replaced_is_set_aside() {
    let folder = Folder::new("aside-fails");
    folder.write(STATE_FILE, &text(2, &[], &state(&[("w1", &["a"])])));
    folder.write(COPY_FILE, &text(1, &[], &state(&[("w1", &["b"])])));
    let before = (folder.text(STATE_FILE), folder.text(COPY_FILE));
    let aside = format!("window-state.{}.json", save(2));
    cant_be_written(&folder, &aside);
    let Opened { mut store, saved, .. } = Store::open(&folder.0);
    let saved = saved.unwrap();
    let why = store.save(saved.clone()).unwrap_err().in_english();
    assert!(why.contains(&aside) && why.contains("aren't being saved"), "{why}");
    assert_eq!((folder.text(STATE_FILE), folder.text(COPY_FILE)), before);
    can_be_written(&folder, &aside);
    assert_eq!(store.save(saved).unwrap(), SAVED);
    assert_eq!(folder.text(&aside), before.0);
}

#[test]
fn the_newest_three_states_set_aside_are_kept_and_no_other_file_is_touched() {
    let folder = Folder::new("three");
    let others = ["window-state.mine.json", "window-state.json.bak", "settings.json"];
    for other in others {
        folder.write(other, "mine");
    }
    for n in 1..=5 {
        let replaced = Replaced { save: save(n), text: format!("{n}") };
        aside::set_aside(&folder.0, &replaced).unwrap();
        let file = std::fs::File::options().write(true).open(aside::place(&folder.0, &replaced)).unwrap();
        // One that was set aside by a clock ahead of this one counts too.
        file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1000 + u64::from(n))).unwrap();
    }
    assert_eq!(set_aside(&folder), [save(3), save(4), save(5), "mine".into()]);
    assert!(others.iter().all(|other| folder.text(other) == "mine"));
}

#[test]
fn a_copy_this_version_cant_read_is_never_written_over_not_at_a_later_launch_either() {
    let folder = Folder::new("copy-kept");
    let first = state(&[("w1", &["a"])]);
    Store::open(&folder.0).store.save(first.clone()).unwrap();
    let newer = "{\"version\": 9, \"windows\": \"in another shape\"}";
    folder.write(COPY_FILE, newer);
    for _ in 0..3 {
        let Opened { mut store, saved, said } = Store::open(&folder.0);
        assert_eq!(saved, Some(first.clone()));
        let said: Vec<String> = said.iter().map(|s| s.in_english()).collect();
        assert!(said[0].contains(COPY_FILE) && said[0].contains("newer Yori (version 9)"), "{said:?}");
        assert_eq!(store.save(first.clone()).unwrap(), SAVED);
        assert_eq!(folder.text(COPY_FILE), newer);
    }
}

#[test]
fn a_file_put_back_by_hand_is_read_as_any_other() {
    let folder = Folder::new("by-hand");
    let mut store = Store::open(&folder.0).store;
    store.save(state(&[("w1", &["a"])])).unwrap();
    let backup = (folder.text(STATE_FILE), folder.text(COPY_FILE));
    store.save(state(&[("w1", &["a", "b"])])).unwrap();
    store.save(state(&[("w1", &["a", "b", "c"])])).unwrap();
    // The copy alone: from a save the state no longer knows, so a guess.
    folder.write(COPY_FILE, &backup.1);
    let opened = Store::open(&folder.0);
    assert_eq!((windows(&opened.saved.unwrap()), opened.said.len()), (are(&[("w1", "abc")]), 1));
    // The state alone: the copy is from a save after it, nothing of it lost.
    let latest = folder.text(COPY_FILE);
    store.save(state(&[("w1", &["a", "b", "c"])])).unwrap();
    assert_ne!(latest, folder.text(COPY_FILE));
    folder.write(STATE_FILE, &backup.0);
    assert_eq!(windows(&folder.read().unwrap()), are(&[("w1", "abc")]));
    // Both, or the state with no copy: as they were, nothing to say.
    folder.write(COPY_FILE, &backup.1);
    let opened = Store::open(&folder.0);
    assert_eq!((windows(&opened.saved.unwrap()), opened.said.len()), (are(&[("w1", "a")]), 0));
    std::fs::remove_file(folder.0.join(COPY_FILE)).unwrap();
    assert_eq!(windows(&folder.read().unwrap()), are(&[("w1", "a")]));
}

#[test]
fn a_time_of_another_day_is_said_with_its_date() {
    let folder = Folder::new("day");
    let stale = text(1, &[], &state(&[("w1", &["a"])]));
    let used = text(1, &[], &state(&[("w1", &["b"])]));
    let day = 24 * 60 * 60 * 1000;
    folder.write(COPY_FILE, &used);
    let said_of = |at| {
        folder.write(STATE_FILE, &text(2, &[mark(1, &stale, Some(at))], &state(&[("w1", &["a"])])));
        Store::open(&folder.0).said[0].in_english()
    };
    assert!(!said_of(now()).contains(" on "), "{}", said_of(now()));
    let earlier = said_of(now() - 40 * day);
    assert!(earlier.contains(" on ") && earlier.contains(" 20"), "{earlier}");
}

#[test]
fn a_window_left_out_of_a_save_has_what_a_newer_version_gave_it_back_in_a_later_one() {
    let folder = Folder::new("left-out-window");
    let both = state(&[("w1", &["a"]), ("w2", &["b"])]);
    folder.write(STATE_FILE, &text(1, &[], &with(&both, "/windows/1", "layout", "wide".into())));
    let mut store = Store::open(&folder.0).store;
    // For a while there was only settings in it.
    store.save(state(&[("w1", &["a", "b"])])).unwrap();
    assert_eq!(windows(&stamped(&folder, STATE_FILE).saved), are(&[("w1", "ab")]));
    store.save(state(&[("w1", &["a", "b"])])).unwrap();
    store.save(both).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&folder.text(STATE_FILE)).unwrap();
    assert_eq!(saved["windows"][1]["layout"], "wide");
}

#[test]
fn what_didnt_fit_after_a_merge_is_said_with_the_file_that_has_it() {
    let ids: Vec<String> = (1..=10).map(|n| format!("w{n}")).collect();
    let all: Vec<(&str, &[&str])> = ids.iter().map(|id| (id.as_str(), &[][..])).collect();
    let viewers: Vec<serde_json::Value> =
        (0..33).map(|n| serde_json::json!({"machine": "m", "path": format!("{n}.md"), "window": "w1"})).collect();
    let mine = with(&state(&all[..9]), "", "files", serde_json::json!({"viewers": viewers}));
    let theirs = state(&[("w10", &["a"])]);
    // Said and kept after a guess, and where the copy was the latest.
    for used_on in [1, 2] {
        let folder = Folder::new(&format!("no-room-{used_on}"));
        folder.write(STATE_FILE, &text(2, &[], &mine));
        folder.write(COPY_FILE, &text(used_on, &[], &theirs));
        let before = folder.text(STATE_FILE);
        let Opened { mut store, saved, said } = Store::open(&folder.0);
        let said: Vec<String> = said.iter().map(|s| s.in_english()).collect();
        let kept = format!("window-state.{}.json", save(2));
        if used_on == 1 {
            assert!(said[0].starts_with("An older Yori was used"), "{said:?}");
            assert!(said[2].starts_with("1 open file didn't fit") && said[2].ends_with(&kept), "{said:?}");
        }
        let windows = &said[if used_on == 1 { 1 } else { 0 }];
        assert!(windows.contains("didn't fit") && windows.ends_with(&kept), "{said:?}");
        store.save(saved.unwrap()).unwrap();
        assert_eq!(folder.text(&kept), before);
    }
}

#[cfg(unix)]
#[test]
fn old_states_set_aside_that_cant_be_tidied_dont_stop_the_saving() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = Folder::new("untidy");
    folder.write(STATE_FILE, &text(2, &[], &state(&[("w1", &["a"])])));
    folder.write(COPY_FILE, &text(1, &[], &state(&[("w1", &["b"])])));
    let Opened { mut store, saved, .. } = Store::open(&folder.0);
    // Files can be made in it, but it can't be listed.
    let mode = |mode| std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o300);
    let saving = store.save(saved.unwrap());
    mode(0o700);
    assert_eq!(saving.unwrap(), SAVED);
    assert_eq!(set_aside(&folder), [save(2)]);
}
