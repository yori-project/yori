use super::super::{Connect, ConnectEffect, ConnectNotice, FieldId, Heard, Page};
use super::*;
use crate::language::InEnglish as _;
use yori_client::{Code, Fingerprint, PairPeer, PairingEvent};

/// The Ed25519 base point: a key that reads.
const KEY: &str = "lbtgmztgmztgmztgmztgmztgmztgmztgmztgmztgmztgmztgmzta";

fn address() -> String {
    format!("y1:{KEY}@relay.example.org")
}

/// The card's title, in English.
fn title(c: &Connect) -> String {
    Said::from(c.title()).in_english()
}

fn fp() -> Fingerprint {
    Fingerprint::parse("7a1e03c95bd2e640").unwrap()
}

fn travel_air() -> PairPeer {
    PairPeer { name: "travel-air".into(), user: "matt".into(), fingerprint: fp(), key: [7; 32], address: String::new() }
}

/// A card on the paste step with `typed` in its field.
fn pasting(typed: &str) -> Connect {
    let mut c = Connect::default();
    c.opened();
    c.to_paste().unwrap();
    c.type_text(typed);
    c
}

/// A card reaching the machine at [`address`], its pairing's id.
fn reaching() -> (Connect, u64) {
    let mut c = pasting(&address());
    let effects = c.pair_anywhere().unwrap();
    let [ConnectEffect::Pair { id, fingerprint: None, .. }] = effects.as_slice() else { panic!("{effects:?}") };
    (c, *id)
}

fn told(c: &mut Connect, id: u64, event: PairingEvent) -> Heard {
    c.heard(ConnectNotice::Pairing { id, event })
}

/// A card showing travel-air's code.
fn checking() -> (Connect, u64) {
    let (mut c, id) = reaching();
    let code = Code::from_digits("482913").unwrap();
    told(&mut c, id, PairingEvent::Code { peer: travel_air(), both: false, code });
    (c, id)
}

#[test]
fn pair_under_not_nearby_shows_the_paste_step_with_the_keyboard_in_its_field() {
    let mut c = Connect::default();
    c.opened();
    assert_eq!((c.shows(), title(&c).as_str()), ("list", "Add a machine"));
    c.to_paste().unwrap();
    assert_eq!((c.shows(), c.page, c.editing), ("paste", Page::Anywhere, Some(FieldId::AnywhereAddress)));
    assert_eq!(title(&c), "Add a machine from anywhere");
    let state = c.to_json(&Languages::default(), &[], &Default::default());
    assert_eq!((&state["shows"], &state["page"]), (&json!("paste"), &json!("anywhere")));
    assert_eq!(state["anywhere"]["reads"], false);
    // Tab stays in its one field.
    c.next_field(false);
    assert_eq!(c.editing, Some(FieldId::AnywhereAddress));
}

#[test]
fn what_isnt_a_y1_address_is_said_in_amber_and_isnt_paired() {
    let empty = pasting("");
    assert_eq!(empty.address_help(), Help { text: connect::trusts_nothing().into(), warns: false });
    assert!(!empty.address_reads(), "Pair waits for an address");

    let mut c = pasting("studio.local");
    let why = "That isn't a y1: address: it is y1:, the key's 52 letters, @ and the relay.";
    assert_eq!(c.address_help(), Help { text: Said::AsSent(why.into()), warns: true });
    assert!(!c.address_reads());
    assert_eq!(c.pair_anywhere().in_english(), Err(why.to_string()));
    assert!(c.pairing.is_none());
    let state = c.to_json(&Languages::default(), &[], &Default::default());
    assert_eq!((&state["anywhere"]["warns"], &state["anywhere"]["help"]), (&json!(true), &json!(why)));
    assert_eq!(state["fields"]["anywhere_address"], "studio.local");

    // One that starts as a y1: address but whose key doesn't read says so.
    let bad = pasting("y1:short@relay.example.org");
    assert!(bad.address_help().warns && !bad.address_reads(), "{:?}", bad.address_help());
}

#[test]
fn a_y1_address_reads_and_pair_dials_it_through_its_relay() {
    let mut c = pasting(&format!("{}\n", address()));
    assert!(c.address_reads());
    assert_eq!(c.address_help(), Help { text: connect::trusts_nothing().into(), warns: false });
    assert_eq!(c.to_json(&Languages::default(), &[], &Default::default())["anywhere"]["reads"], true);
    assert_eq!(c.pair_anywhere().unwrap(), [ConnectEffect::Pair { id: 1, address: address(), fingerprint: None }]);
    assert_eq!(c.pairing.as_ref().unwrap().kind, PairKind::Anywhere { relay: "relay.example.org".into() });
    // Before it answers, its name isn't known: the relay the address reads is said.
    assert_eq!((c.shows(), title(&c).as_str()), ("reaching", "Adding a machine"));
    assert_eq!(c.to_json(&Languages::default(), &[], &Default::default())["pairing"]["kind"], "anywhere");
    assert!(c.pair_anywhere().unwrap_err().in_english().contains("under way"), "one pairing at a time");
    assert!(c.to_paste().is_err());
}

#[test]
fn its_code_is_compared_and_once_paired_the_card_stays_open_on_done() {
    let (mut c, id) = checking();
    assert_eq!((c.shows(), title(&c).as_str()), ("check", "Adding travel-air"));
    let Some(Pairing { stage: Stage::Code { lets_in, .. }, .. }) = &c.pairing else { panic!("{:?}", c.pairing) };
    assert_eq!(
        lets_in.in_english(),
        "travel-air lets this machine in as its owner: it can run anything there as matt."
    );
    assert_eq!(c.answer(true).unwrap(), [ConnectEffect::Answer { id, yes: true }]);
    told(&mut c, id, PairingEvent::PeerConfirmed);
    let paired = PairingEvent::Paired { name: "travel-air".into(), fingerprint: fp(), let_in_by: None };
    let heard = told(&mut c, id, paired);
    assert!(heard.refresh, "the machines are read again");
    assert!(heard.effects.is_empty() && c.open, "the card stays open: {heard:?}");
    assert_eq!((c.shows(), title(&c).as_str()), ("done", "Added travel-air"));
    assert!(c.take_said().is_none(), "the card says it, not the footer");
    // Done: the list again.
    assert!(c.back().is_empty());
    assert_eq!((c.shows(), c.page, c.pairing.is_none()), ("list", Page::List, true));
}

#[test]
fn they_dont_ends_it_unmatched_at_once_and_try_again_keeps_the_address() {
    let (mut c, id) = checking();
    assert_eq!(c.answer(false).unwrap(), [ConnectEffect::Answer { id, yes: false }]);
    assert_eq!((c.shows(), title(&c).as_str()), ("mismatch", "Adding travel-air"));
    let p = c.pairing.as_ref().unwrap();
    assert_eq!(Said::from(p.head("studio-mac")).in_english(), "The codes didn't match: nothing was paired");
    assert_eq!(c.to_json(&Languages::default(), &[], &Default::default())["pairing"]["stage"], "mismatch");
    // Whatever its daemon says next, the person's no stands.
    told(&mut c, id, PairingEvent::Refused("the other side said no".into()));
    told(&mut c, id, PairingEvent::Closed("closed".into()));
    assert_eq!(c.shows(), "mismatch");
    c.to_paste().unwrap();
    assert_eq!((c.shows(), c.field(FieldId::AnywhereAddress)), ("paste", address().as_str()));
    assert!(c.pairing.is_none());
}

#[test]
fn a_machine_not_reached_says_why_and_another_no_isnt_called_a_mismatch() {
    let (mut c, id) = reaching();
    c.heard(ConnectNotice::PairingEnded {
        id,
        why: Said::AsSent("couldn't pair: nothing answered at its relay".into()),
    });
    assert_eq!((c.shows(), title(&c).as_str()), ("failed", "Adding a machine"));

    // The other side said no: its words, not a mismatch (only the no here is known as one).
    let (mut c, id) = checking();
    told(&mut c, id, PairingEvent::Refused("travel-air said the codes don't match".into()));
    assert_eq!((c.shows(), title(&c).as_str()), ("failed", "Adding a machine"));
    assert_eq!(
        c.to_json(&Languages::default(), &[], &Default::default())["pairing"]["why"],
        "travel-air said the codes don't match"
    );
}

#[test]
fn back_while_reaching_stops_the_pairing() {
    let (mut c, id) = reaching();
    assert_eq!(c.back(), [ConnectEffect::Stop { id }]);
    assert_eq!((c.shows(), c.pairing.is_none()), ("list", true));
}

#[test]
fn a_window_for_anywhere_shows_its_address_and_counts_its_time_left() {
    let mut c = Connect::default();
    c.opened();
    c.to_paste().unwrap();
    // "Or let it add this one": the window, the list behind it.
    assert_eq!(c.open_window().unwrap(), [ConnectEffect::OpenWindow { id: 1 }]);
    assert_eq!(c.page, Page::List);
    // Until its daemon says what it opened, it could be either.
    assert_eq!((c.shows(), c.window_for_networks()), ("pairing", false));
    let now = Instant::now();
    let ends = now + Duration::from_millis(290_400);
    c.heard(ConnectNotice::WindowOpened { id: 1, anywhere: Some(address()), ends: Some(ends) });
    assert_eq!((c.shows(), title(&c).as_str()), ("show", "Let another device add this one"));
    let (at, told_ends) = c.window_anywhere().unwrap();
    assert_eq!(
        (at.text.as_str(), at.relay.as_deref(), told_ends),
        (address().as_str(), Some("relay.example.org"), Some(ends))
    );
    assert_eq!(
        c.to_json(&Languages::default(), &[], &Default::default())["anywhere"]["window"],
        json!({"address": address(), "relay": "relay.example.org"})
    );
    assert_eq!(
        Said::from(waiting_line("studio-mac", Some(ends - now))).in_english(),
        "studio-mac waits at its relay for 4:51 more or one pairing. The relay passes encrypted \
         packets and can't read them; you'll both compare six digits here."
    );
    // A frame as the count says 4:50.
    assert_eq!(c.next_tick(now), Some(now + Duration::from_millis(400)));
    assert_eq!(c.next_tick(ends), None, "nothing left to count");
    // Stop waiting: the window closes, the list again.
    assert_eq!(c.answer(false).unwrap(), [ConnectEffect::Stop { id: 1 }]);
    assert_eq!((c.shows(), c.next_tick(now)), ("list", None));
}

#[test]
fn a_machine_that_uses_no_relay_keeps_the_window_for_its_networks() {
    let mut c = Connect::default();
    c.opened();
    c.open_window().unwrap();
    let ends = Instant::now() + Duration::from_secs(300);
    c.heard(ConnectNotice::WindowOpened { id: 1, anywhere: None, ends: Some(ends) });
    assert_eq!((c.shows(), title(&c).as_str(), c.window_for_networks()), ("pairing", "Add a machine", true));
    assert!(c.window_anywhere().is_none() && c.next_tick(Instant::now()).is_none());
    assert_eq!(c.to_json(&Languages::default(), &[], &Default::default())["anywhere"]["window"], Value::Null);
}

#[test]
fn news_of_a_window_no_longer_shown_is_ignored() {
    let mut c = Connect::default();
    c.opened();
    c.open_window().unwrap();
    c.answer(false).unwrap();
    c.heard(ConnectNotice::WindowOpened { id: 1, anywhere: Some(address()), ends: None });
    assert!(c.anywhere.window.is_none());
    assert_eq!(c.shows(), "list");
}

#[test]
fn the_time_left_reads_in_whole_seconds_rounded_up() {
    assert_eq!(minutes_seconds(Duration::from_millis(290_400)), "4:51");
    assert_eq!(minutes_seconds(Duration::from_secs(60)), "1:00");
    assert_eq!(minutes_seconds(Duration::from_millis(200)), "0:01");
    assert_eq!(
        Said::from(waiting_line("studio-mac", None)).in_english(),
        "studio-mac waits at its relay for one pairing. The relay passes encrypted packets and can't read them; \
         you'll both compare six digits here."
    );
}

#[test]
fn copied_says_so_until_the_card_moves_on() {
    let mut c = pasting("");
    c.anywhere.copied = Some(PAIR_ANYWHERE_COMMAND.into());
    assert_eq!(c.to_json(&Languages::default(), &[], &Default::default())["anywhere"]["copied"], PAIR_ANYWHERE_COMMAND);
    c.back();
    assert!(c.anywhere.copied.is_none());
}
