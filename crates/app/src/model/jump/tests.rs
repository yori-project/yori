//! Jump anywhere's tests: its list, matching and ranking.

use super::*;
use crate::language::{Languages, OwnPack, Tag, Theirs, messages, read};
use crate::model::commands::Command;
use crate::model::snippets::SnippetTarget;
use std::sync::Arc;

fn command(c: Command) -> Item {
    Item { target: Target::Command(c), title: c.title(), detail: None, key: None, runs: None }
}

fn session(id: &str) -> Item {
    Item {
        target: Target::Session { machine: "m".into(), session: id.into() },
        title: Theirs::name(id).into(),
        detail: Some(messages::jump::session().into()),
        key: None,
        runs: None,
    }
}

fn ids(j: &Jump) -> Vec<String> {
    (0..j.results.len()).map(|i| j.result(i).unwrap().target.id()).collect()
}

fn commands() -> Vec<Item> {
    Command::all().into_iter().filter(|c| !c.needs_argument()).map(command).collect()
}

#[test]
fn a_subsequence_matches_and_starts_of_words_rank_first() {
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.type_text("splrt", &[]);
    assert_eq!(ids(&j), ["pane.split-right"]);
    j.backspace(&[]);
    j.backspace(&[]);
    j.type_text("d", &[]);
    assert_eq!(ids(&j)[0], "pane.split-down", "{:?}", ids(&j));
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.type_text("np", &[]);
    assert_eq!(ids(&j)[0], "pane.next", "word starts: Next Pane: {:?}", ids(&j));
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.type_text("show tab 9", &[]);
    assert_eq!(ids(&j), ["tab.select-9"], "spaces are ignored");
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.type_text("PASTE", &[]);
    assert_eq!(ids(&j)[0], "edit.paste", "any case");
}

#[test]
fn a_whole_name_beats_a_longer_one_it_starts() {
    let mut j = Jump::new(vec![session("api-2"), session("api")], &[], &Languages::default());
    j.type_text("api", &[]);
    assert_eq!(ids(&j), ["api", "api-2"]);
}

#[test]
fn with_nothing_typed_places_come_first_each_group_what_was_used_last_first_then_the_lists_order() {
    let items = vec![session("a"), session("b"), command(Command::SplitRight), command(Command::NewTab)];
    let recent = [Target::Command(Command::NewTab), Target::Session { machine: "m".into(), session: "b".into() }];
    let j = Jump::new(items.clone(), &recent, &Languages::default());
    assert_eq!(ids(&j), ["b", "a", "tab.new", "pane.split-right"]);
    assert_eq!(j.count, 4);
    // And among equal matches, recent use breaks the tie.
    let mut j = Jump::new(
        vec![session("api-1"), session("api-2")],
        &[Target::Session { machine: "m".into(), session: "api-2".into() }],
        &Languages::default(),
    );
    j.type_text("api", &[Target::Session { machine: "m".into(), session: "api-2".into() }]);
    assert_eq!(ids(&j), ["api-2", "api-1"]);
}

#[test]
fn the_selection_moves_and_wraps_and_resets_when_the_query_changes() {
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.step(-1);
    assert_eq!(j.selected, Some(j.results.len() - 1));
    j.step(1);
    assert_eq!(j.selected, Some(0));
    j.step(3);
    j.type_text("s", &[]);
    assert_eq!(j.selected, Some(0));
    j.message = Some("refused".into());
    j.type_text("p", &[]);
    assert_eq!(j.message, None, "a new query forgets why the last pick didn't run");
}

#[test]
fn the_query_is_bounded_and_control_characters_are_dropped() {
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.type_text(&"x".repeat(500), &[]);
    assert_eq!(j.query.chars().count(), MAX_QUERY);
    assert_eq!(j.count, 0);
    j.type_text("y", &[]);
    assert_eq!(j.query.chars().count(), MAX_QUERY);
    let mut j = Jump::new(commands(), &[], &Languages::default());
    j.type_text("\x1b\r\tsp", &[]);
    assert_eq!(j.query, "sp");
}

#[test]
fn many_sessions_are_searched_within_the_bound_and_only_the_best_are_kept() {
    // No clock: each keystroke's work is counted. Ten
    // thousand names of about 310 characters, each searched by its first 200.
    let names: Vec<Item> = (0..MAX_CANDIDATES).map(|i| session(&format!("session-{i}-{}", "x".repeat(300)))).collect();
    let mut j = Jump::new(names, &[], &Languages::default());
    let within = |j: &Jump| {
        assert_eq!(j.work.scored, MAX_CANDIDATES, "each name scored once a keystroke ({:?})", j.query);
        assert!(j.work.most <= 3 * MAX_TITLE, "{} characters of one name ({:?})", j.work.most, j.query);
        // A name that doesn't match costs one walk of at most its first
        // 200 characters; only one that matches costs up to three.
        let bound = j.work.scored * MAX_TITLE + j.count * 2 * MAX_TITLE;
        assert!(j.work.chars <= bound, "{:?} over {bound} ({:?}, {} matched)", j.work, j.query, j.count);
        // Once something is typed, the first walk alone looks at every
        // one of each name's 200 (so the count isn't counting nothing).
        if !j.query.is_empty() {
            assert!(j.work.chars >= j.work.scored * MAX_TITLE, "{:?}", j.work);
        }
        assert!(j.results.len() <= SHOWN);
    };
    within(&j);
    assert_eq!(j.results.len(), SHOWN);
    for c in "session-9999".chars() {
        j.type_text(&c.to_string(), &[]);
        within(&j);
    }
    assert_eq!(ids(&j)[0].split('-').nth(1), Some("9999"), "{:?}", &ids(&j)[..3]);
    assert_eq!(j.count, 1, "only session-9999- has all of it in order");
    // The inputs are fixed, so the last keystroke's work is exact: 9,999
    // names that don't match, one walk of 200 each, and session-9999-,
    // which costs 200 to match, 13 to see it starts the name but isn't
    // all of it, and 12 to score what matched.
    assert_eq!((j.work.scored, j.work.chars, j.work.most), (MAX_CANDIDATES, 9_999 * 200 + 225, 225));
    // A long name that doesn't match: one walk of its first 200.
    let mut j = Jump::new(vec![session(&"x".repeat(300))], &[], &Languages::default());
    j.type_text("y", &[]);
    assert_eq!(j.count, 0);
    assert_eq!((j.work.scored, j.work.chars, j.work.most), (1, MAX_TITLE, MAX_TITLE));
    // The most one name can cost: the longest query matching the
    // longest name whole, three walks of its 200 characters exactly.
    let mut j = Jump::new(vec![session(&"a".repeat(MAX_TITLE))], &[], &Languages::default());
    j.type_text(&"a".repeat(MAX_QUERY), &[]);
    assert_eq!(ids(&j).len(), 1);
    assert_eq!((j.work.scored, j.work.most, j.work.chars), (1, 3 * MAX_TITLE, 3 * MAX_TITLE));
}

#[test]
fn the_selection_stays_on_the_same_thing_when_the_list_changes() {
    let mut j = Jump::new(vec![session("a"), session("b"), session("c")], &[], &Languages::default());
    j.step(1);
    assert_eq!(j.selected_item().unwrap().target.id(), "b");
    j.set_items(vec![session("new"), session("a"), session("b")], &[], &Languages::default());
    assert_eq!(j.selected_item().unwrap().target.id(), "b");
    assert_eq!(ids(&j), ["a", "b", "new"], "what was listed stays put; the new comes after");
    // With a query too: a better match that arrives goes after what's shown.
    let mut j = Jump::new(vec![session("api-2")], &[], &Languages::default());
    j.type_text("api", &[]);
    j.message = Some("refused".into());
    j.set_items(vec![session("api"), session("api-2")], &[], &Languages::default());
    assert_eq!(ids(&j), ["api-2", "api"]);
    assert_eq!(j.message, Some("refused".into()), "a list refresh keeps the message");
    j.set_items(vec![session("a")], &[], &Languages::default());
    assert_eq!(j.selected, Some(0));
}

fn snippet(handle: &str, name: &str, command: &str) -> Item {
    let (title, detail) = (Theirs::name(name).into(), Some(Theirs::typed(command).into()));
    Item {
        target: Target::Snippet { id: handle.into(), target_key: String::new() },
        title,
        detail,
        key: None,
        runs: None,
    }
}

#[test]
fn a_selected_snippet_that_changes_or_goes_leaves_nothing_selected() {
    let english = Languages::default();
    let listed = |command: &str| vec![snippet("a", "A", command), session("b")];
    let mut j = Jump::new(listed("ls"), &[], &english);
    let at = |j: &Jump| j.selected_item().map(|i| i.target.id());
    let first = (0..2).find(|i| j.result(*i).unwrap().target.id() == "a").unwrap();
    j.selected = Some(first);
    j.set_items(listed("ls"), &[], &english);
    assert_eq!((at(&j).as_deref(), j.selected_snippet()), (Some("a"), Some("ls")), "as it was");
    j.set_items(listed("rm -r build"), &[], &english);
    assert_eq!(at(&j), None, "Enter never runs what took its place");
    j.set_items(listed("rm -r build"), &[], &english);
    assert_eq!(at(&j), None, "nor after another read");
    j.step(1);
    assert!(at(&j).is_some(), "until the person moves");
    j.selected = Some(first);
    j.set_items(vec![session("b")], &[], &english);
    assert_eq!(at(&j), None, "gone");
}

#[test]
fn a_selected_snippet_that_comes_to_run_elsewhere_leaves_nothing_selected() {
    let english = Languages::default();
    let build = |new_tab| Targeting::new(Some("build".into()), SnippetTarget::Shell, new_tab);
    let listed = |runs: Option<Targeting>| {
        // The same words each time: what the file says is what counts.
        let runs = runs.map(|targeting| Runs { targeting, tag: Theirs::name("tag").into() });
        vec![Item { runs, ..snippet("a", "A", "ls") }]
    };
    let shell = Targeting::default().in_target(SnippetTarget::Shell);
    let ways = [None, Some(build(false)), Some(build(true)), Some(build(true).on(None)), Some(shell)];
    for (i, before) in ways.iter().enumerate() {
        for (j, after) in ways.iter().enumerate() {
            let mut jump = Jump::new(listed(before.clone()), &[], &english);
            assert_eq!(jump.selected_handle(), Some("a"));
            jump.set_items(listed(after.clone()), &[], &english);
            assert_eq!(jump.selected.is_some(), i == j, "{before:?} then {after:?}");
        }
    }
}

/// A language of the person's own with only "Split right" translated.
fn korean() -> Languages {
    let tag = Tag::parse("ko").unwrap();
    let pack = Arc::new(read("name = \"한국어\"\n[commands]\nsplit_right = \"오른쪽 분할\"\n").unwrap());
    Languages::choose(&tag.clone(), &[OwnPack { tag, pack }]).unwrap()
}

#[test]
fn a_translated_command_is_found_by_its_title_its_english_and_its_id() {
    for (typed, matched) in [("오른", vec![0, 1]), ("split r", vec![]), ("pane.split-r", vec![])] {
        let mut j = Jump::new(commands(), &[], &korean());
        j.type_text(typed, &[]);
        assert_eq!(ids(&j)[0], "pane.split-right", "{typed}");
        assert_eq!(j.selected_item().unwrap().title.text(), "오른쪽 분할");
        assert_eq!(j.results[0].matched, matched, "only its own title is lit: {typed}");
    }
    // One left in English is searched as ever, its id no part of it.
    let mut j = Jump::new(commands(), &[], &korean());
    j.type_text("pane.split-d", &[]);
    assert!(ids(&j).is_empty());
}
