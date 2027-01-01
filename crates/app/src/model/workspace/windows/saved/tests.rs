//! The windows as they are saved, and back at the next launch.

use super::super::super::tests::{T, connected, dialed, fp, started_as, structured};
use super::super::tests::app;
use super::*;
use crate::model::commands::Command;
use yori_client::Session;

/// Two windows as they were saved, the one behind with api's tab and the
/// front one with the first launch's; with the sessions as listed again.
fn two_windows_saved() -> (crate::model::persist::Saved, Vec<Session>) {
    let mut w = app(vec![structured("api", &["api-1"], &[])]);
    let home = w.layout.active().map(|t| t.id).unwrap();
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    w.tab_to_new_window(Some(home)).unwrap();
    (w.saved(), super::super::super::tests::listed_again(w.local_sessions()))
}

/// The app opened with `saved`, no machine having answered yet.
fn launched(saved: crate::model::persist::Saved) -> Workspace {
    use crate::model::keymap::{Keymap, Platform};
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), Some(saved), "box".into(), None);
    w.set_geometry(super::super::super::tests::geometry());
    w
}

#[test]
fn a_window_saved_without_tabs_stays_until_it_has_had_one() {
    let (mut saved, sessions) = two_windows_saved();
    saved.windows[0].tabs.clear();
    saved.windows[0].selected = None;
    let mut w = connected(Some(saved), sessions.clone());
    let [without, front] = w.layout.windows() else { panic!("{:?}", w.layout.windows()) };
    let (without, front) = (*without, *front);
    assert_eq!(w.layout.tabs_in(without).len(), 0);
    // Through every listing and every write, and with settings opened and
    // closed in it.
    w.on_sessions(sessions);
    w.enter(without);
    w.run(Command::Settings, &[]).unwrap();
    let settings = w.layout.active().map(|t| t.id).unwrap();
    assert_eq!(w.layout.window_of(settings), Some(without));
    assert_eq!(w.saved().windows.len(), 2);
    w.close_tab(settings).unwrap();
    assert_eq!(w.layout.windows(), [without, front]);
    let again = w.saved();
    assert_eq!(again.windows.iter().filter(|s| s.tabs.is_empty()).count(), 1);
    // It is given a tab: from then on it closes with its last one.
    let tab = w.layout.tabs_in(front)[0].id;
    w.move_tab_to(tab, without).unwrap();
    assert!(!w.stays_without_tabs(without));
    if w.layout.windows().len() == 1 {
        w.new_window().unwrap();
        started_as(&mut w, Some(false));
    }
    let other = *w.layout.windows().iter().find(|x| **x != without).unwrap();
    for tab in w.layout.tabs_in(without).iter().map(|t| t.id).collect::<Vec<_>>() {
        w.move_tab_to(tab, other).unwrap();
    }
    assert_eq!(w.layout.windows(), [other]);
}

#[test]
fn a_window_none_of_whose_saved_tabs_comes_back_closes() {
    let (saved, sessions) = two_windows_saved();
    // api ended while the app was closed.
    let sessions: Vec<Session> = sessions.into_iter().filter(|s| s.name != "api").collect();
    let w = connected(Some(saved), sessions);
    assert_eq!(w.layout.windows().len(), 1);
}

#[test]
fn a_window_of_settings_alone_isnt_there_at_the_next_launch() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let second = w.new_window().unwrap();
    let pane = started_as(&mut w, Some(false));
    w.run(Command::Settings, &[]).unwrap();
    let tab = w.layout.tab_of(pane).unwrap().id;
    w.move_tab_to(tab, first).unwrap();
    assert_eq!(w.layout.windows(), [first, second], "settings is still in it");
    let saved = w.saved();
    assert_eq!(saved.windows.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), [first.to_string()]);
}

#[test]
fn an_app_that_quits_before_its_machine_answers_saves_the_windows_with_the_tabs_they_had() {
    let (mut saved, _) = two_windows_saved();
    // A session's tabs its machine alone knows: none of them can be drawn yet.
    saved.layouts.clear();
    let w = launched(saved.clone());
    assert_eq!(w.saved().windows, saved.windows);
}

#[test]
fn the_tabs_of_a_window_there_was_no_room_for_are_in_the_others() {
    let (mut saved, sessions) = two_windows_saved();
    let gone = saved.windows.remove(0);
    assert_eq!(gone.tabs.len(), 1);
    let w = connected(Some(saved.clone()), sessions);
    let [only] = w.layout.windows() else { panic!("{:?}", w.layout.windows()) };
    assert_eq!(w.layout.tabs_in(*only).len(), 2);
    assert!(w.saved().windows[0].tabs.iter().any(|t| t.tab == gone.tabs[0].tab));
}

#[test]
fn an_only_window_saved_without_tabs_closes_as_any_other_once_there_is_another() {
    let (mut saved, _) = two_windows_saved();
    saved.windows.truncate(1);
    saved.windows[0].tabs.clear();
    saved.windows[0].selected = None;
    let mut w = launched(saved);
    // With no daemon here it is given no first terminal.
    w.machines.remote_only = true;
    w.on_connected_mode(true);
    let only = w.layout.current();
    assert!(w.layout.tabs_in(only).is_empty() && !w.stays_without_tabs(only));
    let second = WindowId::parse("w8").unwrap();
    assert!(w.layout.open_window(second));
    w.windows.insert(second, WindowState::blank());
    w.rebuild();
    assert_eq!(w.layout.windows(), [second]);
}

/// Two windows of this machine's tabs as they were saved, and one of a
/// remote machine's, of which nothing but that is kept.
fn a_window_of_a_remote_machines() -> (crate::model::persist::Saved, Vec<Session>, SavedAppWindow) {
    let (mut saved, sessions) = two_windows_saved();
    let mut far = saved.windows[0].clone();
    far.id = "w9".into();
    for tab in far.tabs.iter_mut().chain(far.selected.as_mut()) {
        tab.machine = MachineId::of(&fp(3)).as_str().to_string();
        tab.session = "#00000000000000fa".into();
    }
    saved.windows.insert(0, far.clone());
    (saved, sessions, far)
}

#[test]
fn an_app_that_quits_with_some_tabs_drawn_and_some_awaited_saves_every_window_with_all_of_its() {
    let (mut saved, sessions, far) = a_window_of_a_remote_machines();
    // One window has a tab of each machine.
    saved.windows[1].tabs.extend(far.tabs.clone());
    saved.windows.remove(0);
    let mixed = saved.windows[0].clone();
    let w = connected(Some(saved.clone()), sessions);
    let again = w.saved();
    let now = again.windows.iter().find(|s| s.id == mixed.id).unwrap();
    assert_eq!(now.tabs, mixed.tabs, "this machine's drawn, the other's awaited");
    assert_eq!(again.windows.len(), saved.windows.len());
}

#[test]
fn a_remote_machines_tabs_are_awaited_in_their_window_until_it_has_listed_its_sessions() {
    let (saved, sessions, far) = a_window_of_a_remote_machines();
    let mut w = connected(Some(saved), sessions);
    let kept = |w: &T| w.saved().windows.iter().find(|s| s.id == far.id).cloned();
    assert_eq!(kept(&w), Some(far.clone()), "before its machine is known");
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner)]);
    assert_eq!(kept(&w), Some(far.clone()), "before it has listed");
    w.on_machine_sessions(&MachineId::of(&fp(3)), Vec::new());
    assert_eq!(kept(&w), None, "its session has ended");
    assert_eq!(w.layout.windows().len(), 2);
}
