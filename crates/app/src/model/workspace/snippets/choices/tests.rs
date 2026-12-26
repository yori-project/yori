use super::super::super::super::snippets::{Control, Draft, Start, Targeting};
use super::super::super::tests::{T, connected_one, dialed, kai_gives};
use super::super::super::{DropdownRow, Section};
use super::*;
use crate::model::catalog::Catalog;
use yori_client::Gives;

const MACHINE: DropdownRow = DropdownRow::Snippet(SnippetDropdown::Machine);
const TARGET: DropdownRow = DropdownRow::Snippet(SnippetDropdown::Target);

/// The form open on nothing, this home dialing two machines called "build"
/// and one that shares a session.
fn form() -> T {
    let (mut w, _) = connected_one();
    w.catalog = Catalog::shipped();
    w.on_machines(vec![
        dialed("build", 3, Gives::Owner),
        dialed("nas", 5, Gives::Owner),
        dialed("kai", 4, kai_gives()),
    ]);
    w.start_draft(Start::Empty);
    w
}

fn names(w: &T, row: DropdownRow) -> Vec<String> {
    w.dropdown_choices(row).iter().map(|(_, name)| name.in_english()).collect()
}

fn targeting(w: &T) -> Targeting {
    w.snippets.draft.as_ref().unwrap().targeting().clone()
}

/// `named` picked in `row`'s list, opened for it.
fn pick(w: &mut T, row: SnippetDropdown, named: &str) {
    let of = DropdownRow::Snippet(row);
    let at = names(w, of).iter().position(|name| name == named).unwrap_or_else(|| panic!("no {named}"));
    w.toggle_dropdown(of);
    let (picked, value) = w.dropdown_pick(Some(at)).unwrap();
    assert_eq!(picked, of);
    w.choose_for_snippet(row, &value);
}

#[test]
fn the_lists_offer_this_homes_machines_and_what_can_run_there() {
    let mut w = form();
    assert_eq!(names(&w, MACHINE), ["Current machine", "box", "build", "nas"], "never one only shared");
    let targets = names(&w, TARGET);
    assert_eq!(targets[..2], ["Focused pane", "Shell"]);
    assert_eq!(targets.len(), 2 + w.catalog.agents().count(), "every agent, with no machine chosen");
    pick(&mut w, SnippetDropdown::Machine, "build");
    let build = w.machines.pinned("build").unwrap().id.clone();
    assert_eq!(targeting(&w).machine(), Some(build.as_str()), "kept by its id");
    assert_eq!(names(&w, TARGET).len(), targets.len(), "what build has isn't known");
    w.installs.reached(&build);
    let paths = [("codex".to_string(), "/b/codex".to_string())].into_iter().collect();
    w.on_looked(&build, Ok(Installed { shell: None, paths }));
    assert_eq!(names(&w, TARGET), ["Focused pane", "Shell", "Codex"]);
}

#[test]
fn a_choice_is_shown_by_its_name_and_the_first_clears_it() {
    let mut w = form();
    pick(&mut w, SnippetDropdown::Machine, "nas");
    pick(&mut w, SnippetDropdown::Target, "Shell");
    w.change_draft(|d| d.run_where(d.targeting().clone().in_new_tab(true)));
    assert_eq!(
        (w.dropdown_shows(MACHINE).in_english(), w.dropdown_shows(TARGET).in_english()),
        ("nas".into(), "Shell".into())
    );
    assert_eq!(w.snippet_tag(&targeting(&w)).unwrap().in_english(), "Shell · nas · new tab");
    pick(&mut w, SnippetDropdown::Machine, "Current machine");
    pick(&mut w, SnippetDropdown::Target, "Focused pane");
    assert!(targeting(&w).is_default(), "and no new tab, which the focused pane never is");
    assert!(w.snippet_tag(&targeting(&w)).is_none());
}

#[test]
fn a_machine_written_by_its_name_is_shown_as_the_one_it_is_and_stays_written_so() {
    let mut w = form();
    let by_name = Targeting::default().on(Some("build".into()));
    w.change_draft(|d| d.run_where(by_name.clone()));
    assert_eq!(names(&w, MACHINE).len(), 4, "not listed twice");
    pick(&mut w, SnippetDropdown::Machine, "build");
    assert_eq!(targeting(&w), by_name);
}

#[test]
fn what_there_is_none_of_stays_chosen_and_is_doubted_and_two_of_a_name_are_told_apart() {
    let mut w = form();
    let gone = Targeting::default().on(Some("gone".into())).in_target(SnippetTarget::Agent("no-such".into()));
    w.change_draft(|d| d.run_where(gone.clone()));
    assert_eq!(names(&w, MACHINE).last().unwrap(), "gone");
    assert_eq!(names(&w, TARGET).last().unwrap(), "no-such");
    assert_eq!(w.machine_in_doubt(&gone).unwrap().in_english(), "no machine is called `gone`");
    assert_eq!(w.agent_in_doubt(&gone).unwrap().in_english(), "no agent called `no-such` in the catalog");
    w.machines.listed = false;
    assert!(w.machine_in_doubt(&gone).is_none(), "it may still come");
    w.on_machines(vec![dialed("build", 3, Gives::Owner), dialed("build", 5, Gives::Owner)]);
    let ids = [3, 5].map(|n| format!("build ({})", format!("{n:02x}").repeat(4)));
    assert_eq!(names(&w, MACHINE)[2..4], ids);
}

#[test]
fn an_agent_not_on_the_machine_stays_offered_while_it_is_chosen() {
    let mut w = form();
    let build = w.machines.pinned("build").unwrap().id.clone();
    w.installs.reached(&build);
    w.on_looked(&build, Ok(Installed::default()));
    let there = Targeting::default().on(Some(build.as_str().into())).in_target(SnippetTarget::Agent("codex".into()));
    w.change_draft(|d| d.run_where(there.clone()));
    assert_eq!(names(&w, TARGET), ["Focused pane", "Shell", "Codex"]);
    assert_eq!(w.agent_missing_there(&there).unwrap().in_english(), "Codex isn't installed on build");
    assert!(w.agent_in_doubt(&there).is_none() && w.machine_in_doubt(&there).is_none());
}

#[test]
fn this_machine_cant_be_chosen_before_its_key_is_known() {
    let mut w = form();
    w.machines.set_local(MachineId::new("local"), "box".into());
    pick(&mut w, SnippetDropdown::Machine, "box");
    assert!(targeting(&w).is_default());
    let why = w.snippets.draft.as_ref().unwrap().error.as_ref().unwrap().in_english();
    assert!(why.contains("key isn't known yet"), "{why}");
}

#[test]
fn a_list_closes_when_what_it_offers_changes_or_its_form_goes() {
    let mut w = form();
    let open = |w: &T| w.win().dropdown.is_some();
    w.toggle_dropdown(MACHINE);
    w.close_hidden_dropdowns();
    assert!(open(&w), "nothing changed");
    assert!(w.typing_held_off(), "text typed goes nowhere under it");
    w.on_machines(vec![dialed("nas", 5, Gives::Owner)]);
    assert_eq!(w.dropdown_pick(Some(2)), None, "never the machine that took its row");
    w.toggle_dropdown(MACHINE);
    w.on_machines(vec![dialed("build", 3, Gives::Owner)]);
    w.close_hidden_dropdowns();
    assert!(!open(&w));
    w.toggle_dropdown(TARGET);
    w.cancel_draft();
    w.close_hidden_dropdowns();
    assert!(!open(&w), "its form has gone");
    w.toggle_dropdown(DropdownRow::Voice);
    w.show_section(Section::General);
    w.close_hidden_dropdowns();
    assert!(open(&w), "a setting's stays, as ever");
}

#[test]
fn a_pick_while_the_draft_is_being_saved_changes_nothing() {
    let mut w = form();
    w.change_draft(|d: &mut Draft| {
        d.type_text("n");
        d.focus(Control::Field(crate::model::snippets::Field::Command));
        d.type_text("c");
    });
    w.save_draft(false);
    assert!(w.snippets.is_writing());
    w.choose_for_snippet(SnippetDropdown::Target, SHELL);
    assert!(targeting(&w).is_default());
}
