use super::*;
use crate::model::commands::Command;
use crate::model::workspace::layouts::tests::show;
use crate::model::workspace::tests::{connected, local, terminal};
use yori_client::TerminalState;

const BOTH: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"panes"},{"type":"terminal","id":"pin","shows":"chosen"}
]}}"#;

#[test]
fn opening_a_block_without_a_terminal_does_not_search_for_an_empty_name() {
    let mut w = connected(None, vec![terminal("a", TerminalState::Running)]);
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "a", "a").unwrap();
    let pane = w.keyboard_pane().unwrap();
    w.panes.get_mut(&pane).unwrap().terminal = None;
    assert_eq!(w.open_blocks_terminal_in_panes().unwrap_err().in_english(), refusals::no_terminal_block().in_english());
}

#[test]
fn the_chooser_only_lists_terminals_and_a_choice_survives_a_restart() {
    let session = || terminal("a", TerminalState::Running);
    let mut w = connected(None, vec![session()]);
    show(&mut w, BOTH);
    w.choose_terminal(Some("pin")).unwrap();
    w.refresh_jump();
    let jump = w.win_mut().jump.take().unwrap();
    assert!(matches!(jump.selected_item().unwrap().target, crate::model::jump::Target::Terminal { .. }));
    w.choose(&jump.chooses_for.unwrap(), (Place::new(local(), SessionId::new("a")), TerminalId::new("a"))).unwrap();
    assert!(w.chose_a_block());
    let mut w = connected(Some(w.saved()), vec![session()]);
    show(&mut w, BOTH);
    let pane = w.panes_in_blocks(w.win())[0].1;
    assert_eq!(w.panes[&pane].terminal, Some(TerminalId::new("a")));
    w.focus(pane);
    for action in [
        Command::ClosePane,
        Command::SplitRight,
        Command::SplitDown,
        Command::ZoomPane,
        Command::PaneToTab,
        Command::PaneToPrivate,
    ] {
        assert!(w.run(action, &[]).unwrap_err().in_english().contains("terminal block"));
    }
    w.show_nothing().unwrap();
    assert!(w.panes_in_blocks(w.win()).is_empty());
}
