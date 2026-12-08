use super::super::layout::PaneId;
use super::*;
use serde_json::{Value, json};
use yori_client::{Fingerprint, PairingEvent};

fn fp(n: u8) -> Fingerprint {
    Fingerprint::parse(&format!("{n:02x}{}", "0".repeat(14))).unwrap()
}

fn found(c: &mut Connect, names: &[(&str, u8)]) -> Heard {
    let list = names
        .iter()
        .map(|(n, f)| yori_client::Nearby {
            name: n.to_string(),
            fingerprint: fp(*f),
            addresses: vec![format!("127.0.0.1:47{f:02}")],
        })
        .collect();
    c.heard(ConnectNotice::Nearby(Ok(list)))
}

fn peer(name: &str, f: u8) -> yori_client::PairPeer {
    yori_client::PairPeer {
        name: name.into(),
        user: "bob".into(),
        fingerprint: fp(f),
        key: [f; 32],
        address: "127.0.0.1:4710".into(),
    }
}

fn pane(n: u64) -> PaneId {
    PaneId(n)
}

/// Fixture lines, as `yori connect --events` writes them.
fn lines(text: &str) -> Vec<RunEvent> {
    EventLines::default().feed(format!("{text}\n").as_bytes())
}

fn run_with_events(c: &mut Connect) -> u64 {
    c.events_dir = Some("/state".into());
    c.events_tag = "7".into();
    let (argv, file) = c.run_command("deploy@build", None).unwrap();
    assert_eq!(
        argv,
        ["yori", "connect", "deploy@build", "--yes", "--accept-new-host-key", "--events", "/state/connect-7-1.events"]
    );
    let effects = c.started_run(pane(9), "deploy@build", None, file.clone());
    assert_eq!(effects, [ConnectEffect::Follow { run: 1, file: file.unwrap() }]);
    1
}

fn feed(c: &mut Connect, run: u64, text: &str) -> Heard {
    c.heard(ConnectNotice::Run { run, events: lines(text), last: false })
}

fn states(c: &Connect) -> Vec<(&'static str, &'static str)> {
    c.run.as_ref().unwrap().steps().iter().map(|s| (s.step.id(), s.state.id())).collect()
}

#[test]
fn ssh_config_hosts_without_wildcards_are_suggested_once_each() {
    let config = "Host build studio\n  HostName 10.0.0.2\nHost *.internal\nhost=pi # the pi\nHost !bad ?x build\n\
                  Match host foo\nHost \"quoted\" -oProxyCommand=x\n";
    assert_eq!(ssh_hosts(config), ["build", "studio", "pi", "quoted"]);
    let many: String = (0..20).map(|n| format!("Host h{n}\n")).collect();
    assert_eq!(ssh_hosts(&many).len(), MAX_SUGGESTIONS);
}

fn near(name: &str, f: u8) -> yori_client::Nearby {
    yori_client::Nearby { name: name.into(), fingerprint: fp(f), addresses: vec![format!("127.0.0.1:47{f:02}")] }
}

/// The card open, its daemon watching and telling of `names`.
fn listed(c: &mut Connect, names: &[(&str, u8)]) {
    c.opened();
    c.heard(ConnectNotice::NearbyWatching);
    for (name, f) in names {
        c.heard(ConnectNotice::NearbyFound(near(name, *f)));
    }
}

#[test]
fn pairing_by_name_with_the_card_closed_asks_the_daemon_once_and_pairs_if_it_is_listed() {
    // `connect.pair <name>` with the card closed (nothing is watched
    // then, so nothing is known): one look, and the machine is
    // paired with if that look lists it.
    let mut c = Connect::default();
    assert_eq!(c.pair("build").unwrap(), [ConnectEffect::LookNearby { after: Duration::ZERO }]);
    assert!(c.nearby.looking && c.pairing.is_none());
    assert!(c.pair("studio").unwrap_err().contains("still looking"), "one at a time");
    let heard = found(&mut c, &[("build", 1), ("studio", 2)]);
    let pair = ConnectEffect::Pair { id: 1, address: "127.0.0.1:4701".into(), fingerprint: Some(fp(1)) };
    assert_eq!(heard.effects, [pair], "paired with, and no other look");
    assert!(c.pairing.is_some() && !c.nearby.looking && c.take_said().is_none());
    // Not listed by that look: said, and nothing is paired.
    let mut c = Connect::default();
    c.pair("nope").unwrap();
    assert!(found(&mut c, &[("build", 1)]).effects.is_empty());
    assert!(c.pairing.is_none());
    assert!(c.take_said().is_some_and(|said| said.contains("nope")));
    // A later look's answer pairs with nothing: it was asked once.
    assert!(found(&mut c, &[("nope", 3)]).effects.is_empty());
    // The look failed: said why.
    c.pair("build").unwrap();
    assert!(c.heard(ConnectNotice::Nearby(Err("lan is off".into()))).effects.is_empty());
    assert!(c.take_said().is_some_and(|said| said.contains("lan is off")));
    // The card opened meanwhile: it lists what is waiting, and the
    // person adds from there; the ask made before is dropped.
    c.pair("build").unwrap();
    c.opened();
    c.heard(ConnectNotice::NearbyWatching);
    assert!(c.heard(ConnectNotice::NearbyFound(near("build", 1))).effects.is_empty());
    assert!(c.pairing.is_none());
    // Open, it pairs at once from what the daemon told.
    assert!(matches!(c.pair("build").unwrap().as_slice(), [ConnectEffect::Pair { .. }]));
}

fn names(c: &Connect) -> Vec<&str> {
    c.nearby.machines().iter().map(|m| m.name.as_str()).collect()
}

#[test]
fn the_card_shows_each_machine_nearby_as_the_daemon_tells_it_with_nothing_asked_again() {
    // The daemon watches while the
    // card is open and tells; the card asks once, and never by a timer.
    let mut c = Connect::default();
    assert_eq!(c.opened(), [ConnectEffect::Prepare, ConnectEffect::WatchNearby]);
    assert!(c.nearby.looking);
    assert_eq!(c.to_json(&[], &Default::default())["nearby"]["state"], "looking");
    assert_eq!(c.opened(), [ConnectEffect::Prepare], "watching already");
    assert!(c.look_again().is_err());
    // The daemon looks: nothing is waiting yet, said at once.
    assert!(c.heard(ConnectNotice::NearbyWatching).effects.is_empty());
    let s = c.to_json(&[], &Default::default());
    let n = &s["nearby"];
    assert_eq!((&n["state"], &n["looking"], &n["told"]), (&json!("found"), &json!(true), &json!(true)));
    assert_eq!(n["machines"], json!([]));
    // Each is listed as it is told, and nothing more is asked for.
    assert!(c.heard(ConnectNotice::NearbyFound(near("build", 1))).effects.is_empty());
    assert_eq!(names(&c), ["build"]);
    assert!(c.heard(ConnectNotice::NearbyFound(near("studio", 2))).effects.is_empty());
    // What one announces changed: it keeps its place.
    let moved = yori_client::Nearby { addresses: vec!["127.0.0.1:4999".into()], ..near("build", 1) };
    c.heard(ConnectNotice::NearbyFound(moved));
    assert_eq!(names(&c), ["build", "studio"]);
    assert_eq!(c.nearby.machines()[0].addresses, ["127.0.0.1:4999"]);
    // One with nowhere to dial isn't listed (any more); a name is shown safely.
    c.heard(ConnectNotice::NearbyFound(yori_client::Nearby { addresses: vec![], ..near("studio", 2) }));
    c.heard(ConnectNotice::NearbyFound(near("evil\x1b[2Jname", 3)));
    assert_eq!(c.nearby.machines().len(), 2);
    assert!(!c.nearby.machines()[1].name.contains('\x1b'));
    // Gone: off the list at once.
    assert!(c.heard(ConnectNotice::NearbyGone(fp(1))).effects.is_empty());
    c.heard(ConnectNotice::NearbyGone(fp(3)));
    assert_eq!(names(&c), [""; 0]);
    let s = c.to_json(&[], &Default::default());
    assert_eq!((&s["nearby"]["state"], &s["nearby"]["looking"]), (&json!("found"), &json!(true)));
    // Closed: the daemon is told to stop, what it found is forgotten
    // (it tells no more of it), and one told late isn't listed.
    c.heard(ConnectNotice::NearbyFound(near("build", 1)));
    assert_eq!(c.close()[0], ConnectEffect::StopLooking);
    assert!(names(&c).is_empty() && !c.nearby.looking && !c.nearby.told);
    assert!(c.heard(ConnectNotice::NearbyFound(near("build", 1))).effects.is_empty());
    assert!(c.heard(ConnectNotice::NearbyWatching).effects.is_empty());
    assert!(names(&c).is_empty() && !c.nearby.told);
    assert_eq!(c.to_json(&[], &Default::default())["nearby"]["state"], "not-looked");
    // Opened again: watched again.
    assert_eq!(c.opened(), [ConnectEffect::Prepare, ConnectEffect::WatchNearby]);
}

#[test]
fn a_daemon_that_tells_is_never_looked_at_every_3_s() {
    // `connect.look-again` with the card closed looks once; the card
    // opened while that look runs still has the daemon watch, and the
    // look's answer asks for no other.
    let mut c = Connect::default();
    assert_eq!(c.look_again().unwrap(), [ConnectEffect::LookNearby { after: Duration::ZERO }]);
    assert_eq!(c.opened(), [ConnectEffect::Prepare, ConnectEffect::WatchNearby]);
    assert!(found(&mut c, &[("build", 1)]).effects.is_empty(), "a watch, never another look");
    assert!(names(&c).is_empty(), "the daemon tells what is listed, not a look's answer");
    assert!(c.heard(ConnectNotice::LookStarted).effects.is_empty());
    c.heard(ConnectNotice::NearbyWatching);
    c.heard(ConnectNotice::NearbyFound(near("studio", 2)));
    assert!(found(&mut c, &[("build", 1)]).effects.is_empty());
    assert_eq!(names(&c), ["studio"]);
    assert!(c.nearby.told && c.nearby.looking && !c.nearby.due);

    // An older daemon is replaced, the card open, by one that tells
    // (the bridge says so as the next look begins): watched from
    // then on, and that look's answer asks for no other.
    let mut c = Connect::default();
    c.opened();
    c.heard(ConnectNotice::NearbyNotTold);
    assert_eq!(found(&mut c, &[("build", 1)]).effects, [ConnectEffect::LookNearby { after: LOOK_EVERY }]);
    assert_eq!(c.heard(ConnectNotice::NearbyTells).effects, [ConnectEffect::WatchNearby]);
    assert!(!c.nearby.asked && c.nearby.looking && !c.nearby.due);
    assert!(found(&mut c, &[("build", 1)]).effects.is_empty());
    c.heard(ConnectNotice::NearbyWatching);
    assert!(c.nearby.told && names(&c).is_empty());
    // Said of a look made with the card closed: that one look goes on.
    c.close();
    assert!(c.heard(ConnectNotice::NearbyTells).effects.is_empty());
    assert!(!c.nearby.looking);
}

#[test]
fn while_the_daemon_is_away_the_card_says_so_and_isnt_looking_until_it_watches_again() {
    let mut c = Connect::default();
    c.opened();
    c.heard(ConnectNotice::NearbyWatching);
    c.heard(ConnectNotice::NearbyFound(near("build", 1)));
    // The connection to the daemon ended: nobody looks, and nothing
    // it found is known. Not "nothing waiting nearby".
    assert!(c.heard(ConnectNotice::NearbyAway).effects.is_empty());
    let s = c.to_json(&[], &Default::default());
    let n = &s["nearby"];
    assert_eq!((&n["state"], &n["looking"], &n["told"]), (&json!("failed"), &json!(false), &json!(false)));
    assert_eq!((&n["machines"], &n["why"]), (&json!([]), &json!(DAEMON_AWAY)));
    c.heard(ConnectNotice::NearbyFound(near("studio", 2)));
    assert!(names(&c).is_empty());
    // It answers again and watches: looking, with what it tells from now.
    c.heard(ConnectNotice::NearbyWatching);
    c.heard(ConnectNotice::NearbyFound(near("studio", 2)));
    let s = c.to_json(&[], &Default::default());
    assert_eq!((&s["nearby"]["state"], &s["nearby"]["looking"]), (&json!("found"), &json!(true)));
    assert_eq!(names(&c), ["studio"]);
    // Closed: said of nothing.
    c.close();
    c.heard(ConnectNotice::NearbyAway);
    assert_eq!(c.to_json(&[], &Default::default())["nearby"]["state"], "not-looked");
}

#[test]
fn a_daemon_replaced_by_an_older_one_while_it_watched_is_looked_at_instead() {
    let mut c = Connect::default();
    c.opened();
    c.heard(ConnectNotice::NearbyWatching);
    c.heard(ConnectNotice::NearbyFound(near("build", 1)));
    let heard = c.heard(ConnectNotice::NearbyNotTold);
    assert_eq!(heard.effects, [ConnectEffect::LookNearby { after: Duration::ZERO }]);
    assert!(c.nearby.asked && !c.nearby.told && c.nearby.looking);
    assert_eq!(found(&mut c, &[("build", 1)]).effects, [ConnectEffect::LookNearby { after: LOOK_EVERY }]);
}

#[test]
fn more_machines_than_the_card_lists_are_kept_and_listed_as_others_go() {
    let mut c = Connect::default();
    c.opened();
    c.heard(ConnectNotice::NearbyWatching);
    for n in 0..MAX_NEARBY as u8 + 2 {
        c.heard(ConnectNotice::NearbyFound(near(&format!("m{n}"), n + 1)));
    }
    assert_eq!(c.nearby.machines().len(), MAX_NEARBY);
    c.heard(ConnectNotice::NearbyGone(fp(1)));
    assert_eq!(c.nearby.machines().len(), MAX_NEARBY);
    assert_eq!(c.nearby.machines().last().unwrap().name, format!("m{}", MAX_NEARBY));
}

#[test]
fn a_watch_that_ends_says_why_and_is_asked_for_again_by_look_again_or_once_the_daemon_is_reached() {
    let mut c = Connect::default();
    c.opened();
    // Before the daemon is reached: said, and watched once it is.
    c.heard(ConnectNotice::NearbyEnded("not connected to the daemon".into()));
    let s = c.to_json(&[], &Default::default());
    assert_eq!((&s["nearby"]["state"], &s["nearby"]["looking"]), (&json!("failed"), &json!(false)));
    assert_eq!(s["nearby"]["why"], "not connected to the daemon");
    assert_eq!(c.connected(), [ConnectEffect::WatchNearby]);
    assert!(c.nearby.looking);
    assert!(c.connected().is_empty(), "watching already");
    // Refused (looking is off there): said in its config words, and
    // "Look again" asks the daemon to watch again.
    c.heard(ConnectNotice::NearbyWatching);
    c.heard(ConnectNotice::NearbyFound(near("build", 1)));
    let why = "this machine doesn't look for machines on the LAN: `lan = false` in config.toml";
    assert!(c.heard(ConnectNotice::NearbyEnded(why.into())).effects.is_empty());
    assert!(c.nearby.lan_off() && names(&c).is_empty());
    assert_eq!(c.look_again().unwrap(), [ConnectEffect::WatchNearby]);
    // Closed: nothing is watched when the daemon is reached.
    c.close();
    assert!(c.connected().is_empty());
}

#[test]
fn an_older_daemon_is_asked_on_opening_and_again_every_3_s_only_while_open() {
    // A daemon that doesn't tell them (before protocol 30) is looked
    // at as before.
    let mut c = Connect::default();
    assert_eq!(c.opened(), [ConnectEffect::Prepare, ConnectEffect::WatchNearby]);
    let heard = c.heard(ConnectNotice::NearbyNotTold);
    assert_eq!(heard.effects, [ConnectEffect::LookNearby { after: Duration::ZERO }]);
    assert!(c.nearby.looking && !c.nearby.told);
    assert_eq!(c.to_json(&[], &Default::default())["nearby"]["state"], "looking");
    assert_eq!(c.opened(), [ConnectEffect::Prepare], "looking already");
    assert!(c.look_again().is_err());
    let heard = found(&mut c, &[("build", 1)]);
    assert_eq!(heard.effects, [ConnectEffect::LookNearby { after: LOOK_EVERY }], "again in 3 s");
    assert!(!c.nearby.looking && c.nearby.due);
    // The next look starts: the list stays while it runs ("looking…").
    c.heard(ConnectNotice::LookStarted);
    let s = c.to_json(&[], &Default::default());
    assert_eq!((&s["nearby"]["state"], &s["nearby"]["looking"]), (&json!("found"), &json!(true)));
    assert_eq!(s["nearby"]["machines"][0]["name"], "build");
    assert_eq!(s["nearby"]["told"], false);
    // "Look again" on a look that failed: asked now, as before.
    c.heard(ConnectNotice::Nearby(Err("nothing answered within 5 s".into())));
    assert_eq!(c.look_again().unwrap(), [ConnectEffect::LookNearby { after: Duration::ZERO }]);
    // Closed: no more looks, and an answer then asks for none; what
    // the last look found is kept for the next time.
    assert_eq!(c.close()[0], ConnectEffect::StopLooking);
    assert!(found(&mut c, &[("build", 1)]).effects.is_empty());
    assert_eq!(names(&c), ["build"]);
    // `connect.look-again` with the card closed looks once.
    assert_eq!(c.look_again().unwrap(), [ConnectEffect::LookNearby { after: Duration::ZERO }]);
}

#[test]
fn lan_off_is_told_by_the_daemons_refusal() {
    let mut c = Connect::default();
    c.opened();
    c.heard(ConnectNotice::NearbyNotTold);
    let why = "this machine doesn't look for machines on the LAN: `lan = false` in config.toml";
    c.heard(ConnectNotice::Nearby(Err(why.into())));
    assert!(c.nearby.lan_off());
    assert_eq!(c.to_json(&[], &Default::default())["nearby"]["lan_off"], true);
    c.heard(ConnectNotice::Nearby(Err("not connected to the daemon".into())));
    assert!(!c.nearby.lan_off());
}

#[test]
fn a_nearby_name_is_shown_safely_and_one_without_an_address_isnt_listed() {
    let mut c = Connect::default();
    let list = vec![
        yori_client::Nearby { name: "evil\x1b[2Jname".into(), fingerprint: fp(1), addresses: vec!["a:1".into()] },
        yori_client::Nearby { name: "nowhere".into(), fingerprint: fp(2), addresses: vec![] },
    ];
    c.heard(ConnectNotice::Nearby(Ok(list)));
    let list = c.nearby.machines();
    assert_eq!(list.len(), 1);
    assert!(!list[0].name.contains('\x1b'), "{:?}", list[0].name);
}

#[test]
fn adding_a_machine_nearby_shows_its_code_and_one_line_of_what_it_lets_in() {
    let mut c = Connect::default();
    c.opened();
    assert!(c.pair("build").is_err(), "nothing listed yet");
    c.heard(ConnectNotice::NearbyWatching);
    assert!(c.pair("build").unwrap_err().contains("no machine is waiting nearby"));
    c.heard(ConnectNotice::NearbyFound(near("build", 1)));
    c.heard(ConnectNotice::NearbyFound(near("studio", 2)));
    assert!(c.pair("nope").unwrap_err().contains("nope"));
    let effects = c.pair("build").unwrap();
    assert_eq!(effects, [ConnectEffect::Pair { id: 1, address: "127.0.0.1:4701".into(), fingerprint: Some(fp(1)) }]);
    assert_eq!(c.shows(), "pairing");
    // One at a time.
    assert!(c.pair("studio").unwrap_err().contains("under way"));
    assert!(c.answer(true).is_err(), "no code yet: nothing to confirm");
    let code = PairingEvent::Code { peer: peer("build", 1), both: false, code: test_code("482913") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    let s = c.to_json(&[], &Default::default());
    assert_eq!(s["code"], "482 · 913");
    let p = c.pairing.as_ref().unwrap();
    assert_eq!(p.head("laptop"), "Same code on both screens?");
    assert_eq!((&s["pairing"]["kind"], &s["pairing"]["with"]), (&json!("dial"), &json!("build")));
    // One way: only the half that applies.
    assert_eq!(s["pairing"]["lets_in"], "This machine will be able to run anything on build as bob.");
    assert_eq!(c.answer(true).unwrap(), [ConnectEffect::Answer { id: 1, yes: true }]);
    assert_eq!(c.pairing.as_ref().unwrap().head("laptop"), "Waiting for build to say yes…");
    assert!(c.answer(true).is_err(), "answered once");
    c.heard(ConnectNotice::Pairing { id: 1, event: PairingEvent::PeerConfirmed });
    let paired = PairingEvent::Paired { name: "build".into(), fingerprint: fp(1), let_in_by: None };
    let heard = c.heard(ConnectNotice::Pairing { id: 1, event: paired });
    assert!(heard.refresh, "the machines are read again");
    assert!(heard.effects.contains(&ConnectEffect::StopLooking), "the card closed: no more looks");
    // Paired, the card closes itself, saying so once.
    assert!(c.pairing.is_none() && !c.open);
    assert_eq!(c.take_said().as_deref(), Some("Paired with build: it's in the sidebar now"));
    assert_eq!(c.take_said(), None);
    // What the daemon told went with the card: another may start
    // now, by a look of its own.
    assert_eq!(c.pair("studio").unwrap(), [ConnectEffect::LookNearby { after: Duration::ZERO }]);
    let heard = found(&mut c, &[("studio", 2)]);
    assert!(matches!(heard.effects.as_slice(), [ConnectEffect::Pair { id: 2, .. }]), "{:?}", heard.effects);
}

#[test]
fn both_ways_says_both_halves_in_one_line() {
    let mut c = Connect::default();
    c.open_window().unwrap();
    assert_eq!(c.pairing.as_ref().unwrap().head("laptop"), "Waiting for a device… This machine shows as laptop.");
    let code = PairingEvent::Code { peer: peer("desk", 3), both: true, code: test_code("111222") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    assert_eq!(
        c.to_json(&[], &Default::default())["pairing"]["lets_in"],
        "desk will be able to run anything on this machine as you, and this machine on desk."
    );
    let mut c = Connect::default();
    c.open_window().unwrap();
    let code = PairingEvent::Code { peer: peer("desk", 3), both: false, code: test_code("111222") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    assert_eq!(
        c.to_json(&[], &Default::default())["pairing"]["lets_in"],
        "desk will be able to run anything on this machine as you."
    );
}

#[test]
fn a_machine_that_answers_with_another_key_than_it_announced_is_never_paired() {
    let mut c = Connect::default();
    listed(&mut c, &[("build", 1)]);
    c.pair("build").unwrap();
    let code = PairingEvent::Code { peer: peer("build", 9), both: false, code: test_code("111222") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    let p = c.pairing.as_ref().unwrap();
    assert!(matches!(p.stage, Stage::Failed(_)));
    assert!(p.head("laptop").starts_with("Nothing was added: "), "{}", p.head("laptop"));
    assert!(c.answer(true).is_err(), "no yes to a code never shown");
}

#[test]
fn a_cancelled_pairing_stops_and_news_of_an_older_one_is_ignored() {
    let mut c = Connect::default();
    listed(&mut c, &[("build", 1)]);
    c.pair("build").unwrap();
    assert_eq!(c.answer(false).unwrap(), [ConnectEffect::Stop { id: 1 }]);
    assert!(c.pairing.is_none());
    let code = PairingEvent::Code { peer: peer("build", 1), both: false, code: test_code("111222") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    assert!(c.pairing.is_none(), "the stopped pairing's news changes nothing");
}

#[test]
fn this_machines_window_stays_open_after_a_refused_attempt() {
    let mut c = Connect::default();
    assert_eq!(c.open_window().unwrap(), [ConnectEffect::OpenWindow { id: 1 }]);
    assert_eq!(c.to_json(&[], &Default::default())["pairing"]["with"], Value::Null, "nobody has dialed in yet");
    let code = PairingEvent::Code { peer: peer("desk", 3), both: false, code: test_code("111222") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    let s = c.to_json(&[], &Default::default());
    assert_eq!((&s["pairing"]["kind"], &s["pairing"]["with"]), (&json!("window"), &json!("desk")));
    c.answer(false).unwrap();
    c.heard(ConnectNotice::Pairing { id: 1, event: PairingEvent::Refused("the codes didn't match".into()) });
    let p = c.pairing.as_ref().unwrap();
    assert_eq!((&p.stage, p.note.as_deref()), (&Stage::Waiting, Some("the codes didn't match")));
    c.heard(ConnectNotice::Pairing { id: 1, event: PairingEvent::Closed("its time is up".into()) });
    assert_eq!(c.pairing.as_ref().unwrap().stage, Stage::Failed("its time is up".into()));
}

#[test]
fn a_device_dialing_in_with_no_name_is_named_by_its_fingerprint() {
    let mut c = Connect::default();
    c.open_window().unwrap();
    let code = PairingEvent::Code { peer: peer("", 3), both: false, code: test_code("111222") };
    c.heard(ConnectNotice::Pairing { id: 1, event: code });
    assert_eq!(c.pairing.as_ref().unwrap().with(), Some(fp(3).short().as_str()));
}

#[test]
fn the_events_reader_takes_whole_lines_keeps_a_partial_one_and_skips_the_rest() {
    let mut r = EventLines::default();
    let first =
        r.feed(b"{\"event\":\"reaching\",\"dest\":\"deploy@build\",\"host\":\"build\",\"port\":22}\n{\"event\":\"loo");
    assert_eq!(first, [RunEvent::Reaching { dest: "deploy@build".into() }]);
    let second =
        r.feed(b"ked\",\"summary\":\"Linux x86_64\",\"system\":{},\"yori\":null}\nnot json\n{\"event\":\"new-one\"}\n");
    assert_eq!(second, [RunEvent::Looked { summary: "Linux x86_64".into() }, RunEvent::Other]);
    // A line past the bound is skipped whole, the next one read.
    let mut long = vec![b'x'; MAX_EVENT_LINE + 10];
    long.extend_from_slice(b"\n{\"event\":\"answer\",\"id\":\"go-on\",\"yes\":true}\n");
    assert_eq!(r.feed(&long), [RunEvent::Answer { id: "go-on".into(), yes: true }]);
}

#[test]
fn with_yes_the_plan_shows_without_buttons_and_a_password_is_asked_in_the_card_but_never_shown() {
    let mut c = Connect::default();
    c.opened();
    let run = run_with_events(&mut c);
    assert!(c.run.as_ref().unwrap().auto);
    feed(&mut c, run, r#"{"event":"plan","kind":"install","items":["copy yori"],"note":null}"#);
    feed(&mut c, run, r#"{"event":"question","id":"go-on","text":"Go on?"}"#);
    assert!(c.run.as_ref().unwrap().question.is_none(), "no Install / Cancel: Add was the go-ahead");
    assert!(asks_secret("deploy@build's password:") && asks_secret("Enter passphrase for key '/k':"));
    assert!(!asks_secret("Go on? [y/N]") && !asks_secret("password accepted"));
    c.editing = Some(FieldId::Password);
    c.type_text("hunter2");
    let state = c.to_json(&[], &Default::default()).to_string();
    assert!(!state.contains("hunter2"), "never in state: {state}");
}

#[test]
fn an_install_is_followed_step_by_step_and_its_questions_are_typed_into_its_terminal() {
    let mut c = Connect::default();
    c.opened();
    let run = run_with_events(&mut c);
    // A run that asks (one without `--yes`): its questions as buttons.
    c.run.as_mut().unwrap().auto = false;
    assert_eq!(c.shows(), "run");
    assert!(c.spinning());
    let reach = c.run.as_ref().unwrap().steps()[0].clone();
    assert_eq!((reach.label.as_str(), reach.state), ("Reaching build", StepState::Current));
    assert!(c.run.as_ref().unwrap().reaching(), "ssh may ask: Answer in a terminal");
    assert!(c.answer_run(Asked::GoOn, true).is_err(), "not asked yet");
    feed(&mut c, run, r#"{"event":"reaching","dest":"deploy@build","host":"build","port":22}"#);
    feed(
        &mut c,
        run,
        r#"{"event":"looked","summary":"Linux x86_64, home /home/deploy; no yori there yet","system":"linux","yori":null,"running":false,"terminals":0}"#,
    );
    assert_eq!(&states(&c)[..3], [("reach", "done"), ("look", "done"), ("go-ahead", "current")]);
    let look = &c.run.as_ref().unwrap().steps()[1];
    assert_eq!(look.detail.as_deref(), Some("Linux x86_64, home /home/deploy; no yori there yet"));
    feed(
        &mut c,
        run,
        "{\"event\":\"plan\",\"kind\":\"install\",\"items\":[\"1. copy yori to ~/.local/bin\",\"2. start its daemon\"],\"note\":null}\n\
         {\"event\":\"question\",\"id\":\"go-on\",\"text\":\"Go on?\"}",
    );
    let s = c.to_json(&[], &Default::default());
    assert_eq!(s["run"]["plan"]["items"][1], "2. start its daemon");
    assert_eq!(s["run"]["question"]["id"], "go-on");
    // Install types y and Enter into its terminal, once.
    assert_eq!(c.answer_run(Asked::GoOn, true).unwrap(), (pane(9), b"y\r".to_vec()));
    assert!(c.answer_run(Asked::GoOn, true).is_err(), "once");
    feed(&mut c, run, r#"{"event":"answer","id":"go-on","yes":true}"#);
    assert_eq!(c.to_json(&[], &Default::default())["run"]["question"], Value::Null);
    feed(&mut c, run, r#"{"event":"step","step":"copy","state":"begin","text":"copying yori to deploy@build"}"#);
    assert_eq!(states(&c)[2..4], [("go-ahead", "done"), ("copy", "current")]);
    feed(&mut c, run, r#"{"event":"step","step":"copy","state":"done","text":null}"#);
    feed(&mut c, run, r#"{"event":"step","step":"start","state":"begin","text":null}"#);
    feed(&mut c, run, r#"{"event":"question","id":"linger","text":"Keep its terminals running after you log out?"}"#);
    assert!(c.answer_run(Asked::GoOn, true).is_err(), "not that question");
    assert_eq!(c.answer_run(Asked::Linger, false).unwrap(), (pane(9), b"n\r".to_vec()));
    feed(&mut c, run, r#"{"event":"answer","id":"linger","yes":false}"#);
    feed(&mut c, run, r#"{"event":"step","step":"start","state":"done","text":"started its daemon"}"#);
    feed(&mut c, run, r#"{"event":"step","step":"trust","state":"begin","text":null}"#);
    assert_eq!(states(&c)[5], ("trust", "current"));
    feed(
        &mut c,
        run,
        r#"{"event":"step","step":"trust","state":"done","text":"build trusts this machine as its owner now"}"#,
    );
    feed(&mut c, run, r#"{"event":"step","step":"dial","state":"begin","text":null}"#);
    assert_eq!(states(&c)[6], ("connect", "current"));
    let heard = feed(
        &mut c,
        run,
        r#"{"event":"done","result":"installed","name":"build","fingerprint":"ab12","rtt_ms":2.4,"warning":null}"#,
    );
    // Done: the card closes itself, the footer says so, the machines
    // are read again; its tab closes once its terminal has ended.
    assert!(heard.refresh && heard.close.is_none());
    assert!(!c.open);
    assert_eq!(c.take_said().as_deref(), Some("build is connected"));
    assert!(states(&c).iter().all(|(_, s)| *s == "done"));
    let heard = c.pane_ended(pane(9), Installing::Done);
    assert_eq!(heard.effects, [ConnectEffect::Unfollow { run }], "the rest of its file first");
    let heard = c.heard(ConnectNotice::Run { run, events: vec![], last: true });
    assert_eq!((heard.close, heard.refresh), (Some(pane(9)), false), "its tab closes; read once");
    assert!(c.run.is_none());
}

#[test]
fn an_install_labels_every_step_and_a_restart_or_a_question_changes_theirs() {
    let mut c = Connect::default();
    let run = run_with_events(&mut c);
    feed(&mut c, run, r#"{"event":"plan","kind":"install","items":["1. install"],"note":null}"#);
    let labels =
        |c: &Connect| -> Vec<String> { c.run.as_ref().unwrap().steps().into_iter().map(|s| s.label).collect() };
    assert_eq!(
        labels(&c),
        ["Reaching build", "Looking", "The plan", "Copying Yori", "Starting it", "Trusting this machine", "Connecting"]
    );
    feed(&mut c, run, r#"{"event":"step","step":"restart","state":"begin","text":null}"#);
    c.run.as_mut().unwrap().auto = false;
    let labels = labels(&c);
    assert_eq!((labels[2].as_str(), labels[4].as_str()), ("Your go-ahead", "Restarting"));
}

#[test]
fn an_update_says_updating_and_restarting_and_same_leaves_them_out() {
    let mut c = Connect::default();
    let run = run_with_events(&mut c);
    feed(&mut c, run, r#"{"event":"plan","kind":"update","items":["1. update"],"note":"its terminals keep running"}"#);
    let labels: Vec<String> = c.run.as_ref().unwrap().steps().into_iter().map(|s| s.label).collect();
    assert_eq!(labels[3..5], ["Updating", "Restarting"]);
    assert_eq!(c.run.as_ref().unwrap().note.as_deref(), Some("its terminals keep running"));
    let mut c = Connect::default();
    let run = run_with_events(&mut c);
    feed(&mut c, run, r#"{"event":"plan","kind":"same","items":[],"note":null}"#);
    let ids: Vec<&str> = c.run.as_ref().unwrap().steps().iter().map(|s| s.step.id()).collect();
    assert_eq!(ids, ["reach", "look", "go-ahead", "trust", "connect"]);
}

#[test]
fn a_udp_warning_is_said_in_the_footer() {
    let mut c = Connect::default();
    c.opened();
    let run = run_with_events(&mut c);
    feed(
        &mut c,
        run,
        r#"{"event":"done","result":"installed","name":"build","fingerprint":"ab","rtt_ms":null,"warning":"installed, but UDP port 4710 on build isn't reachable from here (timed out): open it in the server's firewall"}"#,
    );
    assert_eq!(
        c.take_said().as_deref(),
        Some("build is added, but UDP 4710 isn't reachable on build: open it in its firewall")
    );
}

#[test]
fn a_failure_turns_its_step_red_with_one_plain_line_and_what_was_undone() {
    let mut c = Connect::default();
    c.opened();
    let run = run_with_events(&mut c);
    let heard = feed(
        &mut c,
        run,
        r#"{"event":"failed","why":"ssh couldn't log in to deploy@build: deploy@build: Permission denied (publickey).","undone":"nothing of Yori was left on build"}"#,
    );
    assert!(heard.refresh && heard.close.is_none(), "kept: Show details");
    assert!(c.open, "the card stays, saying why");
    assert_eq!(states(&c)[0], ("reach", "failed"));
    let s = c.to_json(&[], &Default::default());
    assert_eq!(s["run"]["failed"]["said"], "SSH refused the key for deploy@build");
    assert_eq!(s["run"]["failed"]["undone"], "nothing of Yori was left on build");
    assert_eq!(s["run"]["state"], "failed");
    assert!(!c.spinning());
    // Its terminal ends: its tab stays (Show details).
    let heard = c.pane_ended(pane(9), Installing::Failed(Some(1), None));
    assert_eq!(heard.effects, [ConnectEffect::Unfollow { run }]);
    assert_eq!(c.heard(ConnectNotice::Run { run, events: vec![], last: true }).close, None);
    // Try again is a new run; Back is the list.
    assert!(c.run_command("deploy@build", None).is_ok());
    c.dismiss_run().unwrap();
    assert_eq!(c.shows(), "list");
}

#[test]
fn the_common_failures_are_said_plainly() {
    let said = |why: &str| plain_why(why, "deploy@build", "build");
    assert_eq!(
        said(
            "nothing was changed: there is no static Linux build for x86_64 here (/x is missing). `just server-builds` makes them"
        ),
        "No Linux build to send: run `just server-builds` here"
    );
    assert_eq!(
        said("ssh couldn't log in to deploy@build: ssh: Could not resolve hostname build"),
        "build wasn't found: check its address"
    );
    assert_eq!(said("nothing was changed on deploy@build"), "Cancelled: nothing was changed on deploy@build");
    assert_eq!(said("stopped (Ctrl-C)"), "Stopped");
    assert_eq!(said("`yori trust add` on deploy@build failed: no"), "`yori trust add` on deploy@build failed: no");
}

#[test]
fn every_failure_the_card_knows_is_said_in_its_words_the_first_found_first() {
    let said = |why: &str| plain_why(why, "deploy@build.example.com:22", "build");
    let cases = [
        (
            "warning: UDP port 4710 on build isn't reachable from here",
            "UDP 4710 isn't reachable on build: open it in its firewall",
        ),
        ("UDP port on build isn't reachable", "UDP port on build isn't reachable"),
        ("ssh: Permission denied (publickey)", "SSH refused the key for deploy@build.example.com:22"),
        (
            "Received disconnect: Too many authentication failures",
            "SSH refused the key for deploy@build.example.com:22",
        ),
        ("ssh: build: Name or service not known", "build.example.com wasn't found: check its address"),
        (
            "ssh: connect to host build port 22: Connection refused",
            "build.example.com refused SSH: is sshd running there?",
        ),
        ("ssh: connect to host build port 22: Connection timed out", "build.example.com didn't answer SSH"),
        ("ssh: connect to host build port 22: No route to host", "build.example.com didn't answer SSH"),
        ("ssh: connect to host build port 22: Network is unreachable", "build.example.com didn't answer SSH"),
        ("Host key verification failed.", "SSH didn't trust build.example.com's host key: check it in a terminal"),
        // Both: the key is looked for before the host.
        ("Permission denied; connection refused", "SSH refused the key for deploy@build.example.com:22"),
        ("nothing was changed on deploy@build: it said no", "Nothing was changed on deploy@build: it said no"),
        ("first line\nsecond line", "First line"),
    ];
    for (why, plain) in cases {
        assert_eq!(said(why), plain, "{why}");
    }
}

#[test]
fn a_run_whose_yori_says_nothing_is_settled_by_how_its_terminal_ended() {
    // A `yori connect` without `--events`, or none asked for.
    let mut c = Connect::default();
    c.opened();
    let (argv, file) = c.run_command("deploy@build", Some("vps")).unwrap();
    assert_eq!(argv, ["yori", "connect", "deploy@build", "--name", "vps", "--yes", "--accept-new-host-key"]);
    assert!(c.started_run(pane(4), "deploy@build", Some("vps"), file).is_empty());
    assert!(c.run_command("other", None).unwrap_err().contains("under way"), "one at a time");
    let heard = c.pane_ended(pane(4), Installing::Failed(Some(2), None));
    assert!(heard.refresh);
    let s = c.to_json(&[], &Default::default());
    assert_eq!(s["run"]["failed"]["said"], "Yori connect ended with exit code 2: Show details says why.");
    assert_eq!(s["run"]["exit_code"], 2);
    c.dismiss_run().unwrap();
    c.run_command("deploy@build", None).unwrap();
    c.started_run(pane(5), "deploy@build", None, None);
    let heard = c.pane_ended(pane(5), Installing::Done);
    assert_eq!(heard.close, Some(pane(5)));
    assert_eq!(c.take_said().as_deref(), Some("build is connected"));
}

#[test]
fn answering_in_a_terminal_brings_the_card_back_once_the_run_moves_on() {
    let mut c = Connect::default();
    c.opened();
    let run = run_with_events(&mut c);
    c.run.as_mut().unwrap().returning = true;
    c.close();
    assert!(!feed(&mut c, run, r#"{"event":"reaching","dest":"deploy@build"}"#).reopen, "not moved on yet");
    assert!(feed(&mut c, run, r#"{"event":"looked","summary":"Linux"}"#).reopen);
    assert!(!c.run.as_ref().unwrap().returning, "once");
}

#[test]
fn an_address_or_name_that_is_an_option_is_refused() {
    let mut c = Connect::default();
    assert!(c.run_command("", None).is_err(), "no address");
    assert!(c.run_command("-oProxyCommand=sh", None).unwrap_err().contains("starts with `-`"));
    assert!(c.run_command("deploy@build", Some("a/b")).is_err());
    c.yori = Some("/opt/yori/bin/yori".into());
    let (argv, _) = c.run_command(" deploy@build.example.com ", Some("build-vps")).unwrap();
    assert_eq!(
        argv,
        [
            "/opt/yori/bin/yori",
            "connect",
            "deploy@build.example.com",
            "--name",
            "build-vps",
            "--yes",
            "--accept-new-host-key"
        ]
    );
}

#[test]
fn a_pasted_key_is_added_at_its_address_named_after_its_host_unless_named() {
    let mut c = Connect::default();
    c.show_page(Page::Advanced);
    assert_eq!((c.page, c.editing), (Page::Advanced, Some(FieldId::Key)));
    assert!(c.add().unwrap_err().contains("paste"));
    c.type_text("yori1abc\n");
    assert_eq!(c.field(FieldId::Key), "yori1abc", "a pasted newline is dropped");
    assert!(c.add().unwrap_err().contains("address"));
    c.next_field(false);
    c.type_text("deploy@build.example.com:4711");
    let effects = c.add().unwrap();
    assert_eq!(
        effects,
        [ConnectEffect::Add {
            key: "yori1abc".into(),
            name: "build".into(),
            addresses: vec!["deploy@build.example.com:4711".into()]
        }]
    );
    assert!(c.add().is_err(), "once at a time");
    assert!(!c.heard(ConnectNotice::Added(Err("no".into()))).refresh);
    assert_eq!(c.added, Some(Added::Failed("no".into())));
    assert_eq!(c.field(FieldId::Key), "yori1abc", "kept to fix it");
}

#[test]
fn fields_stop_at_their_bound_and_tab_moves_through_the_page() {
    let mut c = Connect::default();
    c.type_text("ignored: no field has the keyboard");
    assert!(c.fields.is_empty());
    c.next_field(false);
    assert_eq!(c.editing, Some(FieldId::Address));
    c.type_text(&"x".repeat(MAX_FIELD + 10));
    assert_eq!(c.field(FieldId::Address).len(), MAX_FIELD);
    c.backspace();
    assert_eq!(c.field(FieldId::Address).len(), MAX_FIELD - 1);
    c.show_page(Page::Advanced);
    c.next_field(false);
    assert_eq!(c.editing, Some(FieldId::KeyAddress));
    c.next_field(true);
    c.next_field(true);
    assert_eq!(c.editing, Some(FieldId::KeyName), "wraps");
    c.hosts = vec!["build".into(), "bastion".into(), "pi".into()];
    assert!(c.suggest("other").is_err());
    c.fields.insert(FieldId::Address, "b".into());
    assert_eq!(c.suggestions(), ["build", "bastion"]);
    c.suggest("build").unwrap();
    assert_eq!((c.field(FieldId::Address), c.page), ("build", Page::List));
}

#[test]
fn the_state_always_has_every_key() {
    let c = Connect::default();
    let s = c.to_json(&[], &Default::default());
    for key in [
        "card",
        "shows",
        "page",
        "nearby",
        "hosts",
        "pairing",
        "code",
        "fields",
        "editing",
        "suggestions",
        "run",
        "added",
        "refused",
    ] {
        assert!(s.get(key).is_some(), "no {key} in {s}");
    }
    assert_eq!(s["code"], Value::Null);
    assert_eq!((&s["card"], &s["shows"]), (&json!(false), &json!("list")));
}

#[test]
fn closing_the_card_stops_a_pairing_not_yet_ended_and_keeps_one_that_ended() {
    let mut c = Connect::default();
    c.opened();
    c.open_window().unwrap();
    c.editing = Some(FieldId::Key);
    assert_eq!(c.close(), [ConnectEffect::StopLooking, ConnectEffect::Stop { id: 1 }]);
    assert_eq!((c.open, c.editing, c.pairing.is_none()), (false, None, true));
    c.pair("build").unwrap();
    found(&mut c, &[("build", 1)]);
    c.heard(ConnectNotice::PairingEnded { id: 2, why: "it said no".into() });
    assert_eq!(c.close(), [ConnectEffect::StopLooking]);
    assert!(c.pairing.is_some());
}

fn test_code(digits: &str) -> yori_client::Code {
    yori_client::Code::from_digits(digits).unwrap()
}
