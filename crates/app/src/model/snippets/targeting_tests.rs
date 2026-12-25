//! Tests of where a snippet runs: read from its file, changed in it, and
//! chosen in a draft.

use super::*;
use crate::model::Problem;

const AT_WORK: &str = "[[snippet]] # mine\nid = \"w\"\nname = \"Work\"\ncommand = \"make\"\n\
                       machine = \"build\" # the big one\ntarget = \"claude-code\"\nnew_tab = true\nother = 1\n";

fn read(text: &str) -> Vec<Snippet> {
    parse(text).unwrap().snippets
}

fn entry(more: &str) -> String {
    format!("[[snippet]]\nname = \"n\"\ncommand = \"c\"\n{more}")
}

fn on(machine: Option<&str>, target: SnippetTarget, new_tab: bool) -> Targeting {
    Targeting::new(machine.map(str::to_string), target, new_tab)
}

fn agent(id: &str) -> SnippetTarget {
    SnippetTarget::Agent(id.to_string())
}

/// `file` with its one snippet run as `to` says instead.
fn edited(file: &str, to: Targeting) -> String {
    let from = read(file).remove(0);
    let text = Text::new(&from.name, &from.command).unwrap().running(to.clone());
    let new = apply(file, &Change::Edit { from, to: text }, "fresh").unwrap();
    assert_eq!(read(&new)[0].targeting, to, "{new}");
    new
}

#[test]
fn where_it_runs_is_read_and_left_out_it_is_the_focused_pane() {
    assert_eq!(read(AT_WORK)[0].targeting, on(Some("build"), agent("claude-code"), true));
    let plain = read(&entry("")).remove(0).targeting;
    assert!(plain.is_default() && plain == Targeting::default());
    assert!(read(&entry("new_tab = false\n"))[0].targeting.is_default());
    let shell = read(&entry("new_tab = true\n")).remove(0).targeting;
    assert_eq!((shell.target(), shell.new_tab()), (&SnippetTarget::Shell, true), "a new tab is a shell's");
}

#[test]
fn a_value_that_cant_be_used_costs_the_snippet_rather_than_run_it_elsewhere() {
    for bad in [
        "machine = 123",
        "machine = \"\"",
        "machine = \"  \"",
        "machine = \"a\\u202eb\"",
        "machine = [\"a\"]",
        "target = \"\"",
        "target = true",
        "new_tab = \"yes\"",
        "new_tab = 1",
    ] {
        let file = format!("{}{}", entry(&format!("{bad}\n")), entry("").replace("\"n\"", "\"kept\""));
        let parsed = parse(&file).unwrap();
        assert_eq!(parsed.snippets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["kept"], "{bad}");
        let [Problem { line, message }] = parsed.problems.as_slice() else { panic!("{bad}: {:?}", parsed.problems) };
        assert_eq!(*line, Some(4), "{bad}");
        let key = bad.split(' ').next().unwrap();
        assert!(message.in_english().contains(&format!("`{key}`")), "{bad}: {}", message.in_english());
    }
}

#[test]
fn an_agent_or_a_machine_there_is_none_of_is_kept() {
    let kept = read(&entry("machine = \"gone\"\ntarget = \"no-such-agent\"\n")).remove(0).targeting;
    assert_eq!(kept, on(Some("gone"), agent("no-such-agent"), false));
}

#[test]
fn entries_without_an_id_that_differ_only_in_where_they_run_are_told_apart() {
    let handles: Vec<String> =
        ["", "machine = \"a\"\n", "machine = \"b\"\n", "target = \"shell\"\n", "new_tab = true\n"]
            .iter()
            .map(|more| read(&entry(more)).remove(0).handle)
            .collect();
    for (i, handle) in handles.iter().enumerate() {
        assert!(!handles[..i].contains(handle), "{handles:?}");
    }
    assert_eq!(handles[0], read(&entry("new_tab = false\n"))[0].handle, "said or not, the default is one");
    // As versions before `machine`, `target` and `new_tab` made it.
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let mut before = DefaultHasher::new();
    ("n", "c").hash(&mut before);
    assert_eq!(handles[0], format!("~{:016x}", before.finish()));
}

#[test]
fn what_is_added_goes_under_the_header_with_the_id_where_it_has_none() {
    let new = edited(&entry(""), on(Some("9e3779b97f4a7c15"), SnippetTarget::Shell, true));
    let lines = "id = \"fresh\"\nmachine = \"9e3779b97f4a7c15\"\ntarget = \"shell\"\nnew_tab = true\n";
    assert_eq!(new, format!("[[snippet]]\n{lines}name = \"n\"\ncommand = \"c\"\n"));
    let with_id = entry("").replace("[[snippet]]\n", "[[snippet]] # first\r\nid = \"a\"\r\n");
    let new = edited(&with_id, on(None, SnippetTarget::Shell, false));
    assert!(new.starts_with("[[snippet]] # first\r\ntarget = \"shell\"\r\nid = \"a\"\r\n"), "{new:?}");
}

#[test]
fn what_is_cleared_takes_its_line_and_its_comment_and_the_rest_stays() {
    let new = edited(AT_WORK, on(None, agent("claude-code"), true));
    assert_eq!(new, AT_WORK.replace("machine = \"build\" # the big one\n", ""));
    let new = edited(AT_WORK, Targeting::default());
    assert_eq!(new, "[[snippet]] # mine\nid = \"w\"\nname = \"Work\"\ncommand = \"make\"\nother = 1\n");
    let last = entry("target = \"shell\"");
    assert_eq!(edited(&last, Targeting::default()).matches("target").count(), 0, "the last line, with no end");
}

#[test]
fn what_is_changed_is_changed_in_place() {
    let new = edited(AT_WORK, on(Some("4f2c91d077aba91e"), SnippetTarget::Shell, true));
    let expected = AT_WORK.replace("\"build\"", "\"4f2c91d077aba91e\"").replace("\"claude-code\"", "\"shell\"");
    assert_eq!(new, expected);
    let renamed = Text::new("Job", "make").unwrap().running(read(AT_WORK)[0].targeting.clone());
    let new = apply(AT_WORK, &Change::Edit { from: read(AT_WORK).remove(0), to: renamed }, "x").unwrap();
    assert_eq!(new, AT_WORK.replace("\"Work\"", "\"Job\""), "a machine by its name stays one");
}

#[test]
fn a_new_tab_that_names_no_target_can_be_told_to_run_in_a_shell_there_is() {
    let new = edited(&entry("new_tab = true\n"), on(None, SnippetTarget::Shell, false));
    assert!(new.contains("target = \"shell\"") && !new.contains("new_tab"), "{new}");
}

#[test]
fn a_new_snippet_says_only_what_isnt_the_default() {
    let add = |targeting: Targeting| {
        apply("", &Change::Add(Text::new("n", "c").unwrap().running(targeting)), "fresh").unwrap()
    };
    assert_eq!(add(Targeting::default()), "[[snippet]]\nid = \"fresh\"\nname = \"n\"\ncommand = \"c\"\n");
    let new = add(on(Some("say \"hi\""), agent("codex"), true));
    assert_eq!(read(&new)[0].targeting, on(Some("say \"hi\""), agent("codex"), true));
}

#[test]
fn a_snippet_that_came_to_run_elsewhere_isnt_edited_or_deleted_unseen() {
    let seen = read(AT_WORK).remove(0);
    let moved = AT_WORK.replace("\"build\"", "\"laptop\"");
    let to = Text::new("Work", "make").unwrap();
    for change in [Change::Edit { from: seen.clone(), to }, Change::Delete(seen)] {
        let why = apply(&moved, &change, "x").unwrap_err().in_english();
        assert!(why.contains("changed"), "{why}");
    }
}

#[test]
fn a_draft_is_changed_by_where_it_runs_and_not_once_put_back() {
    let snippet = read(AT_WORK).remove(0);
    let mut draft = Draft::new(1, Start::Snippet(snippet.clone()));
    assert_eq!(draft.text().unwrap().targeting(), &snippet.targeting);
    assert!(!draft.is_changed());
    for other in [
        on(None, agent("claude-code"), true),
        on(Some("build"), SnippetTarget::Shell, true),
        on(Some("build"), agent("claude-code"), false),
    ] {
        draft.run_where(other);
        assert!(draft.is_changed());
        draft.run_where(snippet.targeting.clone());
        assert!(!draft.is_changed());
    }
}

#[test]
fn the_keys_go_round_the_controls_shown_and_text_is_typed_only_in_a_field() {
    let mut draft = Draft::new(1, Start::Empty);
    let round = |draft: &mut Draft, back: bool| {
        let mut seen = vec![draft.control().as_str()];
        while let Some(next) = draft.beside(back) {
            draft.focus(next);
            seen.push(next.as_str());
        }
        seen
    };
    assert_eq!(round(&mut draft, false), ["name", "machine", "target", "command"], "no switch for the focused pane");
    draft.run_where(draft.targeting().clone().in_target(SnippetTarget::Shell));
    assert_eq!(round(&mut draft, true), ["command", "new_tab", "target", "machine", "name"]);
    draft.focus(Control::NewTab);
    assert!(draft.field().is_none() && draft.focused().is_none());
    draft.type_text("nowhere");
    assert!(draft.input(Field::Name).editor.text().is_empty() && draft.input(Field::Command).editor.text().is_empty());
    draft.run_where(Targeting::default());
    assert_eq!(draft.control(), Control::Target, "the switch has gone");
}

#[test]
fn the_focused_pane_is_never_a_new_tab() {
    let shell = on(None, SnippetTarget::Shell, true);
    assert!(shell.clone().in_target(SnippetTarget::Focused).is_default());
    assert!(shell.in_target(agent("codex")).new_tab());
}
