//! Tests of the machines the sidebar shows: their order, star, collapsing, which are kept, and how each is said.

use super::*;
use crate::language::InEnglish as _;
use std::time::Duration;
use yori_client::Fingerprint;

fn machine(name: &str, fp: u8, gives: Gives) -> Machine {
    Machine {
        name: name.into(),
        fingerprint: fingerprint(fp),
        addresses: vec!["127.0.0.1:4710".into()],
        gives,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }
}

fn fingerprint(n: u8) -> Fingerprint {
    // Through the client crate's own text, as the daemon would give it.
    crate::model::machines::tests_support::fingerprint(n)
}

#[test]
fn each_state_says_what_the_gate_says() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
    // A machine that answers is just its dot; the words
    // are its tooltip's.
    assert_eq!(Reach::Local.meta(now).in_english().unwrap_or_default(), "");
    assert_eq!(Reach::online(Duration::from_micros(18_400)).meta(now).in_english().unwrap_or_default(), "");
    assert_eq!(Reach::Local.words(now).in_english(), "local");
    assert_eq!(Reach::Connecting.meta(now).in_english().unwrap_or_default(), "connecting…");
    assert_eq!(Reach::online(Duration::from_micros(18_400)).words(now).in_english(), "direct · 192.0.2.7 · 18 ms");
    assert_eq!(Reach::online(Duration::from_micros(400)).words(now).in_english(), "direct · 192.0.2.7 · <1 ms");
    assert_eq!(Reach::NotAnswering.meta(now).in_english().unwrap_or_default(), "not answering");
    let offline =
        |ago: u64| Reach::Offline { why: "x".into(), silent: false, last_seen: Some(now - Duration::from_secs(ago)) };
    assert_eq!(offline(200).meta(now).in_english().unwrap_or_default(), "offline · seen 3 min ago");
    assert_eq!(offline(10).meta(now).in_english().unwrap_or_default(), "offline · seen just now");
    assert_eq!(offline(7200).meta(now).in_english().unwrap_or_default(), "offline · seen 2 h ago");
    // Not reached since the app opened: no time to say, and never
    // "never seen", which it may well have been.
    let unseen = Reach::Offline { why: "x".into(), silent: false, last_seen: None };
    assert_eq!(unseen.meta(now).in_english().unwrap_or_default(), "offline");
    assert_eq!(unseen.words(now).in_english(), "offline");
    assert_eq!(unseen.detail(now), None);
    assert_eq!(offline(200).detail(now).in_english().as_deref(), Some("seen 3 min ago"));
    assert_eq!(
        Reach::NotTrusted { why: "no".into() }.meta(now).in_english().unwrap_or_default(),
        "doesn't trust this machine"
    );
    assert_eq!(Reach::NotAnswering.word(), "not-answering");
    assert_eq!(Reach::NotAnswering.refusal("build").in_english().as_deref(), Some("build isn't answering"));
    assert!(Reach::NotAnswering.dimmed() && !Reach::Connecting.dimmed() && !Reach::Local.dimmed());
    // "seen 3 min ago" turns 4 at the next whole minute, and only then.
    assert_eq!(offline(200).next_change(now), Some(now + Duration::from_secs(40)));
    assert_eq!(Reach::NotAnswering.next_change(now), None);
}

#[test]
fn an_offline_machine_says_when_this_home_last_reached_it_from_its_daemon_after_a_restart_too() {
    // The daemon's time (kept across
    // restarts) is said before this run has reached it; the later of
    // it and this run's own; nothing from a daemon that keeps none.
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let ago = |secs: u64| Some(now - Duration::from_secs(secs));
    let mut m = Machines::new("laptop".into());
    m.set_local(MachineId::of(&fingerprint(1)), "laptop".into());
    let listed = |last_seen| Machine { last_seen, ..machine("build", 3, Gives::Owner) };
    m.set_dialed(vec![listed(ago(2 * 86_400))]);
    let build = MachineId::of(&fingerprint(3));
    // The app's first dial failed: its client never reached it.
    m.get_mut(&build).unwrap().reach = Reach::Offline { why: "no answer".into(), silent: true, last_seen: None };
    let view = m.get(&build).unwrap();
    assert_eq!(view.meta(now).in_english().unwrap_or_default(), "offline · seen 2 days ago", "the row");
    assert_eq!(view.words(now).in_english(), "offline · seen 2 days ago", "its card in Settings and Jump anywhere");
    assert_eq!(view.detail(now).in_english().as_deref(), Some("seen 2 days ago"), "state's detail");
    // It turns "3 days" a day on, and the window draws then, not before.
    assert_eq!(m.next_change(now), Some(now + Duration::from_secs(86_400)));
    // Each age in the same coarse words.
    for (secs, words) in [
        (5, "offline · seen just now"),
        (200, "offline · seen 3 min ago"),
        (3 * 3600, "offline · seen 3 h ago"),
        (86_400, "offline · seen 1 day ago"),
        (9 * 86_400, "offline · seen 9 days ago"),
    ] {
        m.set_dialed(vec![listed(ago(secs))]);
        assert_eq!(m.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), words, "{secs}");
    }
    // This run heard it later than the daemon's last write: that.
    m.set_dialed(vec![listed(ago(2 * 86_400))]);
    m.get_mut(&build).unwrap().reach = Reach::Offline { why: "gone".into(), silent: false, last_seen: ago(120) };
    assert_eq!(m.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), "offline · seen 2 min ago");
    // And the daemon's when it is the later.
    m.set_dialed(vec![listed(ago(30))]);
    assert_eq!(m.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), "offline · seen just now");
    // Hovered (its buttons and star beside it): the age in short, so
    // the name keeps its room; the card, the tooltip and Jump anywhere
    // keep the words.
    for (secs, short) in [
        (5, "offline · now"),
        (200, "offline · 3m ago"),
        (3 * 3600 + 5, "offline · 3h ago"),
        (86_400, "offline · 1d ago"),
        (2 * 86_400, "offline · 2d ago"),
        (45 * 86_400, "offline · 45d ago"),
    ] {
        m.set_dialed(vec![listed(ago(secs))]);
        m.get_mut(&build).unwrap().reach = Reach::Offline { why: "x".into(), silent: true, last_seen: None };
        assert_eq!(m.get(&build).unwrap().meta_short(now).in_english().unwrap_or_default(), short, "{secs}");
    }
    m.get_mut(&build).unwrap().reach = Reach::NotAnswering;
    assert_eq!(
        m.get(&build).unwrap().meta_short(now).in_english().unwrap_or_default(),
        "not answering",
        "anything else as it is"
    );
    // Answering, or another state: never an age.
    m.get_mut(&build).unwrap().reach = Reach::online(Duration::from_millis(3));
    assert_eq!(m.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), "");
    m.get_mut(&build).unwrap().reach = Reach::NotChecked;
    assert_eq!(m.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), "not checked");
    // No client of this home has reached it: what this run saw, else
    // just "offline", never "never seen".
    m.set_dialed(vec![listed(None)]);
    m.get_mut(&build).unwrap().reach = Reach::Offline { why: "x".into(), silent: true, last_seen: None };
    assert_eq!(m.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), "offline");
    assert_eq!(m.get(&build).unwrap().detail(now), None);
    assert_eq!(m.next_change(now), None);
}

#[test]
fn this_machine_comes_first_then_the_others_in_the_order_added_or_dragged() {
    let mut m = Machines::new("laptop".into());
    m.set_local(MachineId::of(&fingerprint(1)), "laptop".into());
    m.set_dialed(vec![
        machine("studio", 2, Gives::Owner),
        machine("build", 3, Gives::Owner),
        machine("kai-box", 4, Gives::Sessions(Vec::new())),
    ]);
    let names = |m: &Machines| m.owned().map(|m| m.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&m), ["laptop", "studio", "build"]);
    assert_eq!(m.shared().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["kai-box"]);
    // Dragging build above studio: this device's order, kept when the
    // daemon lists them again.
    let build = MachineId::of(&fingerprint(3));
    assert!(m.move_row(&build, 1));
    assert_eq!(names(&m), ["laptop", "build", "studio"]);
    m.set_dialed(vec![machine("studio", 2, Gives::Owner), machine("build", 3, Gives::Owner)]);
    assert_eq!(names(&m), ["laptop", "build", "studio"]);
    assert!(!m.move_row(&build, 0), "this machine stays first");

    // A newly paired local sandbox appears directly under this machine, even
    // ahead of previously ordered remote servers, until manually moved.
    let sandbox = MachineId::of(&fingerprint(5));
    m.set_dialed(vec![
        machine("studio", 2, Gives::Owner),
        machine("build", 3, Gives::Owner),
        machine("Mac Sandbox", 5, Gives::Owner),
    ]);
    m.set_sandbox_id(Some(sandbox.clone()));
    assert_eq!(names(&m), ["laptop", "Mac Sandbox", "build", "studio"]);
    assert!(m.move_row(&sandbox, 3));
    assert_eq!(names(&m), ["laptop", "build", "Mac Sandbox", "studio"]);
}

#[test]
fn the_star_is_this_machine_until_another_is_starred_and_goes_with_its_machine() {
    let mut m = Machines::new("laptop".into());
    m.set_local(MachineId::of(&fingerprint(1)), "laptop".into());
    m.set_dialed(vec![machine("build", 3, Gives::Owner)]);
    assert_eq!(m.starred().name, "laptop");
    let build = MachineId::of(&fingerprint(3));
    m.set_star(&build);
    assert_eq!(m.starred().name, "build");
    m.set_star(&MachineId::of(&fingerprint(1)));
    assert_eq!(m.star, None, "starring this machine is the default");
    m.set_star(&build);
    m.set_dialed(Vec::new());
    assert_eq!(m.starred().name, "laptop", "a machine no longer dialed takes its star with it");
}

#[test]
fn collapsing_a_machine_keeps_its_connection() {
    // A click on its row folds it, and nothing else.
    let mut m = Machines::new("laptop".into());
    m.set_dialed(vec![machine("studio", 2, Gives::Owner), machine("build", 3, Gives::Owner)]);
    let build = MachineId::of(&fingerprint(3));
    let before = m.kept(|_| false);
    assert!(before.contains(&build));
    m.collapsed.insert(build.clone());
    assert_eq!(m.kept(|_| false), before, "collapsed, still kept");
}

/// Direct paths on, as this machine's daemon says unless its networks
/// can't be read.
const ON: yori_client::DirectPaths = yori_client::DirectPaths::On;

#[test]
fn this_machine_is_called_this_machine() {
    let mut m = Machines::new("laptop".into());
    m.set_local(MachineId::of(&fingerprint(1)), "laptop".into());
    m.set_dialed(vec![machine("studio", 2, Gives::Owner)]);
    assert_eq!(m.list[0].label().in_english(), "This machine");
    assert_eq!(m.list[1].label().in_english(), "studio");
    assert_eq!(m.list[0].tooltip(ON).in_english().unwrap_or_default(), "laptop");
    assert_eq!(m.list[0].rail_tooltip(ON).in_english(), "This machine");
}

#[test]
fn a_machine_hover_says_its_path_round_trip_and_version() {
    // No name, no fingerprint, no addresses:
    // its path first.
    let mut m = Machines::new("laptop".into());
    m.set_local(MachineId::of(&fingerprint(1)), "mac-studio".into());
    m.set_dialed(vec![machine("build", 2, Gives::Owner)]);
    let (local, build) = (0, 1);
    // Nothing known yet: no tooltip on the row, the name alone on the rail.
    m.list[build].reach = Reach::Connecting;
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "");
    assert_eq!(m.list[build].rail_tooltip(ON).in_english(), "build");
    // Connected: its path and round trip, then the release with a `v`.
    m.list[build].reach = Reach::online(Duration::from_micros(18_400));
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "direct · 192.0.2.7 · 18 ms");
    m.list[build].build_told.told(Some(super::tests_support::build("0.3.0+dfe7b93.local")), std::time::UNIX_EPOCH);
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "direct · 192.0.2.7 · 18 ms · v0.3.0");
    m.list[build].reach = Reach::online(Duration::from_micros(400));
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "direct · 192.0.2.7 · <1 ms · v0.3.0");
    assert_eq!(m.list[build].rail_tooltip(ON).in_english(), "build · direct · 192.0.2.7 · <1 ms · v0.3.0");
    let path = |path| Reach::Online { rtt: Duration::from_millis(2), path };
    let lan = yori_client::Path::Direct { at: "192.168.1.24:4710".parse().unwrap(), lan: true };
    m.list[build].reach = path(lan);
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "direct · LAN · 2 ms · v0.3.0");
    m.list[build].reach = path(yori_client::Path::Relayed { relay: "relay.example.org".into() });
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "through relay.example.org · 2 ms · v0.3.0");
    // While this machine's networks can't be read, the board says so,
    // and nothing more.
    let off = yori_client::DirectPaths::OffNetworksUnreadable;
    assert_eq!(
        m.list[build].tooltip(off).in_english().unwrap_or_default(),
        "through relay.example.org · 2 ms · direct paths are off"
    );
    m.list[build].reach = path(yori_client::Path::MovingToDirect { relay: "relay.example.org".into() });
    assert_eq!(
        m.list[build].tooltip(ON).in_english().unwrap_or_default(),
        "moving to direct · was through relay.example.org · v0.3.0"
    );
    assert_eq!(m.list[build].reach.word(), "moving");
    // Not answering, not checked: the last version known.
    m.list[build].reach = Reach::NotAnswering;
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "v0.3.0");
    m.list[build].reach = Reach::NotChecked;
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "v0.3.0");
    // Offline, not trusting this machine: the last version, then why.
    m.list[build].reach = Reach::Offline { why: "connection refused".into(), silent: false, last_seen: None };
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "v0.3.0 · connection refused");
    // Just offline, nothing answering at all: no why.
    m.list[build].reach = Reach::Offline { why: "can't reach build (no answer)".into(), silent: true, last_seen: None };
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "v0.3.0");
    m.list[build].reach = Reach::NotTrusted { why: "this key isn't trusted".into() };
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "v0.3.0 · this key isn't trusted");
    m.list[build].build_told = Default::default();
    assert_eq!(m.list[build].tooltip(ON).in_english().unwrap_or_default(), "this key isn't trusted");
    // This machine: its real name and version; the rail, "This machine" first.
    m.list[local].build_told.told(Some(super::tests_support::build("0.3.0+dfe7b93")), std::time::UNIX_EPOCH);
    assert_eq!(m.list[local].tooltip(ON).in_english().unwrap_or_default(), "mac-studio · v0.3.0");
    assert_eq!(m.list[local].rail_tooltip(ON).in_english(), "This machine · v0.3.0");
}

#[test]
fn at_most_32_machines_are_kept_the_starred_ones_with_tabs_then_the_expanded_ones() {
    let mut m = Machines::new("laptop".into());
    m.set_dialed((0..40).map(|i| machine(&format!("m{i}"), 10 + i, Gives::Owner)).collect());
    // Past the 32nd, each started collapsed.
    assert_eq!(m.collapsed.len(), 8);
    assert!(m.is_collapsed(&m.list[33].id) && !m.is_collapsed(&m.list[32].id));
    assert_eq!(m.kept(|_| false).len(), 32);
    // The starred one and one with a tab, both collapsed, come first;
    // the expanded ones fill the rest, in the sidebar's order.
    let (star, tabbed) = (m.list[39].id.clone(), m.list[38].id.clone());
    m.set_star(&star);
    let kept = m.kept(|id| *id == tabbed);
    assert_eq!(kept.len(), 32);
    assert!(kept.contains(&star) && kept.contains(&tabbed));
    assert!(!kept.contains(&m.list[32].id), "the last expanded one gave way");
    // Tabs are kept past the limit.
    let tabbed: Vec<MachineId> = m.list[33..40].iter().map(|v| v.id.clone()).collect();
    assert_eq!(m.kept(|id| tabbed.contains(id)).len(), 32, "7 with tabs, 25 expanded");
    assert_eq!(m.kept(|_| true).len(), 40, "every one with a tab is kept");
    // One expanded past the 32nd stays expanded when the app opens
    // again (this device kept what it knew): only a new one collapses.
    let opened = m.list[33].id.clone();
    m.collapsed.remove(&opened);
    let forty = || (0..40).map(|i| machine(&format!("m{i}"), 10 + i, Gives::Owner)).collect::<Vec<_>>();
    let mut again = Machines::new("laptop".into());
    (again.known, again.collapsed) = (m.known.clone(), m.collapsed.clone());
    again.set_dialed(forty());
    assert!(!again.is_collapsed(&opened));
    assert_eq!(again.collapsed.len(), 7);
    let mut more = forty();
    more.push(machine("new", 99, Gives::Owner));
    again.set_dialed(more);
    assert!(again.is_collapsed(&MachineId::of(&fingerprint(99))), "a new one past the 32nd starts collapsed");
    // A forgotten machine's place in the collapsed set goes with it.
    m.set_dialed(Vec::new());
    assert!(m.collapsed.is_empty() && m.known.is_empty());
}

#[test]
fn a_machine_is_found_by_its_name_or_its_fingerprint() {
    let mut m = Machines::new("laptop".into());
    m.set_dialed(vec![machine("build", 3, Gives::Owner)]);
    let id = MachineId::of(&fingerprint(3));
    assert_eq!(m.find("build").unwrap().id, id);
    assert_eq!(m.find(&id.as_str()[..8]).unwrap().id, id);
    assert!(m.find("studio").is_err());
}

#[test]
fn an_age_reads_in_english_as_the_client_crate_says_it() {
    let now = SystemTime::now();
    for secs in [0, 59, 60, 3599, 3600, 86_399, 86_400, 172_799, 172_800, 900_000] {
        let age = Duration::from_secs(secs);
        assert_eq!(seen(Some(now - age), now).in_english(), Some(yori_client::seen_words(age)), "{secs} s");
    }
}
