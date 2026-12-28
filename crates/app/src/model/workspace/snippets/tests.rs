use super::super::super::commands::Command;
use super::super::super::layout::PaneId;
use super::super::super::pane::{InputError, driver_for_tests};
use super::super::super::snippets::{Change, Field, MAX_COMMAND, Snippet, Start};
use super::super::tests::{T, connected_one};
use super::super::{Effect, Section, Workspace};
use super::Plan;
use crate::language::{InEnglish as _, Said};
use yori_client::Program;

fn snippet(handle: &str, name: &str, command: &str) -> Snippet {
    Snippet { handle: handle.into(), name: name.into(), command: command.into(), targeting: Default::default() }
}

/// A workspace whose one pane shows a shell this device drives, with the
/// snippets "Test" and "Both" (two lines).
fn at_a_shell() -> (T, PaneId) {
    let (mut w, pane) = connected_one();
    w.snippets.list = vec![snippet("t", "Test", "cargo test"), snippet("b", "Both", "one\ntwo")];
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(driver_for_tests("me", true, None));
    w.take_effects();
    (w, pane)
}

fn run(w: &mut Workspace, id: &str) -> Result<(), Said> {
    w.run(Command::RunSnippet, &[id.to_string()])
}

/// What was sent to programs since last asked.
fn sent(w: &mut Workspace) -> Vec<(PaneId, Vec<u8>)> {
    let inputs = |e| if let Effect::Input { pane, bytes } = e { Some((pane, bytes.into_bytes())) } else { None };
    w.take_effects().into_iter().filter_map(inputs).collect()
}

fn type_in(w: &mut Workspace, text: &str) {
    w.change_draft(|d| d.type_text(text)).expect("a draft is open");
}

fn question(w: &Workspace) -> Option<String> {
    w.win().prompt.as_ref().map(|p| p.text.in_english())
}

#[test]
fn a_snippet_goes_as_one_input_with_enter_after_it() {
    let (mut w, pane) = at_a_shell();
    run(&mut w, "t").unwrap();
    assert_eq!(sent(&mut w), [(pane, b"cargo test\r".to_vec())]);
    w.panes.get_mut(&pane).unwrap().screen.feed(b"\x1b[?2004h");
    run(&mut w, "b").unwrap();
    let got = sent(&mut w);
    assert_eq!(got.len(), 1, "never in pieces");
    assert!(got[0].1.starts_with(b"\x1b[200~one") && got[0].1.ends_with(b"two\x1b[201~\r"), "{:?}", got[0].1);
}

#[test]
fn the_longest_command_still_goes_as_one_input() {
    let (mut w, pane) = at_a_shell();
    w.snippets.list = vec![snippet("l", "Long", &"x".repeat(MAX_COMMAND))];
    w.panes.get_mut(&pane).unwrap().screen.feed(b"\x1b[?2004h");
    run(&mut w, "l").unwrap();
    let got = sent(&mut w);
    assert_eq!(got.len(), 1);
    assert!(got[0].1.len() <= super::super::paste::PASTE_PIECE, "{} bytes", got[0].1.len());
}

#[test]
fn what_would_run_in_parts_is_refused_and_sends_nothing() {
    let (mut w, _) = at_a_shell();
    assert!(run(&mut w, "b").unwrap_err().in_english().contains("several lines"));
    w.snippets.list = vec![snippet("t", "Tab", "a\tb")];
    assert!(run(&mut w, "t").unwrap_err().in_english().contains("a tab"));
    assert_eq!(sent(&mut w), []);
}

#[test]
fn a_snippet_that_cant_run_says_why_and_sends_nothing() {
    let (mut w, pane) = at_a_shell();
    assert!(w.run(Command::RunSnippet, &[]).unwrap_err().in_english().contains("snippet.run"));
    assert!(run(&mut w, "gone").unwrap_err().in_english().contains("no snippet `gone`"));
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(driver_for_tests("kai", false, None));
    assert!(run(&mut w, "t").unwrap_err().in_english().contains("kai"));
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(driver_for_tests("me", true, None));
    w.panes.get_mut(&pane).unwrap().machine_note = Some("build isn't answering".into());
    assert_eq!(run(&mut w, "t").unwrap_err().in_english(), "build isn't answering");
    w.panes.get_mut(&pane).unwrap().machine_note = None;
    w.open_settings();
    assert!(run(&mut w, "t").unwrap_err().in_english().contains("no terminal"));
    w.focus(pane);
    w.on_pane_event(pane, yori_client::Event::Exited(Some(0)));
    assert!(run(&mut w, "t").unwrap_err().in_english().contains("exited"));
    assert_eq!(sent(&mut w), []);
}

#[test]
fn a_snippet_waits_for_no_paste_being_sent() {
    let (mut w, pane) = at_a_shell();
    w.paste_to(pane, vec![b'x'; 40 * super::super::paste::PASTE_PIECE]);
    assert!(w.is_pasting());
    sent(&mut w);
    assert!(run(&mut w, "t").unwrap_err().in_english().contains("still being sent"));
    assert_eq!(sent(&mut w), []);
}

#[test]
fn a_program_that_isnt_a_shell_is_named() {
    let (mut w, pane) = at_a_shell();
    let mut in_program = |name: Option<&str>| {
        w.panes.get_mut(&pane).unwrap().program = name.map(|name| Program { name: name.into(), script: None });
        match w.snippet_plan(&w.snippets.list[0]).unwrap() {
            Plan::Here { pane: here, program } if here == pane => program,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(in_program(Some("zsh")), None);
    assert_eq!(in_program(Some("vim")).as_deref(), Some("Vim"), "as the catalog calls it");
    assert_eq!(in_program(Some("psql-ish")).as_deref(), Some("psql-ish"));
    assert_eq!(in_program(None), None, "not known: nothing is claimed");
}

/// The form open on `pane`'s selection, "echo hi", named "Hi".
fn from_a_selection() -> (T, PaneId) {
    let (mut w, pane) = at_a_shell();
    w.panes.get_mut(&pane).unwrap().screen.feed(b"echo hi");
    w.run(Command::SelectAll, &[]).unwrap();
    w.run(Command::CreateSnippet, &[]).unwrap();
    type_in(&mut w, "Hi");
    (w, pane)
}

#[test]
fn a_selection_becomes_a_draft_and_saving_it_goes_back_to_its_pane() {
    let (mut w, pane) = from_a_selection();
    assert!(w.snippet_form_shown());
    let draft = w.snippets.draft.as_ref().unwrap();
    assert_eq!((draft.field(), draft.pane()), (Some(Field::Name), Some(pane)));
    w.save_draft(false);
    let Some(Change::Add(text)) = w.snippets.take_change() else { panic!("nothing to write") };
    assert_eq!((text.name(), text.command()), ("Hi", "echo hi"));
    assert!(w.snippets.draft.is_some(), "kept until it is written");
    w.on_snippets_changed(Ok(()));
    assert!(w.snippets.draft.is_none());
    assert_eq!(w.layout.stored_focus(), Some(pane));
    assert_eq!(w.snippets.said, Some(Ok(())));
}

#[test]
fn a_key_while_it_is_written_changes_nothing_and_keeps_the_focus_in_settings() {
    let (mut w, pane) = from_a_selection();
    w.save_draft(false);
    assert_eq!(w.change_draft(|d| d.type_text("!")), None);
    w.on_snippets_changed(Ok(()));
    assert_ne!(w.layout.stored_focus(), Some(pane));
    assert!(w.snippets_shown());
}

#[test]
fn a_draft_that_couldnt_be_written_stays_and_says_why() {
    let (mut w, _) = from_a_selection();
    w.save_draft(false);
    w.on_snippets_changed(Err("no room left".into()));
    let draft = w.snippets.draft.as_ref().unwrap();
    assert_eq!(draft.error.as_ref().in_english().as_deref(), Some("no room left"));
    assert_eq!(w.snippets.said, Some(Err("no room left".into())));
    type_in(&mut w, "!");
    assert_eq!(w.snippets.draft.as_ref().unwrap().error, None, "changed since");
}

#[test]
fn saving_waits_for_a_paste_or_a_composition_and_an_empty_one_is_refused() {
    let (mut w, _) = from_a_selection();
    let refused = |w: &mut Workspace, reading: bool| {
        w.save_draft(reading);
        assert!(w.snippets.take_change().is_none());
        w.snippets.draft.as_ref().unwrap().error.as_ref().expect("why").in_english()
    };
    assert!(refused(&mut w, true).contains("paste"));
    w.change_draft(|d| d.focused().unwrap().marked = Some("に".into()));
    assert!(refused(&mut w, false).contains("input method"));
    w.cancel_draft();
    w.answer(true);
    w.start_draft(Start::Empty);
    refused(&mut w, false);
}

#[test]
fn nothing_selected_makes_no_snippet_and_neither_does_what_a_program_copied() {
    let (mut w, pane) = at_a_shell();
    w.panes.get_mut(&pane).unwrap().echo_copy = Some("copied by itself".into());
    assert!(w.run(Command::CreateSnippet, &[]).unwrap_err().in_english().contains("select"));
    assert!(w.snippets.draft.is_none());
}

#[test]
fn a_changed_draft_is_asked_about_before_anything_takes_its_place() {
    let (mut w, _) = from_a_selection();
    w.start_draft(Start::Empty);
    assert!(question(&w).unwrap().contains("Discard the new snippet"));
    w.answer(false);
    assert_eq!(w.snippets.draft.as_ref().unwrap().input(Field::Name).editor.text(), "Hi");
    w.show_section(Section::General);
    assert_eq!(w.settings_section, Section::Snippets, "not before the answer");
    w.answer(true);
    assert_eq!(w.settings_section, Section::General);
    assert!(w.snippets.draft.is_none());
}

#[test]
fn an_unchanged_draft_goes_without_a_question() {
    let (mut w, _) = at_a_shell();
    let first = w.snippets.list[0].clone();
    w.start_draft(Start::Snippet(first));
    w.start_draft(Start::Empty);
    assert_eq!(question(&w), None);
    assert!(w.snippets.draft.as_ref().unwrap().editing().is_none());
    assert!(w.may_quit());
}

#[test]
fn a_quit_waits_for_the_answer_or_the_write() {
    let (mut w, _) = from_a_selection();
    assert!(!w.may_quit());
    assert_eq!(w.take_quit(), None, "asked, not answered");
    w.answer(false);
    assert_eq!(w.take_quit(), Some(false));
    w.save_draft(false);
    assert!(!w.may_quit());
    assert_eq!(question(&w), None, "waited for, not asked about");
    assert_eq!(w.take_quit(), None);
    w.on_snippets_changed(Ok(()));
    assert_eq!(w.take_quit(), Some(true));
}

#[test]
fn a_quit_is_dropped_when_the_write_it_waited_for_fails() {
    let (mut w, _) = from_a_selection();
    w.save_draft(false);
    assert!(!w.may_quit());
    w.on_snippets_changed(Err("no room left".into()));
    assert_eq!(w.take_quit(), Some(false));
    assert!(w.snippet_form_shown());
}

#[test]
fn a_quit_waiting_on_a_write_is_dropped_if_another_action_replaces_it() {
    let (mut w, _) = from_a_selection();
    w.save_draft(false);
    assert!(!w.may_quit());
    w.show_section(Section::General);
    assert_eq!(w.take_quit(), Some(false));
    w.on_snippets_changed(Ok(()));
    assert_eq!(w.settings_section, Section::General);
    assert_eq!(w.take_quit(), None);
}

#[test]
fn running_a_snippet_clears_a_passing_pane_error() {
    let (mut w, pane) = at_a_shell();
    let p = w.panes.get_mut(&pane).unwrap();
    p.error = Some(InputError::Said("input refused".into()));
    p.error_passes = true;
    run(&mut w, "t").unwrap();
    assert_eq!(w.panes[&pane].error, None);
    assert!(!w.panes[&pane].error_passes);
}

#[test]
fn delete_asks_and_its_row_stays_until_the_file_is_written() {
    let (mut w, _) = at_a_shell();
    w.ask_to_delete_snippet("t");
    assert!(question(&w).unwrap().contains("`Test`"));
    w.answer(false);
    assert!(w.snippets.take_change().is_none());
    w.ask_to_delete_snippet("t");
    w.answer(true);
    assert_eq!(w.snippets.take_change(), Some(Change::Delete(snippet("t", "Test", "cargo test"))));
    assert_eq!(w.snippets.list.len(), 2);
    w.on_snippets_changed(Err("no room left".into()));
    assert_eq!(w.snippets.said, Some(Err("no room left".into())));
}

#[test]
fn the_arrows_move_over_new_snippet_and_the_rows_and_enter_opens_one() {
    let (mut w, _) = at_a_shell();
    let mut to = |step| {
        w.step_snippet_row(step);
        w.snippets.row.clone()
    };
    assert_eq!(to(1).as_deref(), Some("t"));
    assert_eq!(to(1).as_deref(), Some("b"));
    assert_eq!(to(1).as_deref(), Some("b"), "held at the end");
    assert_eq!(to(-1).as_deref(), Some("t"));
    w.open_snippet_row();
    assert_eq!(w.snippets.draft.as_ref().unwrap().editing().unwrap().name, "Test");
}
