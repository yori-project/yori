use super::super::tests::{T, connected, dialed, fp, started_as, structured};
use super::*;
use crate::language::InEnglish;
use crate::model::commands::Command;
use crate::model::machines::MachineId;
use crate::model::persist::SavedAppWindow;
use yori_client::{Session, Started};

/// A daemon of two homes, its sessions solo, and the first launch's tab.
fn app(sessions: Vec<Session>) -> T {
    let sessions = sessions.into_iter().map(|s| Session { shared: false, ..s }).collect();
    let mut w = connected(None, sessions);
    started_as(&mut w, Some(false));
    w
}

fn titles(w: &Workspace) -> Vec<String> {
    w.layout.window_tabs().iter().map(|t| w.tab_title(t.id).in_english()).collect()
}

#[test]
fn a_new_window_has_a_session_of_its_own_and_each_window_its_own_strip_and_view() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let tab = w.layout.active().map(|t| t.id).unwrap();
    w.win_mut().sidebar_visible = false;
    let second = w.run(Command::NewWindow, &[]).map(|_| w.layout.current()).unwrap();
    assert_ne!(first, second);
    assert_eq!(w.take_raise(), Some(second), "it takes the focus");
    started_as(&mut w, Some(false));
    assert_eq!(w.layout.windows(), [first, second]);
    assert_eq!(w.layout.window_tabs().len(), 1, "its new session's tab alone");
    assert_ne!(w.layout.active().map(|t| t.id), Some(tab));
    assert_eq!(w.groups().len(), 1, "its strip shows its own tabs");
    assert!(!w.win().sidebar_visible, "its sidebar as the window it came from");
    // Each window keeps its own: the first's tab and sidebar as left.
    w.win_mut().sidebar_visible = true;
    w.enter(first);
    assert_eq!(w.layout.active().map(|t| t.id), Some(tab));
    assert!(!w.win().sidebar_visible);
    assert_eq!(w.groups().len(), 1);
    w.enter(second);
    assert!(w.win().sidebar_visible);
    // ⌘1 is the window's first tab, and the next tab key stays in it.
    let shown = w.layout.active().map(|t| t.id);
    w.run(Command::NextTab, &[]).ok();
    assert_eq!(w.layout.active().map(|t| t.id), shown, "one tab here: nothing to step to");
}

#[test]
fn a_tab_moves_between_windows_and_a_window_left_with_none_closes() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    w.run(Command::NewTab, &[]).unwrap();
    started_as(&mut w, Some(false));
    assert_eq!(w.layout.window_tabs().len(), 2);
    let tab = w.layout.active().map(|t| t.id).unwrap();
    let second = w.tab_to_new_window(None).unwrap();
    assert_eq!(w.take_raise(), Some(second));
    assert_eq!(w.layout.window_of(tab), Some(second));
    assert_eq!(w.layout.window_tabs().len(), 1);
    assert_eq!(w.layout.active().map(|t| t.id), Some(tab), "shown there");
    // A window's only tab doesn't move to a new window: it would be the same.
    assert_eq!(w.tab_to_new_window(None).in_english(), Err("it's this window's only tab".to_string()));
    // Moved back, the second window has none left and closes.
    w.move_tab_to(tab, first).unwrap();
    assert_eq!(w.layout.windows(), [first]);
    assert_eq!(w.layout.current(), first);
    assert_eq!(w.layout.window_tabs().len(), 2);
    // Nothing was sent: which window holds a tab is this device's own.
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Arrange { .. })));
}

#[test]
fn closing_a_window_closes_its_tabs_asking_first_when_a_terminal_would_end() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let second = w.new_window().unwrap();
    started_as(&mut w, Some(false));
    let terminals = |w: &Workspace| w.panes.len();
    let before = terminals(&w);
    w.run(Command::CloseWindow, &[]).unwrap();
    let prompt = w.win().prompt.clone().expect("asked first");
    assert_eq!(prompt.text.in_english(), "Close 1 tab? 1 terminal ends.");
    assert_eq!(w.layout.windows(), [first, second], "nothing closed yet");
    w.answer(true);
    assert_eq!(w.layout.windows(), [first]);
    let ends = crate::model::workspace::end_question::tests::ends(&w.take_effects());
    assert_eq!(ends.len(), 1, "its terminal ends");
    w.on_end_checked(ends[0].0, crate::model::workspace::EndOutcome::Ended);
    assert!(terminals(&w) < before);
    // The last window isn't closed here: closing it quits.
    assert!(w.close_window(None).is_err());
}

#[test]
fn closing_a_window_never_ends_or_asks_about_a_terminal_someone_else_is_on() {
    use crate::model::workspace::end_question::tests::{ends, kai, watched_by};
    use crate::model::workspace::{EndOutcome, Watched};
    let mut w = app(Vec::new());
    let first = w.layout.current();
    w.new_window().unwrap();
    let watched = started_as(&mut w, Some(true));
    let t = w.panes[&watched].terminal.clone().unwrap();
    watched_by(&mut w, &t, &[kai()]);
    w.take_effects();
    // Nothing that ends: closed at once, asking nothing.
    w.run(Command::CloseWindow, &[]).unwrap();
    assert!(!matches!(w.win().prompt.as_ref().map(|p| &p.action), Some(Asked::EndWatched(Watched { .. }))));
    assert_eq!(w.layout.windows(), [first]);
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty(), "{effects:?}");
    assert!(effects.contains(&Effect::Detach { pane: watched }), "it keeps running");

    // One whose end is refused (someone came) keeps running, its close
    // going on, never asking.
    let mut w = app(Vec::new());
    w.new_window().unwrap();
    let pane = started_as(&mut w, Some(true));
    w.take_effects();
    w.run(Command::CloseWindow, &[]).unwrap();
    w.answer(true);
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.on_end_checked(id, EndOutcome::Watched(vec![crate::model::workspace::end_question::tests::named(&kai())]));
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Detach { pane }), "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Remove { .. })));
    assert!(w.windows().all(|(_, v)| v.prompt.is_none()));
}

#[test]
fn a_window_close_whose_end_fails_releases_its_close_and_leaves_it_running() {
    use crate::model::workspace::EndOutcome;
    use crate::model::workspace::end_question::tests::ends;
    let mut w = app(Vec::new());
    w.new_window().unwrap();
    let pane = started_as(&mut w, Some(true));
    w.take_effects();
    w.run(Command::CloseWindow, &[]).unwrap();
    w.answer(true);
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.on_end_checked(id, EndOutcome::Failed("studio isn't answering".into()));
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Detach { pane }), "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Remove { .. })));
    assert!(!w.panes.contains_key(&pane), "closed");
    assert!(w.windows().all(|(_, v)| v.prompt.is_none()), "nothing asked");
}

#[test]
fn a_windows_last_pane_keeps_its_window_until_its_end_is_answered_and_comes_back_there() {
    use crate::model::workspace::EndOutcome;
    use crate::model::workspace::end_question::tests::{ends, kai, named};
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let second = w.new_window().unwrap();
    let pane = started_as(&mut w, Some(true));
    let tab = w.layout.tab_of(pane).unwrap().id;
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    assert!(w.layout.tab_of(pane).is_none(), "hidden while it is answered");
    assert_eq!(w.layout.windows(), [first, second], "its window stays");
    // Refused: back in its own window, asked there.
    w.enter(first);
    w.on_end_checked(id, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(w.layout.tab_of(pane).map(|t| t.id), Some(tab));
    assert_eq!(w.layout.window_of(tab), Some(second));
    assert_eq!(w.take_raise(), Some(second), "brought forward");
    assert!(w.win().prompt.is_some());
    // Ended this time: the window closes with it.
    w.answer(false);
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    assert_eq!(w.layout.windows(), [first, second]);
    w.on_end_checked(id, EndOutcome::Ended);
    assert_eq!(w.layout.windows(), [first]);
}

#[test]
fn closing_a_tab_in_another_window_asks_there_and_brings_it_forward() {
    use crate::model::workspace::end_question::tests::{kai, watched_by};
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let second = w.new_window().unwrap();
    let pane = started_as(&mut w, Some(true));
    let t = w.panes[&pane].terminal.clone().unwrap();
    watched_by(&mut w, &t, &[kai()]);
    let tab = w.layout.tab_of(pane).unwrap().id;
    w.enter(first);
    w.close_tab(tab).unwrap();
    let asked = |w: &T, window| w.windows().any(|(id, v)| id == window && v.prompt.is_some());
    assert!(asked(&w, second) && !asked(&w, first));
    assert_eq!(w.take_raise(), Some(second));
}

#[test]
fn at_most_eight_windows_are_open() {
    let mut w = app(Vec::new());
    for _ in 1..MAX_WINDOWS {
        w.new_window().unwrap();
        started_as(&mut w, Some(false));
    }
    assert_eq!(w.layout.windows().len(), MAX_WINDOWS);
    assert_eq!(w.new_window().in_english(), Err("at most 8 windows are open".to_string()));
    assert_eq!(w.layout.windows().len(), MAX_WINDOWS, "nothing opened");
}

#[test]
fn a_tab_new_from_elsewhere_goes_to_the_window_holding_its_sessions_tabs() {
    let mut w = app(vec![structured("api", &["api-1"], &[])]);
    let first = w.layout.current();
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    let api = w.layout.active().map(|t| t.id).unwrap();
    w.tab_to_new_window(Some(api)).unwrap();
    let second = w.layout.current();
    w.enter(first);
    // Another device starts api-2: a tab at the end of api's group, in
    // the window holding api's tabs, not the one acting now.
    let mut api = structured("api", &["api-1", "api-2"], &[]);
    api.shared = false;
    w.on_sessions(vec![api]);
    let tabs_there: Vec<String> = w.layout.tabs_in(second).iter().map(|t| w.tab_title(t.id).in_english()).collect();
    assert_eq!(tabs_there.len(), 2, "{tabs_there:?}; here: {:?}", titles(&w));
}

#[test]
fn every_shown_windows_tab_is_viewed_while_one_of_the_apps_windows_has_the_focus() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let a = w.layout.active().map(|t| t.id).unwrap();
    let second = w.new_window().unwrap();
    started_as(&mut w, Some(false));
    let b = w.layout.active().map(|t| t.id).unwrap();
    w.change_view(first, |v| (v.window_focused, v.window_shown) = (false, true));
    w.change_view(second, |v| (v.window_focused, v.window_shown) = (true, true));
    let mut viewed = w.viewed_tabs();
    viewed.sort();
    let mut both = vec![a, b];
    both.sort();
    assert_eq!(viewed, both);
    // Minimised, the first's isn't; with no window focused, none is.
    w.change_view(first, |v| v.window_shown = false);
    assert_eq!(w.viewed_tabs(), [b]);
    w.change_view(second, |v| v.window_focused = false);
    assert!(w.viewed_tabs().is_empty());
}

#[test]
fn every_window_comes_back_at_the_next_launch_with_its_tabs_and_the_tab_it_showed() {
    let mut w = app(vec![structured("api", &["api-1", "api-2"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    let api = w.layout.active().map(|t| t.id).unwrap();
    w.win_mut().sidebar_visible = false;
    let second = w.tab_to_new_window(Some(api)).unwrap();
    w.win_mut().window = (900.0, 700.0);
    let saved = w.saved();
    assert_eq!(saved.version, super::super::super::persist::VERSION);
    assert_eq!(saved.windows.len(), 2, "{:?}", saved.windows);
    let front = saved.windows.last().unwrap();
    assert_eq!(front.id, second.to_string(), "back to front");
    assert_eq!((front.width, front.height), (900.0, 700.0));
    assert_eq!(front.tabs.len(), 1);
    assert_eq!(front.selected.as_ref(), front.tabs.first());
    // Relaunched: both windows, the front one current, each its tabs.
    // Every session listed again, as its daemon lists them now.
    let sessions: Vec<Session> = super::super::tests::listed_again(w.local_sessions())
        .into_iter()
        .map(|s| Session { structure: Default::default(), ..s })
        .collect();
    let mut again = connected(Some(saved), sessions);
    again.take_effects();
    assert_eq!(again.layout.windows().len(), 2);
    assert_eq!(again.layout.current(), second);
    assert_eq!(again.win().window, (900.0, 700.0));
    assert_eq!(titles(&again).len(), 1, "the front window holds api's tab");
    let others = again.layout.windows().iter().copied().find(|x| *x != second).unwrap();
    assert!(!again.layout.tabs_in(others).is_empty(), "the other its own");
}

#[test]
fn a_format_2_layout_is_read_as_one_window() {
    let mut w = app(Vec::new());
    let mut saved = w.saved();
    saved.version = super::super::super::persist::ONE_WINDOW;
    saved.windows.clear();
    w.take_effects();
    let again = connected(Some(saved), Vec::new());
    assert_eq!(again.layout.windows().len(), 1);
}

#[test]
fn each_sidebar_lists_its_own_windows_sessions_and_one_open_nowhere_only_in_the_window_focused_last() {
    let mut w = app(vec![structured("api", &["api-1"], &[])]);
    let first = w.layout.current();
    let home = w.layout.active().and_then(|t| w.place_of_tab(t.id)).cloned().unwrap();
    let second = w.new_window().unwrap();
    started_as(&mut w, Some(false));
    let other = w.layout.active().and_then(|t| w.place_of_tab(t.id)).cloned().unwrap();
    let api = Place::new(w.machines.local_id().clone(), SessionId::new("api"));
    // Each window's own session in its sidebar alone.
    w.enter(first);
    assert!(w.lists_session(&home) && !w.lists_session(&other));
    w.enter(second);
    assert!(w.lists_session(&other) && !w.lists_session(&home));
    // `api` is open in no window: only the focused window lists it; with
    // no window of the app focused, the one focused last, whichever window
    // is drawing.
    w.change_view(first, |v| v.window_focused = false);
    w.change_view(second, |v| v.window_focused = false);
    w.layout.touch(first);
    for here in [first, second] {
        w.enter(here);
        assert_eq!(w.lists_session(&api), here == first, "in {here}");
    }
    w.change_view(second, |v| v.window_focused = true);
    for here in [first, second] {
        w.enter(here);
        assert_eq!(w.lists_session(&api), here == second, "in {here}, the second focused");
    }
}

#[test]
fn a_sessions_terminals_are_each_listed_in_the_window_showing_it() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    w.run(Command::NewTab, &[]).unwrap();
    started_as(&mut w, Some(false));
    let terminal_of = |w: &Workspace, t: TabId| {
        let pane = w.layout.tab(t).unwrap().focus;
        w.panes[&pane].terminal.clone().unwrap()
    };
    let tabs: Vec<TabId> = w.layout.window_tabs().iter().map(|t| t.id).collect();
    let (a, b) = (terminal_of(&w, tabs[0]), terminal_of(&w, tabs[1]));
    let place = w.place_of_tab(tabs[0]).cloned().unwrap();
    assert_eq!(w.place_of_tab(tabs[1]), Some(&place), "one session, two terminals");
    let second = w.tab_to_new_window(Some(tabs[1])).unwrap();
    w.enter(first);
    assert!(w.lists_terminal(&place, &a) && !w.lists_terminal(&place, &b), "the first lists only its own");
    w.enter(second);
    assert!(w.lists_terminal(&place, &b) && !w.lists_terminal(&place, &a), "the second only its own");
}

#[test]
fn a_terminal_keeps_its_window_while_starting_and_closing_never_showing_in_another() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    w.run(Command::NewTab, &[]).unwrap();
    started_as(&mut w, Some(false));
    let tabs: Vec<TabId> = w.layout.window_tabs().iter().map(|t| t.id).collect();
    let place = w.place_of_tab(tabs[0]).cloned().unwrap();
    let second = w.tab_to_new_window(Some(tabs[1])).unwrap();
    // ⌘T in the second window: listed by its daemon before its pane
    // hears it started, it is the second's from the first moment.
    w.run(Command::NewTab, &[]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::Start { pane, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    let pane = *pane;
    let id = TerminalId::new(format!("term{}", pane.0));
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let mut new = super::super::tests::terminal(id.as_str(), TerminalState::Running).terminals.remove(0);
    new.session = place.session.clone();
    sessions.iter_mut().find(|s| s.id == place.session).unwrap().terminals.push(new);
    w.on_sessions(sessions.clone());
    for (here, listed) in [(first, false), (second, true)] {
        w.enter(here);
        assert_eq!(w.lists_terminal(&place, &id), listed, "in {here}, before its start is heard");
    }
    w.on_started(pane, Ok(Started { session: place.session.clone(), terminal: id.clone() }));
    // Its pane closed, its terminal still listed a moment: still only
    // the second's.
    w.enter(second);
    w.close_pane(pane).unwrap();
    w.on_sessions(sessions);
    for (here, listed) in [(first, false), (second, true)] {
        w.enter(here);
        assert_eq!(w.lists_terminal(&place, &id), listed, "in {here}, as it closes");
    }
}

#[test]
fn what_is_open_over_a_window_stays_in_it_whichever_window_is_acted_in() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let pane = w.layout.focused().unwrap();
    w.open_pane_menu(pane, (10.0, 10.0), None);
    w.run(Command::Jump, &[]).unwrap();
    let second = w.new_window().unwrap();
    started_as(&mut w, Some(false));
    // Acting in the second (an event there, a frame drawn there) leaves
    // the first's menu and Jump anywhere open, and shows neither here.
    for _ in 0..3 {
        w.enter(second);
        assert!(w.win().pane_menu.is_none() && w.win().jump.is_none(), "nothing of the first's here");
        w.enter(first);
        assert!(w.win().pane_menu.is_some(), "its menu still open");
        assert!(w.win().jump.is_some(), "its Jump anywhere still open");
    }
    // A question asked in the second is the second's alone, and a
    // refusal said there is in its footer alone.
    w.enter(second);
    w.run(Command::CloseWindow, &[]).unwrap();
    w.say("refused here");
    w.enter(first);
    assert!(w.win().prompt.is_none(), "not over the first");
    assert_ne!(w.footer_says().as_deref(), Some("refused here"));
    w.enter(second);
    assert!(w.win().prompt.is_some());
    assert_eq!(w.footer_says().as_deref(), Some("refused here"));
}

/// Two windows as they were saved, the one behind with api's tab and the
/// front one with the first launch's; with the sessions as listed again.
fn two_windows_saved() -> (crate::model::persist::Saved, Vec<Session>) {
    let mut w = app(vec![structured("api", &["api-1"], &[])]);
    let home = w.layout.active().map(|t| t.id).unwrap();
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    w.tab_to_new_window(Some(home)).unwrap();
    (w.saved(), super::super::tests::listed_again(w.local_sessions()))
}

/// The app opened with `saved`, no machine having answered yet.
fn launched(saved: crate::model::persist::Saved) -> Workspace {
    use crate::model::keymap::{Keymap, Platform};
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), Some(saved), "box".into(), None);
    w.set_geometry(super::super::tests::geometry());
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
