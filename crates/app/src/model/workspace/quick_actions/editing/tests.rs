//! Edits of the quick actions as Settings makes them: each written at once,
//! in order, undone and done again, and what the panel shows meanwhile.

use crate::model::layout::Rect;
use crate::model::quick_actions::{
    Landing, Lifted, Placed, QuickActions, RowAt, Slot, Surface, Surfaces, Tint, Way, apply, parse,
};
use crate::model::workspace::quick_actions::tests::workspace_with;
use crate::model::workspace::quick_actions::{KeysIn, MenuOf, Note, QuickOp, QuickPanel, RowCommand};
use crate::model::workspace::{Section, Workspace};

const BAR: Surface = Surface::TopBar;
const TEXT: &str = "\
[[action]]
id = \"g\"
label = \"Tools\"
kind = \"group\"
items = [\"panel:changes\", \"agent:crush\"]

[[action]]
label = \"By hand\"
kind = \"panel\"
panel = \"history\"

[surfaces]
top_bar = [\"g\", \"agent:codex\", \"panel:worktrees\"]
pane_bar = [\"g\"]
";

/// Settings → Quick actions on the top bar, over a file it writes.
struct Page {
    w: Workspace,
    text: String,
}

impl Page {
    fn of(text: &str) -> Page {
        let mut w = workspace_with(text);
        w.open_quick_actions_settings(BAR);
        assert!(w.settings_section == Section::QuickActions);
        Page { w, text: text.into() }
    }

    /// The config folder's thread writes the edit handed to it, if any.
    fn write_one(&mut self) -> bool {
        let Some(change) = self.w.quick_actions.take_change() else { return false };
        let result = apply(&self.text, &change);
        if let Ok(new) = &result {
            self.text.clone_from(new);
        }
        self.load();
        self.w.on_quick_actions_changed(result.map(drop));
        true
    }

    fn load(&mut self) {
        let parsed = parse(&self.text, &Surfaces::default()).unwrap();
        let file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
        self.w.quick_actions_loaded(file, Vec::new());
    }

    /// `op`, written with whatever waited.
    fn does(&mut self, op: QuickOp) {
        self.w.quick_action_op(op);
        self.settle();
    }

    fn settle(&mut self) {
        while self.write_one() {}
    }

    /// The rows in short, a group's after it.
    fn rows(&self) -> String {
        let words = self.w.quick_rows().into_iter().map(|r| {
            let name = self.w.quick_item(&self.w.quick_actions.file, &r.placed).name;
            if r.parent.is_some() { format!("({name})") } else { name }
        });
        words.collect::<Vec<_>>().join(" ")
    }

    fn select(&mut self, row: RowAt) {
        self.w.show_quick_panel(QuickPanel::Row(row));
        assert!(self.w.quick_actions.draft.is_some());
    }

    fn said(&self) -> &str {
        match &self.w.quick_actions.said {
            Some(Note::Done(words) | Note::Refused(words)) => words,
            None => "",
        }
    }
}

fn codex() -> Placed {
    Placed::Agent("codex".into())
}

fn land(row: RowAt, parent: Option<&str>, index: usize) -> QuickOp {
    let landing = Landing::At(Slot { parent: parent.map(Into::into), index });
    QuickOp::Land { surface: BAR, lifted: Lifted::Row(row), landing }
}

#[test]
fn edits_made_while_one_is_written_wait_and_none_undoes_another() {
    let mut page = Page::of(TEXT);
    page.w.quick_action_op(QuickOp::Step(BAR, RowAt::top(codex()), Way::Down));
    page.w.quick_action_op(QuickOp::Step(BAR, RowAt::top(Placed::Action("g".into())), Way::Down));
    assert_eq!(page.w.quick_actions.pending_ops.len(), 1);
    assert!(page.write_one());
    assert_eq!(page.rows(), "Tools (Changes) (Crush) Worktrees Codex");
    assert!(page.write_one(), "worked out against what the first made");
    assert_eq!(page.rows(), "Worktrees Tools (Changes) (Crush) Codex");
}

#[test]
fn every_edit_is_undone_and_done_again_in_order() {
    let mut page = Page::of(TEXT);
    page.does(land(RowAt::top(codex()), Some("g"), 1));
    let after_one = page.rows();
    assert_eq!(after_one, "Tools (Changes) (Codex) (Crush) Worktrees");
    page.does(QuickOp::Ungroup(BAR, "g".into()));
    assert_eq!(page.rows(), "Changes Codex Crush Worktrees");
    page.does(QuickOp::Undo);
    assert_eq!(page.rows(), after_one);
    page.does(QuickOp::Undo);
    assert_eq!(page.text, TEXT, "the file is as it was");
    page.does(QuickOp::Undo);
    assert_eq!(page.said(), "Nothing to undo");
    page.does(QuickOp::Redo);
    assert_eq!(page.rows(), after_one);
    // A new edit is after what was undone, so that can't be done again.
    page.does(QuickOp::Reset(BAR));
    assert!(!page.w.quick_actions.can_redo());
    page.does(QuickOp::Undo);
    assert_eq!(page.rows(), after_one);
}

#[test]
fn an_edit_that_cant_be_written_is_said_and_whats_after_it_is_dropped() {
    let mut page = Page::of(TEXT);
    page.w.quick_action_op(QuickOp::Step(BAR, RowAt::top(codex()), Way::Down));
    page.w.quick_action_op(QuickOp::Reset(Surface::PaneBar));
    page.w.quick_actions.take_change().unwrap();
    page.w.on_quick_actions_changed(Err("the disk is full".into()));
    assert_eq!(page.said(), "the disk is full");
    assert!(!page.w.quick_actions.is_writing() && !page.w.quick_actions.can_undo());
    assert_eq!(page.w.quick_actions.status().as_deref(), Some("couldn't save: the disk is full"));
}

#[test]
fn two_let_go_together_are_a_group_with_its_name_ready_to_type() {
    let mut page = Page::of(TEXT);
    let landing = Landing::Onto(codex());
    let lifted = Lifted::Row(RowAt::top(Placed::parse("panel:worktrees").unwrap()));
    page.does(QuickOp::Land { surface: BAR, lifted, landing });
    assert_eq!(page.rows(), "Tools (Changes) (Crush) New group (Codex) (Worktrees)");
    assert_eq!(page.w.quick_actions.keys, KeysIn::Name);
    page.w.type_quick_action_name(|input| input.editor.insert_text("Mi"));
    page.w.type_quick_action_name(|input| input.editor.insert_text("ne"));
    page.settle();
    assert_eq!(page.rows(), "Tools (Changes) (Crush) Mine (Codex) (Worktrees)");
    // The typing is one step, the group another.
    page.does(QuickOp::Undo);
    assert!(page.rows().contains("New group"), "{}", page.rows());
    page.does(QuickOp::Undo);
    assert_eq!(page.text, TEXT);
}

#[test]
fn clearing_a_groups_name_leaves_it_empty_while_other_actions_keep_their_own_name() {
    let mut page = Page::of(TEXT);
    page.select(RowAt::top(Placed::Action("g".into())));
    page.w.type_quick_action_name(|input| {
        input.editor.select_all();
        input.editor.insert_text("  ");
    });
    page.settle();
    assert_eq!(page.rows(), " (Changes) (Crush) Codex Worktrees");
}

#[test]
fn deleting_an_action_in_a_hand_written_group_is_undone_too() {
    let hand = "[[action]]\nid = \"h\"\nlabel = \"H\"\nkind = \"panel\"\npanel = \"history\"\n\n\
                [[action]]\nlabel = \"Loose\"\nkind = \"group\"\nitems = [\"h\", \"agent:crush\"]\n";
    let mut page = Page::of(hand);
    let action = page.w.quick_actions.file.actions[0].clone();
    page.does(QuickOp::Delete(action));
    assert_eq!((page.said(), page.w.quick_actions.file.actions.len()), ("Deleted H", 1));
    page.does(QuickOp::Undo);
    let file = &page.w.quick_actions.file;
    assert_eq!((page.said(), file.actions.len()), ("Undone", 2));
    let group = file.actions.iter().find(|a| a.definition.does.is_group()).unwrap();
    assert_eq!(group.definition.does.items().len(), 2);
}

#[test]
fn a_shared_groups_edit_is_there_on_every_surface() {
    let mut page = Page::of(TEXT);
    page.select(RowAt::top(Placed::Action("g".into())));
    page.w.change_quick_action_draft(|d| d.does.set_tint(Tint::Purple));
    page.settle();
    page.does(QuickOp::MoveOut(BAR, RowAt::child("g", Placed::Agent("crush".into()))));
    assert_eq!(page.rows(), "Tools (Changes) Crush Codex Worktrees");
    let file = &page.w.quick_actions.file;
    assert_eq!(file.items(Surface::PaneBar, None), [Placed::Action("g".into())]);
    assert_eq!(file.items_of(&Placed::Action("g".into())).len(), 1, "one group, whichever surface shows it");
    assert!(page.w.quick_actions.draft.as_ref().unwrap().look().is_some_and(|(_, tint)| tint == Tint::Purple));
}

#[test]
fn something_with_no_look_of_its_own_becomes_the_persons_once_it_is_changed() {
    let mut page = Page::of(TEXT);
    page.select(RowAt::top(codex()));
    page.w.type_quick_action_name(|input| input.editor.insert_text("My "));
    page.w.type_quick_action_name(|input| input.editor.insert_text("own "));
    page.settle();
    let file = &page.w.quick_actions.file;
    let Placed::Action(handle) = &file.items(BAR, None)[1] else { panic!("{:?}", file.items(BAR, None)) };
    assert_eq!(file.actions.iter().filter(|a| a.handle == *handle).count(), 1);
    assert_eq!(file.actions.len(), 3, "one made, however much was typed meanwhile");
    assert_eq!(page.w.quick_actions.selected, Some(RowAt::top(Placed::Action(handle.clone()))));
}

#[test]
fn an_action_written_by_hand_gets_an_id_as_it_is_placed_and_undo_takes_only_the_place() {
    let mut page = Page::of(TEXT);
    let by_hand = page.w.quick_actions.file.actions[1].handle.clone();
    page.does(QuickOp::Add { surface: BAR, parent: None, placed: Placed::Action(by_hand) });
    assert_eq!(page.rows(), "Tools (Changes) (Crush) Codex Worktrees By hand");
    assert!(!page.text.contains('~'), "{}", page.text);
    page.does(QuickOp::Undo);
    assert_eq!(page.rows(), "Tools (Changes) (Crush) Codex Worktrees");
}

#[test]
fn a_new_action_waits_to_be_created_and_is_put_where_it_was_asked_for() {
    let mut page = Page::of(TEXT);
    page.w.show_quick_panel(QuickPanel::New(Some("g".into())));
    page.w.type_quick_action_name(|input| input.editor.insert_text("Fresh"));
    assert!(!page.w.quick_actions.is_writing(), "nothing is written before Create");
    // Leaving it asks first.
    page.select(RowAt::top(codex()));
    assert!(page.w.quick_actions.draft.as_ref().unwrap().is_new());
    page.w.create_quick_action(false);
    page.settle();
    assert_eq!(page.rows(), "Tools (Changes) (Crush) (Fresh) Codex Worktrees");
    assert!(page.w.quick_actions.selected.as_ref().is_some_and(|r| r.parent.as_deref() == Some("g")));
}

#[test]
fn the_selection_follows_what_moves_and_goes_with_what_is_removed() {
    let mut page = Page::of(TEXT);
    page.select(RowAt::top(codex()));
    page.does(QuickOp::Step(BAR, RowAt::top(codex()), Way::Up));
    assert_eq!(page.w.quick_actions.selected, Some(RowAt::child("g", codex())));
    page.does(QuickOp::Show { placed: Placed::Action("g".into()), surface: Surface::PaneBar, on: false });
    assert!(page.w.quick_actions.selected.is_some(), "another surface's list");
    page.w.run_row_command(RowAt::child("g", codex()), RowCommand::Remove);
    page.settle();
    assert_eq!((page.said(), page.w.quick_actions.selected.clone()), ("Removed Codex from Tools", None));
    assert!(page.w.quick_actions.draft.is_none());
}

#[test]
fn a_menu_offers_what_its_entry_can_do_and_says_what_it_cant() {
    let mut page = Page::of(TEXT);
    let row = RowAt::child("g", Placed::Agent("crush".into()));
    page.w.toggle_quick_row_menu(MenuOf::Row(row), Rect::default());
    let words: Vec<String> = page.w.quick_row_menu_items().into_iter().map(|i| i.words).collect();
    assert_eq!(words, ["Edit", "Put in a new group", "Move out of Tools", "Remove from Tools"]);
    page.w.pick_quick_row_menu(Some(2));
    page.settle();
    assert_eq!(page.rows(), "Tools (Changes) Crush Codex Worktrees");
    page.w.toggle_quick_row_menu(MenuOf::Row(RowAt::top(Placed::Action("g".into()))), Rect::default());
    page.w.step_quick_row_menu(Way::Down);
    page.w.pick_quick_row_menu(None);
    page.settle();
    assert_eq!(page.said(), "Ungrouped Tools");
}

#[test]
fn a_closed_group_hides_its_rows_and_takes_the_selection() {
    let mut page = Page::of(TEXT);
    page.select(RowAt::child("g", Placed::Agent("crush".into())));
    page.w.fold_quick_group("g");
    assert_eq!(page.rows(), "Tools Codex Worktrees");
    assert_eq!(page.w.quick_actions.selected, Some(RowAt::top(Placed::Action("g".into()))));
    page.w.walk_quick_rows(Way::Down);
    assert_eq!(page.w.quick_actions.selected, Some(RowAt::top(codex())));
}
