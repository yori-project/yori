//! Two homes: a solo session's tabs are this
//! device's own, a shared session's its machine's, and the switches
//! between the two.
use super::super::tests::{T, connected, listed_again, started_as, structured};
use super::*;
use crate::language::InEnglish;
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::persist::Saved;
use yori_client::{Arrange, Event, Role, Session};

/// The model with a daemon of two homes: every session it lists solo.
fn homes(saved: Option<Saved>, sessions: Vec<Session>) -> T {
    let sessions = sessions.into_iter().map(|s| Session { shared: false, ..s }).collect();
    let first = saved.is_none();
    let mut w = connected(saved, sessions);
    // The first launch's tab, in a session of its own.
    if first {
        started_as(&mut w, Some(false));
    }
    w
}

/// `session`'s tabs as the window shows them: each tab's terminals, in
/// its tree's order.
fn shown(w: &Workspace, session: &str) -> Vec<Vec<String>> {
    let place = Place::new(w.machines.local_id().clone(), SessionId::new(session));
    w.layout
        .tabs()
        .iter()
        .filter(|t| w.place_of_tab(t.id) == Some(&place))
        .map(|t| {
            t.root
                .panes()
                .iter()
                .map(|p| w.panes[p].terminal.as_ref().map(|t| t.as_str().to_string()).unwrap_or_default())
                .collect()
        })
        .collect()
}

/// What the model asked for, its edits to a structure among them (none
/// answered by a daemon).
fn raw(w: &mut T) -> Vec<Effect> {
    Workspace::take_effects(w)
}

fn sends_nothing(effects: &[Effect]) {
    assert!(!effects.iter().any(|e| matches!(e, Effect::Arrange { .. })), "nothing is sent: {effects:?}");
}

/// This machine lists `sessions`, as they are (no structure kept from
/// before, as the test daemon's listing would).
fn lists(w: &mut T, sessions: Vec<Session>) {
    Workspace::on_sessions(w, sessions);
}

#[test]
fn a_solo_sessions_tabs_are_this_devices_own_kept_at_once_never_sent_and_kept_while_its_machine_is_gone() {
    let mut w = homes(None, vec![structured("api", &["api-1"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [["api-1"]]);
    // Split: its terminal starts there, and the split is kept here.
    w.run(Command::SplitRight, &[]).unwrap();
    let new = started_as(&mut w, Some(false));
    let new_terminal = w.panes[&new].terminal.clone().unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [vec!["api-1".to_string(), new_terminal.as_str().to_string()]]);
    let api = w.local_sessions().iter().find(|s| s.id.as_str() == "api").unwrap();
    assert!(api.structure.tabs.is_empty(), "the machine keeps none");
    // Its machine gone: closing a pane is still drawn and kept at once.
    w.on_unavailable("the daemon stopped".into());
    w.close_pane(new).unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [["api-1"]]);
    // In `window-state.json`, and back from it at the next launch, its other
    // terminal (known here) not placed again.
    let saved = w.saved();
    let kept: Vec<&str> = saved.layouts.iter().map(|l| l.session.as_str()).collect();
    assert!(kept.contains(&"api"), "{kept:?}");
    let mut api = structured("api", &["api-1"], &[]);
    api.terminals.push(structured("x", &[new_terminal.as_str()], &[]).terminals.remove(0));
    api.terminals[1].session = api.id.clone();
    let mut again = homes(Some(saved), vec![api]);
    sends_nothing(&raw(&mut again));
    assert_eq!(shown(&again, "api"), [["api-1"]]);
}

#[test]
fn a_session_started_here_and_not_listed_yet_is_this_devices_own_until_its_machine_says() {
    let mut w = connected(None, vec![]);
    let effects = raw(&mut w);
    let Some(Effect::Start { pane, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    let pane = *pane;
    let session = SessionId::new("new");
    let started = yori_client::Started { session: session.clone(), terminal: yori_client::TerminalId::new("t1") };
    w.on_started(pane, Ok(started));
    assert_eq!(w.movable(pane), Ok(()), "not listed: this device's own, never its machine's");
    // Listed shared: its machine's from then on.
    let mut listed = structured("new", &["t1"], &[]);
    listed.shared = true;
    lists(&mut w, vec![listed]);
    assert_eq!(w.movable(pane).in_english(), Err("new is shared: its panes stay in their tabs".into()));
}

#[test]
fn a_terminal_new_to_a_solo_session_gets_a_tab_of_its_own_at_the_end_and_a_helper_none() {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    assert_eq!(shown(&w, "api"), [["api-1", "api-2"]], "side by side the first time");
    // Its pane closed here, api-2 is known: never placed again.
    let pane =
        w.panes.iter().find(|(_, p)| p.terminal.as_ref().is_some_and(|t| t.as_str() == "api-2")).map(|(id, _)| *id);
    w.close_pane(pane.unwrap()).unwrap();
    raw(&mut w);
    // Another device (or `yori new`) starts api-3, and an agent a helper.
    let mut api = structured("api", &["api-1", "api-2", "api-3", "api-4"], &[]);
    api.terminals[3].parent = Some(api.terminals[0].id.clone());
    api.shared = false;
    lists(&mut w, vec![api]);
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-3"]], "api-3 at the end; the helper in no tab");
}

#[test]
fn becoming_shared_this_owners_layout_is_its_first_and_going_solo_keeps_a_copy() {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    raw(&mut w);
    // Kai joins: api is shared, its machine has no tabs of it yet, and
    // this owner's device gives it its own.
    let mut api = structured("api", &["api-1", "api-2"], &[]);
    api.shared = true;
    api.role = Role::Owner;
    lists(&mut w, vec![api.clone()]);
    w.take_effects();
    let listed = w.local_sessions().iter().find(|s| s.id.as_str() == "api").unwrap();
    let terminals =
        |t: &yori_client::Tab| t.root.panes().iter().map(|(_, t)| t.as_str().to_string()).collect::<Vec<_>>();
    assert_eq!(listed.structure.tabs.iter().map(terminals).collect::<Vec<_>>(), [["api-1", "api-2"]]);
    assert_eq!(shown(&w, "api"), [["api-1", "api-2"]], "nothing moved");
    // Offered once: listed again, nothing more is sent.
    let mut now = listed_again(std::slice::from_ref(listed)).remove(0);
    now.structure.tabs.clear();
    lists(&mut w, vec![now.clone()]);
    sends_nothing(&raw(&mut w));
    // Its machine's tabs change (a split elsewhere): this device follows.
    let mut split = structured("api", &["api-1", "api-2"], &[&["api-1"], &["api-2"]]);
    split.shared = true;
    split.role = Role::Owner;
    lists(&mut w, vec![split.clone()]);
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-2"]]);
    // Kai leaves: solo, its machine's tabs dropped; this device keeps
    // them as its own, and edits them alone.
    let mut solo = split.clone();
    solo.shared = false;
    solo.structure.tabs.clear();
    lists(&mut w, vec![solo]);
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-2"]], "the shared layout, kept");
    let tab = w.layout.tabs().iter().find(|t| shown_tab(&w, t.id) == ["api-2"]).map(|t| t.id).unwrap();
    let first = w.layout.tabs().iter().find(|t| shown_tab(&w, t.id) == ["api-1"]).map(|t| t.id).unwrap();
    w.move_tab(tab, first).unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [vec!["api-2"], vec!["api-1"]]);
}

/// The pane showing `terminal`.
fn pane_of(w: &Workspace, terminal: &str) -> PaneId {
    w.panes
        .iter()
        .find(|(_, p)| p.terminal.as_ref().is_some_and(|t| t.as_str() == terminal))
        .map(|(id, _)| *id)
        .unwrap()
}

#[test]
fn a_pane_to_a_tab_of_its_own_in_a_solo_session_keeps_its_pane_and_terminal_and_sends_nothing() {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [["api-1", "api-2"]]);
    let (one, two) = (pane_of(&w, "api-1"), pane_of(&w, "api-2"));
    // In a solo session's split the zoom button's place is the way out
    // to a tab, and its bar lifts it.
    let bar = crate::model::panebar::bar(&w, &w.panes[&two]);
    assert!(bar.to_tab && !bar.zoomable && bar.movable.is_ok(), "{bar:?}");
    let tab = w.pane_to_tab(two, TabSlot::AfterItsTab).unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-2"]], "right after the tab it left");
    // The same pane, so the same attachment and screen: nothing detached.
    assert_eq!(pane_of(&w, "api-2"), two);
    assert_eq!(w.layout.tab_of(two).map(|t| t.id), Some(tab));
    assert_eq!(w.layout.stored_focus(), Some(two), "the new tab is shown, its pane focused");
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Detach { .. })));
    // Now its tab's only pane: nothing to leave, and no button.
    assert_eq!(w.pane_to_tab(two, TabSlot::End).in_english(), Err("it's its tab's only pane".to_string()));
    let bar = crate::model::panebar::bar(&w, &w.panes[&two]);
    assert!(!bar.to_tab && !bar.zoomable);
    // Kept as this device's own, so the next launch has it.
    let saved = w.saved();
    let again = homes(Some(saved), vec![structured("api", &["api-1", "api-2"], &[])]);
    assert_eq!(shown(&again, "api"), [vec!["api-1"], vec!["api-2"]]);
    // By command, before a tab: `pane.to-tab <pane> <tab>`.
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    let first = w.layout.tab_of(one).map(|t| t.id).unwrap();
    let two = pane_of(&w, "api-2");
    w.run(Command::PaneToTab, &[two.to_string(), first.to_string()]).unwrap();
    assert_eq!(shown(&w, "api"), [vec!["api-2"], vec!["api-1"]]);
}

#[test]
fn a_pane_dropped_on_another_of_its_tab_goes_beside_it_or_swaps_this_devices_own() {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2", "api-3"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [["api-1", "api-2", "api-3"]]);
    let (one, two, three) = (pane_of(&w, "api-1"), pane_of(&w, "api-2"), pane_of(&w, "api-3"));
    w.move_pane(one, three, Side::Swap).unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [["api-3", "api-2", "api-1"]]);
    assert_eq!((pane_of(&w, "api-1"), pane_of(&w, "api-3")), (one, three), "the same panes, moved");
    w.move_pane(one, three, Side::Left).unwrap();
    assert_eq!(shown(&w, "api"), [["api-1", "api-3", "api-2"]]);
    assert_eq!(w.layout.stored_focus(), Some(one), "focus goes with it");
    w.move_pane(two, one, Side::Up).unwrap();
    let tab = w.layout.tab_of(one).unwrap();
    let rects = tab.root.rects(Rect::new(0.0, 0.0, 900.0, 600.0), 0.0);
    let at = |p: PaneId| rects.iter().find(|(id, _)| *id == p).map(|(_, r)| *r).unwrap();
    assert!(at(two).bottom() <= at(one).y + 0.5 && (at(two).x - at(one).x).abs() < 0.5, "above it: {rects:?}");
    // Onto a pane of another tab: not a move this makes.
    w.pane_to_tab(three, TabSlot::End).unwrap();
    let why = w.move_pane(one, three, Side::Right).unwrap_err().in_english();
    assert_eq!(why, "a pane moves within its tab, or out to a new tab");
}

#[test]
fn a_shared_sessions_panes_stay_in_their_tabs_saying_why_and_keep_the_zoom_button() {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    raw(&mut w);
    let mut api = structured("api", &["api-1", "api-2"], &[&["api-1", "api-2"]]);
    api.shared = true;
    api.role = Role::Owner;
    lists(&mut w, vec![api]);
    w.take_effects();
    let two = pane_of(&w, "api-2");
    let why = "api is shared: its panes stay in their tabs".to_string();
    assert_eq!(w.movable(two).in_english(), Err(why.clone()));
    assert_eq!(w.pane_to_tab(two, TabSlot::AfterItsTab).map(|_| ()).in_english(), Err(why.clone()));
    let one = pane_of(&w, "api-1");
    assert_eq!(w.move_pane(two, one, Side::Swap).in_english(), Err(why.clone()));
    assert_eq!(w.run(Command::PaneToTab, &[]).in_english(), Err(why.clone()));
    sends_nothing(&raw(&mut w));
    let bar = crate::model::panebar::bar(&w, &w.panes[&two]);
    assert!(bar.zoomable && !bar.to_tab, "zoom stays where panes can't move: {bar:?}");
    assert_eq!(bar.movable.in_english(), Err(why));
}

/// `api` shared, as its machine lists it to someone with `role` there:
/// `api-1` and `api-2` split in a tab, `api-3` in a tab of its own.
fn shared_api(role: Role) -> Session {
    let mut api = structured("api", &["api-1", "api-2", "api-3"], &[&["api-1", "api-2"], &["api-3"]]);
    api.shared = true;
    api.role = role;
    api
}

/// `session` as its machine lists it once `terminal` has left it: the
/// same tabs and panes, without that terminal and its pane.
fn without(session: &Session, terminal: &str) -> Session {
    let mut s = session.clone();
    s.terminals.retain(|t| t.id.as_str() != terminal);
    let mut tabs = st::tabs_of(&s.structure);
    let pane = tabs
        .iter()
        .flat_map(|t| t.root.panes())
        .find(|(_, t)| t.is_some_and(|t| t.as_str() == terminal))
        .map(|(p, _)| p)
        .unwrap();
    st::apply(&mut tabs, &Op::ClosePane(pane));
    s.structure.tabs = tabs.iter().map(|t| yori_client::Tab { id: t.id, root: t.root.to_node().unwrap() }).collect();
    s
}

/// The private session `name` with `terminal` moved into it, as its
/// machine lists it to the Owner who moved it.
fn private_session(name: &str, terminal: &str) -> Session {
    let mut s = structured(name, &[terminal], &[]);
    s.shared = false;
    s
}

/// The model showing `api`, shared, as someone with `role` there.
fn in_shared_api(role: Role) -> (T, Session) {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2", "api-3"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    let api = shared_api(role);
    lists(&mut w, vec![api.clone()]);
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [vec!["api-1", "api-2"], vec!["api-3"]]);
    (w, api)
}

fn labels(w: &Workspace) -> Vec<String> {
    w.groups().into_iter().map(|g| g.label.in_english().unwrap_or_default()).collect()
}

#[test]
fn an_owner_takes_a_shared_sessions_pane_private_and_it_lands_in_a_tab_of_its_own_the_same_pane() {
    use super::super::private::{Lift, PrivateSlot};
    let (mut w, api) = in_shared_api(Role::Owner);
    let two = pane_of(&w, "api-2");
    // Its bar lifts it, to go private; a tab of its own stays out.
    assert_eq!(w.lifts(two), Ok(Lift::Private));
    assert!(w.pane_lifts(two) && w.movable(two).is_err());
    let bar = crate::model::panebar::bar(&w, &w.panes[&two]);
    assert!(bar.private && bar.zoomable && !bar.to_tab, "{bar:?}");
    // Dropped before api's group: only asked of its machine, nothing drawn.
    let first = w.layout.tabs()[0].id;
    w.move_to_private(two, PrivateSlot::BeforeGroupOf(first)).unwrap();
    let effects = raw(&mut w);
    let asked: Vec<&Effect> = effects.iter().filter(|e| matches!(e, Effect::MovePrivate { .. })).collect();
    let [Effect::MovePrivate { terminal, op, .. }] = asked[..] else { panic!("{effects:?}") };
    assert_eq!(terminal.as_str(), "api-2");
    let op = *op;
    assert_eq!(shown(&w, "api"), [vec!["api-1", "api-2"], vec!["api-3"]], "as it was until its machine says");
    // Asked again meanwhile: once is enough.
    w.move_to_private(two, PrivateSlot::End).unwrap();
    assert!(raw(&mut w).is_empty());
    // Its machine lists the new session first, the old one still
    // showing it: nothing moves yet, and nothing attaches twice.
    let private = private_session("api-2", "api-2");
    lists(&mut w, vec![api.clone(), private.clone()]);
    assert!(shown(&w, "api-2").is_empty());
    assert!(!raw(&mut w).iter().any(|e| matches!(e, Effect::Attach { .. } | Effect::Detach { .. })));
    // Then the old session without it: the same pane, in a tab of its
    // own in its new session, shown and focused, its group where it was
    // dropped; never detached or attached again.
    lists(&mut w, vec![without(&api, "api-2"), private.clone()]);
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-3"]]);
    assert_eq!(shown(&w, "api-2"), [vec!["api-2"]]);
    assert_eq!(pane_of(&w, "api-2"), two, "the same pane");
    assert_eq!(w.panes[&two].session.as_ref().map(|s| s.as_str()), Some("api-2"));
    let effects = raw(&mut w);
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Attach { .. } | Effect::Detach { .. } | Effect::Leave { .. })),
        "{effects:?}"
    );
    sends_nothing(&effects);
    assert_eq!(w.layout.stored_focus(), Some(two));
    assert_eq!(labels(&w)[..2], ["api-2", "api"]);
    // Its machine's answer changes nothing more; in its new session it
    // is a solo session's pane, this device's own.
    w.on_moved_private(op, Ok(SessionId::new("api-2")));
    assert_eq!(shown(&w, "api-2"), [vec!["api-2"]]);
    assert_eq!(w.lifts(two), Ok(Lift::Own));
    assert!(w.saved().layouts.iter().any(|l| l.session == "api-2"), "kept in window-state.json");
    // A tab's only pane never goes private:
    // neither lifted for it nor asked of its machine.
    for alone in [pane_of(&w, "api-1"), pane_of(&w, "api-3")] {
        assert_eq!(w.lifts(alone).in_english(), Err("api is shared: its panes stay in their tabs".to_string()));
        assert!(!crate::model::panebar::bar(&w, &w.panes[&alone]).private);
        assert_eq!(
            w.run(Command::PaneToPrivate, &[alone.to_string()]).in_english(),
            Err("it's its tab's only pane".to_string())
        );
    }
    assert!(!raw(&mut w).iter().any(|e| matches!(e, Effect::MovePrivate { .. })));
}

#[test]
fn by_the_command_a_pane_taken_private_lands_right_after_the_group_it_left() {
    let (mut w, api) = in_shared_api(Role::Owner);
    let one = pane_of(&w, "api-1");
    w.run(Command::PaneToPrivate, &[one.to_string()]).unwrap();
    raw(&mut w);
    lists(&mut w, vec![without(&api, "api-1"), private_session("api-2", "api-1")]);
    assert_eq!(labels(&w)[..2], ["api", "api-2"]);
    assert_eq!(pane_of(&w, "api-1"), one, "the same pane");
    assert_eq!(shown(&w, "api"), [vec!["api-2"], vec!["api-3"]]);
}

#[test]
fn a_pane_whose_terminal_an_owner_took_private_just_closes_with_the_shared_layout_and_nothing_is_said() {
    let (mut w, api) = in_shared_api(Role::Editor);
    let (one, two) = (pane_of(&w, "api-1"), pane_of(&w, "api-2"));
    lists(&mut w, vec![without(&api, "api-2")]);
    assert!(!w.panes.contains_key(&two), "its pane closed");
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-3"]]);
    assert!(w.panes[&one].refusal().is_none() && w.win().message.is_none(), "nothing says why or who");
}

#[test]
fn only_an_owners_pane_lifts_to_go_private_and_a_refusal_is_said_on_its_bar_in_the_daemons_words() {
    use super::super::private::PrivateSlot;
    let (mut w, _) = in_shared_api(Role::Editor);
    let two = pane_of(&w, "api-2");
    // An editor's pane stays, its bar saying why; the command still asks:
    // its machine decides.
    assert_eq!(w.lifts(two).in_english(), Err("api is shared: its panes stay in their tabs".to_string()));
    assert!(!w.pane_lifts(two) && !crate::model::panebar::bar(&w, &w.panes[&two]).private);
    w.run(Command::PaneToPrivate, &[two.to_string()]).unwrap();
    let effects = raw(&mut w);
    let Some(Effect::MovePrivate { op, .. }) = effects.iter().find(|e| matches!(e, Effect::MovePrivate { .. })) else {
        panic!("{effects:?}")
    };
    let why = "only an owner of api can move api/2 to a private session";
    w.on_moved_private(*op, Err(why.into()));
    assert_eq!(w.panes[&two].refusal().cloned().in_english().as_deref(), Some(why));
    assert_eq!(shown(&w, "api"), [vec!["api-1", "api-2"], vec!["api-3"]], "nothing changed");
    // Refused, it may be asked again.
    w.move_to_private(two, PrivateSlot::End).unwrap();
    assert!(raw(&mut w).iter().any(|e| matches!(e, Effect::MovePrivate { .. })));
}

#[test]
fn a_tab_let_go_lands_before_the_tab_it_was_dropped_before_or_at_its_groups_end() {
    let mut w = homes(None, vec![structured("api", &["api-1", "api-2", "api-3"], &[])]);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    for p in ["api-2", "api-3"] {
        let pane = pane_of(&w, p);
        w.pane_to_tab(pane, TabSlot::End).unwrap();
    }
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [["api-1"], ["api-2"], ["api-3"]]);
    let tab = |w: &Workspace, t: &str| w.layout.tab_of(pane_of(w, t)).map(|t| t.id).unwrap();
    let (one, three) = (tab(&w, "api-1"), tab(&w, "api-3"));
    w.place_tab(one, None).unwrap();
    assert_eq!(shown(&w, "api"), [["api-2"], ["api-3"], ["api-1"]]);
    w.place_tab(one, Some(three)).unwrap();
    assert_eq!(shown(&w, "api"), [["api-2"], ["api-1"], ["api-3"]]);
    // Where it already is: nothing changes.
    w.place_tab(one, Some(three)).unwrap();
    w.place_tab(three, None).unwrap();
    assert_eq!(shown(&w, "api"), [["api-2"], ["api-1"], ["api-3"]]);
    sends_nothing(&raw(&mut w));
}

fn shown_tab(w: &Workspace, tab: TabId) -> Vec<String> {
    w.layout
        .tab(tab)
        .map(|t| {
            t.root
                .panes()
                .iter()
                .map(|p| w.panes[p].terminal.as_ref().map(|t| t.as_str().to_string()).unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_solo_session_shown_before_two_homes_shows_its_terminals_side_by_side_nothing_copied() {
    // A launch before two homes, against a daemon that kept api's tabs.
    let before = connected(None, vec![structured("api", &["api-1", "api-2"], &[&["api-1"], &["api-2"]])]);
    let mut saved = before.saved();
    assert!(saved.groups.iter().any(|g| g.session == "api"), "{:?}", saved.groups);
    saved.layouts.clear();
    // Now its machine says api is solo, and keeps no tabs of it: side by side
    // here, nothing copied.
    let w = homes(Some(saved), vec![structured("api", &["api-1", "api-2"], &[])]);
    assert_eq!(shown(&w, "api"), [["api-1", "api-2"]]);
}

#[test]
fn a_member_removed_keeps_the_shared_layout_as_it_was_until_told_why_sending_nothing() {
    // Kai, a Viewer of api, which is shared: its machine's tabs.
    let mut api = structured("api", &["api-1", "api-2"], &[&["api-1"], &["api-2"]]);
    api.shared = true;
    api.role = Role::Viewer;
    let mut w = homes(None, vec![]);
    lists(&mut w, vec![api.clone()]);
    raw(&mut w);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-2"]]);
    let panes: BTreeSet<PaneId> = w.panes.keys().copied().collect();
    // He is removed: his daemon says api is solo (it is, without him)
    // before it drops the structure and before it closes his
    // connection. Nothing moves on his device, nothing is
    // sent, and his panes stay to be told why.
    let mut solo = api.clone();
    solo.shared = false;
    lists(&mut w, vec![solo.clone()]);
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-2"]], "told solo");
    solo.structure.tabs.clear();
    lists(&mut w, vec![solo]);
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [vec!["api-1"], vec!["api-2"]], "its structure dropped");
    assert_eq!(w.panes.keys().copied().collect::<BTreeSet<_>>(), panes, "the same panes");
    let pane = *panes.first().unwrap();
    w.on_pane_event(pane, Event::Detached(Some("you were removed from api".into())));
    assert_eq!(w.panes[&pane].status.note().in_english().as_deref(), Some("detached: you were removed from api"));
}

#[test]
fn an_editor_of_a_shared_session_with_no_tabs_yet_sees_its_terminals_side_by_side_sending_nothing() {
    let mut api = structured("api", &["api-1", "api-2"], &[]);
    api.shared = true;
    api.role = Role::Editor;
    let mut w = homes(None, vec![]);
    lists(&mut w, vec![api]);
    raw(&mut w);
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    sends_nothing(&raw(&mut w));
    assert_eq!(shown(&w, "api"), [["api-1", "api-2"]]);
}

/// `api`, shared, as its machine lists it with no tabs.
fn emptied(api: &Session) -> Session {
    let mut s = api.clone();
    s.structure.tabs.clear();
    s
}

/// The model showing `api`, shared since before it opened: one tab, of
/// `api-1`, that this person closes with its window. The close is sent, its
/// edit's id, and not answered.
fn closing_shared_api() -> (T, Session, u64) {
    let mut api = structured("api", &["api-1"], &[&["api-1"]]);
    api.shared = true;
    api.role = Role::Owner;
    let mut w = connected(None, vec![api.clone()]);
    raw(&mut w);
    assert_eq!(shown(&w, "api"), [["api-1"]]);
    let pane = pane_of(&w, "api-1");
    let (place, sp) = w.strip.pane_keys[&pane].clone();
    w.push_op(place, Op::ClosePane(sp));
    let sent = raw(&mut w).into_iter().find_map(|e| match e {
        Effect::Arrange { op, .. } => Some(op),
        _ => None,
    });
    (w, api, sent.expect("the close is sent"))
}

fn with_others(w: &T, api: Session) -> Vec<Session> {
    let others = w.local_sessions().iter().filter(|s| s.id != api.id).cloned().collect::<Vec<_>>();
    listed_again(&others).into_iter().chain([api]).collect()
}

#[test]
fn a_shared_sessions_last_pane_closed_here_stays_closed_now_and_at_the_next_launch() {
    let (mut w, api, op) = closing_shared_api();
    // Listed once more as it was before the close got there.
    let before = with_others(&w, api.clone());
    lists(&mut w, before);
    let after = with_others(&w, emptied(&api));
    lists(&mut w, after.clone());
    sends_nothing(&raw(&mut w));
    w.on_arranged(op, Ok(()));
    lists(&mut w, after.clone());
    sends_nothing(&raw(&mut w));
    assert!(shown(&w, "api").is_empty());
    let mut w = connected(Some(w.saved()), after);
    sends_nothing(&raw(&mut w));
    assert!(shown(&w, "api").is_empty(), "nor at the next launch");
    // Opened again from the sidebar, or by somebody else.
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    assert_eq!(shown(&w, "api"), [["api-1"]]);
    let (mut w, api, op) = closing_shared_api();
    w.on_arranged(op, Ok(()));
    let theirs = with_others(&w, api);
    lists(&mut w, theirs);
    assert_eq!(shown(&w, "api"), [["api-1"]]);
}

#[test]
fn a_shared_session_emptied_by_someone_else_is_given_this_owners_layout() {
    let (mut w, api, op) = closing_shared_api();
    // Refused, so still this device's too.
    w.on_arranged(op, Err("no".into()));
    raw(&mut w);
    let after = with_others(&w, emptied(&api));
    lists(&mut w, after);
    let given = raw(&mut w).into_iter().any(|e| matches!(e, Effect::Arrange { edit: Arrange::Begin(_), .. }));
    assert!(given && shown(&w, "api") == [["api-1"]]);
}
