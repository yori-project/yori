use super::super::Effect;
use super::super::agent_tools::{Focus, Origin, RequestedBy};
use super::super::layouts::tests::{hear, show};
use super::super::tests::{T, connected, geometry, local, terminal};
use super::*;
use crate::model::chat::ChatKey;
use crate::model::chat::panel::Shows;
use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::persist::Saved;
use yori_client::{OpenFile, SessionId, TerminalState};

const LISTS: &str =
    r#"{ "format": 1, "root": { "type": "column", "children": [{ "type": "agents" }, { "type": "account" }] } }"#;
const PANES: &str = r#"{ "format": 1, "root": { "type": "panes" } }"#;

/// Two terminals, in a window whose layout says `text`.
fn window(text: &str) -> T {
    let mut w = connected(None, vec![terminal("a", TerminalState::Running), terminal("b", TerminalState::Running)]);
    show(&mut w, text);
    w.take_effects();
    w
}

/// The block the card says is missing.
fn missing(w: &Workspace) -> Option<Block> {
    match &w.win().layout_card.as_ref()?.about {
        CardAbout::NoPlace(asked) => Some(asked.needs),
        CardAbout::BadFile(_) => None,
    }
}

/// `ask` changes no tab and sends nothing, and the card says `block` is
/// missing.
fn is_refused(text: &str, block: Block, what: &str, ask: impl FnOnce(&mut T)) {
    let mut w = window(text);
    let tabs = |w: &Workspace| w.layout.tabs().iter().map(|tab| tab.id).collect::<Vec<_>>();
    let (before, windows) = (tabs(&w), w.layout.windows().len());
    ask(&mut w);
    assert_eq!(missing(&w), Some(block), "{what}");
    assert_eq!(w.take_effects(), [], "{what}");
    assert_eq!((tabs(&w), w.layout.windows().len()), (before, windows), "{what}");
    assert_eq!(w.win().message, None, "{what}: said once");
}

#[test]
fn whatever_needs_panes_starts_nothing_in_a_layout_without_them() {
    for command in [
        Command::SelectTab(1),
        Command::NextTab,
        Command::PreviousTab,
        Command::NextSession,
        Command::PreviousSession,
        Command::NewTab,
        Command::NewBrowser,
        Command::NewTabMenu,
        Command::NewSession,
        Command::NewWindow,
        Command::SplitRight,
        Command::SplitDown,
        Command::Settings,
        Command::AgentsView,
    ] {
        let run = |w: &mut T| drop(w.run(command, &[]));
        is_refused(LISTS, Block::Panes, &command.id(), run);
    }
    let session = |w: &mut T| drop(w.run(Command::OpenSession, &["b".into()]));
    is_refused(LISTS, Block::Panes, "a session", session);
    let row = |w: &mut T| drop(w.open_terminal(local().as_str(), "b", "b"));
    is_refused(LISTS, Block::Panes, "a terminal's row", row);
    let file = |w: &mut T| drop(w.run(Command::OpenFile, &["box".into(), "notes.txt".into()]));
    is_refused(LISTS, Block::Panes, "a file", file);
    let history = |w: &mut T| drop(w.open_history(&local(), &SessionId::new("a")));
    is_refused(LISTS, Block::Panes, "history", history);
    let worktrees = |w: &mut T| drop(w.open_worktrees(&local()));
    is_refused(LISTS, Block::Panes, "worktrees", worktrees);
    let agent = |w: &mut T| drop(w.open_agent_picker(&local(), "/home/me".into()));
    is_refused(LISTS, Block::Panes, "an agent", agent);
}

#[test]
fn a_web_page_can_be_opened_outside_yori_from_the_card() {
    let mut w = window(LISTS);
    assert!(w.open_web_link_in_browser(None, "https://example.com/"));
    assert_eq!(w.win().layout_card.as_ref().unwrap().page(), Some("https://example.com/"));
    assert_eq!(w.take_effects(), []);
}

#[test]
fn a_panel_a_row_and_the_sidebar_each_say_which_block_is_missing() {
    is_refused(PANES, Block::Machines, "a machine", |w| w.reveal_machine(&local()));
    is_refused(PANES, Block::Machines, "the sidebar", |w| drop(w.run(Command::ToggleSidebar, &[])));
    let key = ChatKey { machine: local(), session: SessionId::new("a") };
    is_refused(PANES, Block::Chat, "the chat", |w| w.show_chat(&key, Shows::Open));
}

#[test]
fn a_tab_goes_to_no_window_without_panes_and_the_card_is_where_it_was_asked() {
    let mut w = window(LISTS);
    let from = w.layout.current();
    w.reset_layout();
    w.run(Command::OpenSession, &["b".into()]).unwrap();
    w.run(Command::NewWindow, &[]).unwrap();
    let to = w.layout.current();
    show(&mut w, LISTS);
    w.enter(from);
    let tab = w.layout.active().unwrap().id;
    assert!(w.move_tab_to(tab, to).is_err());
    assert_eq!((w.layout.window_of(tab), w.layout.current()), (Some(from), from));
    assert_eq!(missing(&w), Some(Block::Panes));
}

#[test]
fn a_block_the_person_hid_is_no_place_and_a_layout_with_it_says_nothing() {
    let mut w = window(PANES);
    w.run(Command::Settings, &[]).unwrap();
    assert_eq!(missing(&w), None);
    let root = w.tree().as_ref().clone();
    w.win_mut().change(&root, |change| change.hidden = Some(true));
    let _ = w.run(Command::NewTab, &[]);
    assert_eq!(missing(&w), Some(Block::Panes));
}

#[test]
fn what_an_agent_opens_is_no_card() {
    let mut w = window(LISTS);
    let host = w.layout.stored_focus();
    let place = host.and_then(|pane| w.place_of_pane(pane).cloned());
    let origin = Origin { requested_by: RequestedBy::Agent, place, host, focus: Focus::Background };
    w.present_file(&local(), OpenFile { path: "notes.txt".into(), ..OpenFile::default() }, origin).unwrap();
    assert_eq!(missing(&w), None);
}

#[test]
fn a_launch_without_panes_starts_no_terminal() {
    let saved = Saved { layouts: Vec::new(), ..window(LISTS).saved() };
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), Some(saved), "box".into(), None);
    hear(&mut w, &[("test", LISTS)]);
    w.set_geometry(geometry());
    w.on_this_machine(local(), "box".into());
    w.on_connected();
    w.on_sessions(Vec::new());
    assert!(!w.take_effects().iter().any(|effect| matches!(effect, Effect::Start { .. })));
    assert_eq!(missing(&w), None);
}

#[test]
fn a_refusal_without_an_account_still_shows_but_news_does_not() {
    let mut w = window(PANES);
    w.win_mut().layout_notice = None;
    w.say("news");
    assert_eq!(w.win().layout_notice, None);
    let why = w.run(Command::SelectTab(9), &[]).unwrap_err();
    assert_eq!(w.win().layout_notice.as_ref(), Some(&why));
    assert!(w.win().layout_card.is_none());
    w.reset_layout();
    w.run(Command::SelectTab(9), &[]).unwrap_err();
    assert_eq!(w.win().layout_notice, None);
    assert_eq!(w.footer(), Some(why));
}

#[test]
fn stepping_tabs_only_needs_panes() {
    let mut w = window(PANES);
    w.run(Command::OpenSession, &["b".into()]).unwrap();
    let before = w.layout.stored_focus();
    w.run(Command::PreviousTab, &[]).unwrap();
    assert_ne!(w.layout.stored_focus(), before);
    w.run(Command::NextTab, &[]).unwrap();
    assert_eq!(w.layout.stored_focus(), before);
}

#[test]
fn background_file_and_add_machine_are_refused_before_any_effect() {
    is_refused(LISTS, Block::Panes, "background", |w| {
        let _ = w.run(Command::OpenFile, &["box".into(), "notes.txt".into(), "--background".into()]);
        assert!(w.viewers.is_empty());
    });
    is_refused(LISTS, Block::Panes, "machine", |w| {
        let _ = w.install("studio", None);
    });
}

#[test]
fn an_ssh_run_is_refused_before_start_and_the_card_can_move() {
    let mut w = window(PANES);
    let caller = w.layout.current();
    let other = w.new_window().unwrap();
    w.enter(caller);
    show(&mut w, LISTS);
    w.enter(other);
    w.reset_layout();
    w.enter(caller);
    w.open_connect();
    w.take_effects();
    assert!(w.install("studio", None).is_err());
    assert!(w.take_effects().is_empty());
    assert!(w.connect.run.is_none());
    assert_eq!(w.connect_elsewhere(), Some(other));
    w.move_connect().unwrap();
    assert_eq!(w.layout.current(), other);
    assert!(w.connect_here());
    assert!(w.take_effects().is_empty());
}
