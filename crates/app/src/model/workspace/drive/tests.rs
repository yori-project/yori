use super::super::tests::{T, connected, started};
use super::*;
use crate::language::InEnglish as _;
use crate::model::commands::Command;
use yori_client::{AskEnd, ControlHow, ControlMove, Event, MemberId};

/// A member with a key of their own (none on this machine's own
/// socket would be this machine's owner: you).
fn member(id: u64, name: &str, role: Role, you: bool) -> Member {
    let fingerprint = yori_client::Fingerprint::parse(&format!("{:016x}", 0xa000 + id));
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint,
        role,
        is_you: you,
        counted_as: None,
        this_connection: false,
    }
}

/// The control effects among what `w` asked for (not sizes or looks).
fn control(w: &mut T) -> Vec<Effect> {
    w.take_effects()
        .into_iter()
        .filter(|e| {
            matches!(
                e,
                Effect::Take { .. }
                    | Effect::HandBack { .. }
                    | Effect::Give { .. }
                    | Effect::Ask { .. }
                    | Effect::CancelAsk { .. }
                    | Effect::NotNow { .. }
                    | Effect::Input { .. }
            )
        })
        .collect()
}

/// A live pane this app drives, kai and mia (editors) watching it.
fn shared() -> (T, PaneId, Member, Member, Member) {
    let mut w = connected(None, vec![]);
    let pane = started(&mut w);
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    let (me, kai, mia) = (
        member(1, "me", Role::Owner, true),
        member(2, "kai", Role::Editor, false),
        member(3, "mia", Role::Editor, false),
    );
    w.on_pane_event(pane, Event::Watchers(vec![me.clone(), kai.clone(), mia.clone()]));
    w.on_pane_event(pane, Event::Driver(Some(me.clone())));
    w.take_effects();
    (w, pane, me, kai, mia)
}

#[test]
fn cmd_y_hands_over_to_the_first_asker_and_says_why_not_with_nobody_asking() {
    let (mut w, pane, me, kai, mia) = shared();
    assert_eq!(w.run(Command::HandOver, &[]).in_english(), Err("nobody asks to drive this pane".into()));
    assert_eq!(w.run(Command::NotNow, &[]).in_english(), Err("nobody asks to drive this pane".into()));
    // Two ask: one card, kai's first, "and 1 other", in the order
    // the daemon keeps their asks.
    w.on_pane_event(pane, Event::ControlRequested(kai.clone()));
    w.on_pane_event(pane, Event::ControlRequested(mia.clone()));
    w.on_pane_event(pane, Event::Asking(vec![kai.clone(), mia.clone()]));
    let askers: Vec<String> = w.panes[&pane].askers().iter().map(|m| m.name.clone()).collect();
    assert_eq!(askers, ["kai", "mia"]);
    w.run(Command::HandOver, &[]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::Give { pane, to: kai.id }]);
    // Not now to someone named who asks; a name that doesn't ask says so.
    w.run(Command::NotNow, &["mia".into()]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::NotNow { pane, by: mia.id }]);
    w.on_pane_event(pane, Event::Asking(vec![kai.clone()]));
    assert_eq!(w.run(Command::NotNow, &["mia".into()]).in_english(), Err("mia isn't asking".into()));
    // Handing over by name (Jump anywhere), to anyone who watches
    // and may drive; never yourself, never a viewer.
    w.run(Command::HandOver, &["mia".into()]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::Give { pane, to: mia.id }]);
    let names: Vec<String> = w.may_be_handed(&w.panes[&pane]).iter().map(|m| m.name.clone()).collect();
    assert_eq!(names, ["kai", "mia"]);
    let vera = member(4, "vera", Role::Viewer, false);
    w.on_pane_event(pane, Event::Watchers(vec![me, kai, mia, vera]));
    assert_eq!(w.run(Command::HandOver, &["vera".into()]).in_english(), Err("vera is a viewer".into()));
    assert_eq!(
        w.run(Command::HandOver, &["nobody".into()]).in_english(),
        Err("nobody called nobody watches this pane and may drive".into())
    );
}

/// Someone as control news names them.
#[test]
fn an_ask_for_a_pane_beside_is_answered_by_its_card_and_never_by_the_key() {
    let (mut w, pane, _, kai, _) = shared();
    w.on_pane_event(pane, Event::Asking(vec![kai.clone()]));
    w.run(Command::SplitRight, &[]).unwrap();
    let beside = started(&mut w);
    assert_eq!(w.keyboard_pane(), Some(beside));
    assert!(w.room_to_ask_in(pane).is_some() && w.asked_for_without_room().is_none());
    assert!(w.run(Command::HandOver, &[]).is_err());
    assert_eq!(control(&mut w), []);
    w.hand_over_in(pane).unwrap();
    assert_eq!(control(&mut w), [Effect::Give { pane, to: kai.id }]);
    assert_eq!(w.keyboard_pane(), Some(pane), "clicked, it is chosen");
}

fn person(m: &Member) -> yori_client::Person {
    yori_client::Person { name: m.name.clone(), fingerprint: m.fingerprint, is_you: m.is_you, is_this_device: false }
}

/// Control moved from `from` to `to`, `how`, as the daemon tells it, after the
/// driver it shows.
fn moved(w: &mut T, pane: PaneId, from: Option<&Member>, to: Option<&Member>, how: ControlHow) {
    w.on_pane_event(pane, Event::Driver(to.cloned()));
    let m = ControlMove { from: from.map(person), to: to.map(person), how };
    w.on_pane_event(pane, Event::ControlMoved(m));
}

fn said(w: &T, pane: PaneId) -> Option<String> {
    w.panes[&pane].announcement().map(|a| a.says.whole().in_english())
}

#[test]
fn handing_back_is_the_daemons_and_only_what_someone_else_did_is_said() {
    let (mut w, pane, me, kai, _) = shared();
    // ⌘J while driving hands back: the daemon decides to whom; the app keeps no
    // "who drove before".
    w.run(Command::TakeOrHandBack, &[]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::HandBack { pane }]);
    // Handed to kai by this pane's person (here or another window of
    // theirs): nothing said.
    moved(&mut w, pane, Some(&me), Some(&kai), ControlHow::Handed { by: person(&me) });
    assert_eq!(said(&w, pane), None);
    // He hands back: said as such, whatever this app saw before.
    moved(&mut w, pane, Some(&kai), Some(&me), ControlHow::HandedBack);
    assert_eq!(said(&w, pane).as_deref(), Some("kai handed back: you drive"));
    // Handed by someone else: "kai handed you control".
    w.panes.get_mut(&pane).unwrap().announced = None;
    moved(&mut w, pane, Some(&me), Some(&kai), ControlHow::Handed { by: person(&me) });
    moved(&mut w, pane, Some(&kai), Some(&me), ControlHow::Handed { by: person(&kai) });
    assert_eq!(said(&w, pane).as_deref(), Some("kai handed you control: your keys go here"));
    // This pane's person takes back from another window of theirs:
    // nothing said here (never "kai handed back").
    w.panes.get_mut(&pane).unwrap().announced = None;
    moved(&mut w, pane, Some(&me), Some(&kai), ControlHow::Handed { by: person(&me) });
    moved(&mut w, pane, Some(&kai), Some(&me), ControlHow::Took);
    assert_eq!(said(&w, pane), None);
    // Lowered while driving: said, by whoever lowered.
    moved(&mut w, pane, Some(&me), None, ControlHow::Lowered { by: Some(person(&kai)), by_an_owner: true });
    assert!(said(&w, pane).is_some_and(|t| t.starts_with("kai made you a viewer: you watch ")));
    // An owner not in the session: "an owner", never a device, as a member learns only who is in its sessions.
    moved(&mut w, pane, Some(&me), Some(&me), ControlHow::Took);
    moved(&mut w, pane, Some(&me), None, ControlHow::Lowered { by: None, by_an_owner: true });
    assert!(said(&w, pane).is_some_and(|t| t.starts_with("an owner made you a viewer: you watch ")));
}

#[test]
fn cmd_j_takes_for_an_owner_cancels_while_asking_and_takes_announced() {
    let (mut w, pane, me, kai, _) = shared();
    // Kai takes (an owner of it, say): announced to this pane.
    let kai = Member { role: Role::Owner, ..kai };
    moved(&mut w, pane, Some(&me), Some(&kai), ControlHow::Took);
    assert_eq!(said(&w, pane).as_deref(), Some("kai took control"));
    assert!(w.panes[&pane].askers().is_empty(), "no card while it doesn't drive");
    // This pane, an owner's, takes back at once.
    w.run(Command::TakeOrHandBack, &[]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::Take { pane }]);
    // drive.ask asks instead; while asking, ⌘J cancels.
    w.run(Command::Ask, &[]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::Ask { pane }]);
    w.on_pane_event(pane, Event::Asking(vec![me.clone()]));
    assert_eq!(w.run(Command::Ask, &[]).in_english(), Err("you're asking to drive this already".into()));
    let bar = crate::model::panebar::bar(&w, &w.seen_pane(pane).unwrap());
    assert_eq!(bar.driver.map(|driver| driver.whole()).in_english().as_deref(), Some("asked kai · cancel"));
    w.run(Command::TakeOrHandBack, &[]).unwrap();
    assert_eq!(control(&mut w), vec![Effect::CancelAsk { pane }]);
    // How it ends, in the board's words.
    w.on_pane_event(pane, Event::Asking(vec![]));
    // Named by the daemon, else who drives.
    w.on_pane_event(pane, Event::AskEnded(AskEnd::TurnedDown { by: None }));
    assert_eq!(said(&w, pane).as_deref(), Some("kai said not now"));
    let mia = Member { name: "mia".into(), ..kai.clone() };
    w.on_pane_event(pane, Event::AskEnded(AskEnd::TurnedDown { by: Some(person(&mia)) }));
    assert_eq!(said(&w, pane).as_deref(), Some("mia said not now"));
    w.on_pane_event(pane, Event::AskEnded(AskEnd::Unanswered));
    assert_eq!(said(&w, pane).as_deref(), Some("kai didn't answer"));
    // "Not now" still holding: the daemon's value, in its old words.
    w.on_pane_event(pane, Event::NotNow { by: person(&kai), seconds: 7 });
    assert_eq!(
        w.panes[&pane].error.as_ref().map(|why| why.words()).in_english().as_deref(),
        Some("kai said not now: ask again in 7 s")
    );
    // Nobody drives any more: said, and the bar says the first key takes it.
    moved(&mut w, pane, Some(&kai), None, ControlHow::Released);
    assert!(said(&w, pane).is_some_and(|t| t.starts_with("nobody drives ")));
}

#[test]
fn keys_the_daemon_says_went_nowhere_are_said_and_a_driver_change_alone_never_is() {
    let (mut w, pane, me, kai, _) = shared();
    moved(&mut w, pane, Some(&me), None, ControlHow::Released);
    w.panes.get_mut(&pane).unwrap().announced = None;
    // Nobody drives: the key goes, to take it.
    assert_eq!(w.type_bytes(b"x".to_vec()), Some(pane));
    assert_eq!(control(&mut w), vec![Effect::Input { pane, bytes: b"x"[..].into() }]);
    // Kai's first key got there first: the daemon says this one went
    // nowhere, said in the needs-you colour.
    moved(&mut w, pane, None, Some(&kai), ControlHow::FirstKey);
    assert_eq!(said(&w, pane), None, "a driver change alone says nothing of these keys");
    w.on_pane_event(pane, Event::KeysGoNowhere { driver: Some(person(&kai)) });
    let a = w.panes[&pane].announcement().cloned().expect("said");
    let says = a.says.whole().in_english();
    assert!(a.needs_you, "{says}");
    assert!(says.starts_with("kai drives: your keys go nowhere · "), "{says}");
    assert!(!w.panes[&pane].keys_went_nowhere);
}

#[test]
fn a_paste_or_an_input_methods_text_goes_as_keys_do() {
    let (mut w, pane, me, kai, _) = shared();
    // Nobody drives: a paste takes it, as a first key does.
    moved(&mut w, pane, Some(&me), None, ControlHow::Released);
    assert!(w.takes_typing(pane));
    assert!(w.paste_to(pane, b"pasted".to_vec()));
    assert_eq!(control(&mut w), vec![Effect::Input { pane, bytes: b"pasted"[..].into() }]);
    // Someone else drives: nothing goes, and the pane says so.
    w.on_pane_event(pane, Event::Driver(Some(kai)));
    w.panes.get_mut(&pane).unwrap().announced = None;
    assert!(!w.takes_typing(pane));
    assert!(!w.paste_to(pane, b"again".to_vec()));
    w.say_keys_go_nowhere(pane);
    assert!(w.panes[&pane].announcement().is_some_and(|a| a.needs_you));
    assert!(control(&mut w).is_empty());
}

#[test]
fn the_card_is_the_first_askers_in_the_daemons_order_one_per_person() {
    let (mut w, pane, _, kai, mia) = shared();
    // The windows that asked, in the order asked.
    w.on_pane_event(pane, Event::Asking(vec![mia.clone(), kai.clone()]));
    let askers: Vec<String> = w.panes[&pane].askers().iter().map(|m| m.name.clone()).collect();
    assert_eq!(askers, ["mia", "kai"]);
    // Two windows of one asker: one card each person.
    let kais_other = Member { id: MemberId::for_tests(9), ..kai.clone() };
    w.on_pane_event(pane, Event::Asking(vec![kai.clone(), kais_other, mia.clone()]));
    let askers: Vec<String> = w.panes[&pane].askers().iter().map(|m| m.name.clone()).collect();
    assert_eq!(askers, ["kai", "mia"]);
}

#[test]
fn the_owners_window_on_the_machines_own_socket_is_you_not_another_person() {
    // The owner's Mac app (this pane) and a `yori attach` on the
    // machine's own socket ("desktop"): both Owners, so the client
    // says both are you (`yori_proto::same_person`).
    let mut w = connected(None, vec![]);
    let pane = started(&mut w);
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    let me = member(1, "me", Role::Owner, true);
    let desktop = Member { fingerprint: None, ..member(2, "desktop", Role::Owner, true) };
    w.on_pane_event(pane, Event::Watchers(vec![me.clone(), desktop.clone()]));
    w.on_pane_event(pane, Event::Driver(Some(me.clone())));
    // Alone: no avatars, no ring, nothing on the bar about driving.
    let bar = crate::model::panebar::bar(&w, &w.seen_pane(pane).unwrap());
    assert!(bar.people.is_empty(), "{:?}", bar.people.iter().map(|a| &a.name).collect::<Vec<_>>());
    assert!(bar.ring.is_none());
    assert_eq!(bar.driver, None);
    // Nobody to hand it to: never himself.
    assert!(w.may_be_handed(&w.panes[&pane]).is_empty());
    assert_eq!(
        w.run(Command::HandOver, &["desktop".into()]).in_english(),
        Err("nobody called desktop watches this pane and may drive".into())
    );
    // The lead moving to his other window is still him driving: no
    // note, and he still drives.
    w.panes.get_mut(&pane).unwrap().announced = None;
    w.on_pane_event(pane, Event::Driver(Some(desktop.clone())));
    assert!(w.panes[&pane].is_driving());
    assert!(w.panes[&pane].announcement().is_none());
    // Kai, an editor, comes: one other person, and the bar says so.
    let kai = member(3, "kai", Role::Editor, false);
    w.on_pane_event(pane, Event::Watchers(vec![me, desktop, kai]));
    let bar = crate::model::panebar::bar(&w, &w.seen_pane(pane).unwrap());
    let names: Vec<&str> = bar.people.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names.iter().filter(|n| **n != "me").collect::<Vec<_>>(), [&"kai"], "{names:?}");
    assert_eq!(bar.driver.map(|driver| driver.whole()).in_english().as_deref(), Some("you drive · hand back"));
    let handed: Vec<String> = w.may_be_handed(&w.panes[&pane]).iter().map(|m| m.name.clone()).collect();
    assert_eq!(handed, ["kai"]);
}

#[test]
fn regression_one_driver_card_for_a_visible_block_even_without_tabs() {
    let (mut w, tab, _, kai, _) = shared();
    let p = &w.panes[&tab];
    let (machine, session, terminal) = (p.machine.clone(), p.session.clone().unwrap(), p.terminal.clone().unwrap());
    w.run(Command::SwitchLayout, &["agents".into()]).unwrap();
    w.open_terminal(machine.as_str(), session.as_str(), terminal.as_str()).unwrap();
    let block = w.keyboard_pane().unwrap();
    w.on_pane_event(tab, Event::Asking(vec![kai]));
    assert_eq!(w.panes_asked_for(), [block]);
    super::super::layouts::tests::show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"panes"},{"type":"terminal"}]}}"#,
    );
    assert_eq!(w.panes_asked_for().len(), 1);
}
