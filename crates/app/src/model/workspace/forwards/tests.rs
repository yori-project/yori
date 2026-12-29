use super::super::tests::{connected_one, far_shell, with_machines};
use super::*;
use crate::language::InEnglish as _;
use crate::model::forwards::tests::forward;
use crate::model::jump::{Forwarding, Target};
use crate::model::machines::tests_support::fingerprint;

fn opens(effects: &[Effect]) -> Vec<(MachineId, u16, Asker)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Forwards(ForwardsEffect::Open { machine, port, asker }) => {
                Some((machine.clone(), *port, asker.clone()))
            }
            _ => None,
        })
        .collect()
}

fn browsed(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::SystemOpen(SystemOpen::Page(url)) => Some(url.clone()),
            _ => None,
        })
        .collect()
}

fn forwarded(port: u16, local: u16, elsewhere: Option<&str>) -> Result<Forwarded, Said> {
    Ok(Forwarded { forward: forward(port, local), elsewhere: elsewhere.map(str::to_string) })
}

fn opened(w: &mut Workspace, machine: &MachineId, port: u16, asker: Asker, result: Result<Forwarded, Said>) {
    w.on_forwards(ForwardsNotice::Opened { machine: machine.clone(), port, asker, result });
}

#[test]
fn a_chip_on_another_machines_pane_opens_the_browser_at_its_forward() {
    let (mut w, build, pane) = far_shell(3);
    w.open_links_in = crate::model::settings::LinkBrowser::System;
    w.open_port(pane, 3000).unwrap();
    assert_eq!(opens(&w.take_effects()), [(build.clone(), 3000, Asker::Chip(pane))]);
    opened(&mut w, &build, 3000, Asker::Chip(pane), forwarded(3000, 3000, None));
    assert_eq!(browsed(&w.take_effects()), ["http://localhost:3000"]);
    assert_eq!(w.footer(), None);

    // Taken here: the daemon says where it listens instead, and why.
    let why = "port 3000 is taken here: in use";
    opened(&mut w, &build, 3000, Asker::Chip(pane), forwarded(3000, 3001, Some(why)));
    assert_eq!(browsed(&w.take_effects()), ["http://localhost:3001"]);
    assert_eq!(w.footer_says().as_deref(), Some(why));

    // Refused: the daemon's words on the pane's bar, and no page.
    opened(&mut w, &build, 4000, Asker::Chip(pane), Err("nothing listens on build:4000".into()));
    assert!(browsed(&w.take_effects()).is_empty());
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("nothing listens on build:4000"));
}

#[test]
fn a_chip_on_this_machines_pane_opens_the_port_here_with_no_forward() {
    let (mut w, pane) = connected_one();
    w.open_links_in = crate::model::settings::LinkBrowser::System;
    w.take_effects();
    w.open_port(pane, 5173).unwrap();
    let effects = w.take_effects();
    assert!(opens(&effects).is_empty());
    assert_eq!(browsed(&effects), ["http://localhost:5173"]);
}

#[test]
fn a_link_to_another_owned_machines_loopback_opens_through_a_forward_keeping_the_rest() {
    let (mut w, build, pane) = far_shell(3);
    w.open_links_in = LinkBrowser::System;
    let target = "http://localhost:3000/guide/start?lang=en#top";
    assert_eq!(w.open_link(pane, target), LinkAction::Forwarded);
    let link = LoopbackLink::parse(target).unwrap();
    assert_eq!(opens(&w.take_effects()), [(build.clone(), 3000, Asker::Link(pane, link.clone()))]);
    opened(&mut w, &build, 3000, Asker::Link(pane, link), forwarded(3000, 3001, None));
    assert_eq!(browsed(&w.take_effects()), ["http://localhost:3001/guide/start?lang=en#top"]);

    // With open_links_in = System, any other link and local links hand off to System.
    assert_eq!(w.open_link(pane, "https://example.com/docs"), LinkAction::System);
    let (mut here, local_pane) = connected_one();
    here.open_links_in = LinkBrowser::System;
    assert_eq!(here.open_link(local_pane, target), LinkAction::System);
    assert!(opens(&w.take_effects()).is_empty() && opens(&here.take_effects()).is_empty());
}

#[test]
fn a_link_to_a_file_of_no_machine_of_the_panes_never_reaches_this_devices_opener() {
    let (mut here, pane) = connected_one();
    for target in ["file://otherhost/etc/hosts", "FILE://otherhost/etc/hosts", "file:/etc/hosts"] {
        here.win_mut().message = None;
        assert_eq!(here.open_link(pane, target), LinkAction::Refused, "{target}");
        assert_eq!(here.win().message.as_ref().unwrap().in_english(), format!("no file at {target}"));
    }
}

#[test]
fn a_link_in_a_pane_of_a_machine_shared_with_you_opens_as_it_is() {
    // Kai-box only shares a session with this home: its ports aren't this
    // home's to forward, so a link to its loopback opens as written.
    let (mut w, _, pane) = far_shell(3);
    w.open_links_in = LinkBrowser::System;
    let kai = MachineId::of(&fingerprint(4));
    assert!(w.machines.get(&kai).unwrap().is_shared());
    w.panes.get_mut(&pane).unwrap().machine = kai;
    assert_eq!(w.open_link(pane, "http://localhost:3000/"), LinkAction::System);
    assert!(opens(&w.take_effects()).is_empty());
}

#[test]
fn the_card_takes_a_port_by_number_and_says_what_came_of_it() {
    let (mut w, build, _) = with_machines();
    w.forward_from_card(&build).unwrap();
    let typing = w.machine_settings.typing.clone().unwrap();
    assert_eq!((typing.field, typing.text.as_str()), (CardField::Forward, ""));
    w.type_card_text("30a");
    assert!(w.apply_card_field().is_err());
    assert_eq!(
        w.machine_settings.cards[&build].forward.as_ref().map(|s| (s.text.in_english(), s.refused)),
        Some(("\"30a\" isn't a port: a port is a number from 1 to 65535".to_string(), true))
    );
    assert!(opens(&w.take_effects()).is_empty());

    w.leave_card_field();
    w.forward_from_card(&build).unwrap();
    w.type_card_text("3000");
    w.apply_card_field().unwrap();
    assert_eq!(opens(&w.take_effects()), [(build.clone(), 3000, Asker::Card)]);
    assert!(w.machine_settings.typing.as_ref().is_some_and(|t| t.saving));
    // Refused: the card says why, and the field keeps the keyboard and
    // the text, to fix or send again.
    opened(&mut w, &build, 3000, Asker::Card, Err("nothing listens on build:3000".into()));
    let typing = w.machine_settings.typing.clone().unwrap();
    assert_eq!((typing.text.as_str(), typing.saving), ("3000", false));
    let said = w.machine_settings.cards[&build].forward.clone().unwrap();
    assert_eq!((said.text.in_english().as_str(), said.refused), ("nothing listens on build:3000", true));
    // Sent again and forwarded: the field gives the keyboard back, the
    // card says where, and no page opens.
    w.apply_card_field().unwrap();
    assert_eq!(opens(&w.take_effects()), [(build.clone(), 3000, Asker::Card)]);
    opened(&mut w, &build, 3000, Asker::Card, forwarded(3000, 3001, None));
    assert_eq!(w.machine_settings.typing, None);
    let said = w.machine_settings.cards[&build].forward.clone().unwrap();
    assert_eq!((said.text.in_english().as_str(), said.refused), ("Forwarded 3000 to localhost:3001", false));
    assert!(browsed(&w.take_effects()).is_empty());

    // This machine's own ports need none, and a machine that only
    // shares sessions has no forwards on its card.
    let local = w.machines.local_id().clone();
    assert_eq!(
        w.forward_from_card(&local).in_english(),
        Err("this machine's ports need no forward: they are here already".into())
    );
    let kai = MachineId::of(&fingerprint(4));
    assert_eq!(
        w.forward_from_card(&kai).in_english(),
        Err("kai-box only shares sessions: its card has no forwards".into())
    );
}

#[test]
fn the_forward_commands_ask_by_machine_and_port() {
    let (mut w, build, _) = with_machines();
    w.run(Command::ForwardOpen, &["build".into(), "3000".into()]).unwrap();
    assert_eq!(opens(&w.take_effects()), [(build.clone(), 3000, Asker::Command)]);
    w.run(Command::ForwardStop, &["build".into(), "3000".into()]).unwrap();
    let stop = ForwardsEffect::Stop { machine: build.clone(), port: 3000, asker: Asker::Command };
    assert_eq!(w.take_effects(), [Effect::Forwards(stop)]);
    // With only the machine, its card takes the port.
    w.run(Command::ForwardOpen, &["build".into()]).unwrap();
    assert_eq!(
        w.machine_settings.typing.as_ref().map(|t| (t.machine.clone(), t.field)),
        Some((build.clone(), CardField::Forward))
    );
    assert_eq!(w.machine_settings.reveal.as_ref(), Some(&build));
    // Refusals go to the footer.
    w.on_forwards(ForwardsNotice::Stopped {
        machine: build.clone(),
        port: 3000,
        asker: Asker::Command,
        result: Err("build:3000 isn't forwarded".into()),
    });
    assert_eq!(w.footer_says().as_deref(), Some("build:3000 isn't forwarded"));
    assert_eq!(
        w.run(Command::ForwardStop, &["build".into()]).in_english(),
        Err("use it as `forward.stop <machine> <port>`".into())
    );
    assert_eq!(
        w.run(Command::ForwardOpen, &["build".into(), "http".into()]).in_english(),
        Err("\"http\" isn't a port: a port is a number from 1 to 65535".into())
    );
}

#[test]
fn forward_open_with_no_port_refuses_a_card_with_no_forwards_before_settings_open() {
    let (mut w, _, _) = with_machines();
    w.take_effects();
    for (machine, why) in [
        ("laptop", "this machine's ports need no forward: they are here already"),
        ("kai-box", "kai-box only shares sessions: its card has no forwards"),
    ] {
        assert_eq!(w.run(Command::ForwardOpen, &[machine.into()]).in_english(), Err(why.into()), "{machine}");
        assert!(!w.settings_shown(), "{machine}: settings stay closed");
        assert_eq!(w.machine_settings.typing, None, "{machine}");
        assert_eq!(w.take_effects(), [], "{machine}: nothing asked");
    }
}

#[test]
fn the_forwards_told_are_listed_and_jump_anywhere_offers_them() {
    let (mut w, build, kai) = with_machines();
    w.on_forwards(ForwardsNotice::Told(Some(vec![forward(3000, 3001)])));
    assert_eq!(w.machines.forwards.list(), [forward(3000, 3001)]);
    let items = w.jump_items();
    let forwards: Vec<(&Target, String)> = items
        .iter()
        .filter(|i| matches!(i.target, Target::Forward(_)))
        .map(|i| (&i.target, i.title.in_english()))
        .collect();
    let stop = Target::Forward(Forwarding::Stop { machine: build.as_str().into(), port: 3000 });
    let open = Target::Forward(Forwarding::Open { machine: build.as_str().into() });
    assert_eq!(forwards, [(&open, "Forward a port of build…".into()), (&stop, "Stop forwarding build:3000".into())]);
    assert!(!items.iter().any(|i| i.target == Target::Forward(Forwarding::Open { machine: kai.as_str().into() })));
    assert_eq!(stop.as_command(), Some((Command::ForwardStop, vec![build.as_str().to_string(), "3000".into()])));

    // The card's Open opens its page here; Stop asks the daemon.
    w.open_links_in = crate::model::settings::LinkBrowser::System;
    w.take_effects();
    w.open_forward_page(&build, 3000).unwrap();
    assert_eq!(browsed(&w.take_effects()), ["http://localhost:3001"]);
    assert_eq!(w.open_forward_page(&build, 4000).in_english(), Err("that forward has stopped".into()));
}

/// Build's `far` listed again with its terminal listening on `ports`.
fn far_listens_on(w: &mut Workspace, build: &MachineId, ports: &[u16]) {
    let mut far = super::super::tests::terminal("far", yori_client::TerminalState::Running);
    far.terminals[0].ports = ports
        .iter()
        .flat_map(|p| ["127.0.0.1", "::1"].map(|a| yori_client::Port::at(*p, a.parse().unwrap())))
        .collect();
    w.on_machine_sessions(build, vec![far]);
}

fn chips(w: &Workspace, pane: PaneId) -> Vec<String> {
    crate::model::panebar::bar(w, &w.seen_pane(pane).unwrap()).ports.iter().map(|c| c.text()).collect()
}

#[test]
fn an_owned_machines_pane_shows_a_chip_per_port_saying_where_its_forward_listens() {
    let (mut w, build, pane) = far_shell(3);
    far_listens_on(&mut w, &build, &[3000]);
    assert_eq!(chips(&w, pane), ["3000 ↗"], "a port listened at twice is one chip");
    w.on_forwards(ForwardsNotice::Told(Some(vec![forward(3000, 3001)])));
    assert_eq!(chips(&w, pane), ["3000 → 3001 ↗"]);
    w.on_forwards(ForwardsNotice::Told(Some(vec![forward(3000, 3000)])));
    assert_eq!(chips(&w, pane), ["3000 ↗"], "the same port here is said once");
    far_listens_on(&mut w, &build, &[]);
    assert!(chips(&w, pane).is_empty(), "a server that stops takes its chip");
}

#[test]
fn a_pane_of_a_machine_shared_with_you_shows_no_chips() {
    let (mut w, build, pane) = far_shell(3);
    far_listens_on(&mut w, &build, &[3000]);
    w.panes.get_mut(&pane).unwrap().machine = MachineId::of(&fingerprint(4));
    assert!(chips(&w, pane).is_empty());
}

#[test]
fn past_two_ports_more_opens_a_menu_of_the_rest_each_opening_as_its_chip() {
    use crate::model::workspace::PaneMenuAction;
    let (mut w, build, pane) = far_shell(3);
    far_listens_on(&mut w, &build, &[3000, 5173, 8080]);
    let bar = crate::model::panebar::bar(&w, &w.seen_pane(pane).unwrap());
    assert_eq!(crate::model::panebar::ports::more_text(&bar.ports).as_deref(), Some("+2"));
    w.forwards_click(Hit::MorePorts(pane), (40.0, 30.0)).unwrap();
    let rows: Vec<(String, String)> =
        w.pane_menu_items().iter().map(|i| (i.action.label().in_english(), i.name.in_english())).collect();
    let row = |text: &str, name: &str| (text.to_string(), name.to_string());
    assert_eq!(rows, [row("5173 ↗", "Open port 5173 of build"), row("8080 ↗", "Open port 8080 of build")]);
    let picked = w.pane_menu_pick(Some(1)).unwrap();
    assert_eq!(
        picked,
        PaneMenuAction::OpenPort(crate::model::panebar::ports::PortChip { port: 8080, local: None, program: None })
    );
    assert!(w.win().pane_menu.is_none());
}

/// What the app shows of build's forwards: the card's rows (as it lists
/// them), the pane's chips and Jump anywhere's Stop items.
fn shown(w: &Workspace, build: &MachineId, pane: PaneId) -> (Vec<String>, Vec<String>, Vec<String>) {
    let card = w.machines.forwards.of_machine(build).map(crate::model::forwards::forward_text).collect();
    let stops =
        w.jump_items().into_iter().map(|i| i.title.in_english()).filter(|t| t.starts_with("Stop forwarding")).collect();
    (card, chips(w, pane), stops)
}

#[test]
fn a_daemon_that_stops_takes_its_forwards_from_the_app_and_the_next_shows_its_own() {
    let (mut w, build, pane) = far_shell(3);
    far_listens_on(&mut w, &build, &[3000]);
    w.on_forwards(ForwardsNotice::Told(Some(vec![forward(3000, 3001)])));
    let held = (
        vec!["3000 → localhost:3001".to_string()],
        vec!["3000 → 3001 ↗".to_string()],
        vec!["Stop forwarding build:3000".to_string()],
    );
    assert_eq!(shown(&w, &build, pane), held);
    // Stopped: none is told, so the card, the chip and Jump anywhere show
    // none; the port still listens on build, so its chip stays, plain.
    w.on_forwards(ForwardsNotice::Told(None));
    assert_eq!(shown(&w, &build, pane), (vec![], vec!["3000 ↗".to_string()], vec![]));
    // The next daemon tells its own.
    w.on_forwards(ForwardsNotice::Told(Some(vec![forward(3000, 3002)])));
    let next = (
        vec!["3000 → localhost:3002".to_string()],
        vec!["3000 → 3002 ↗".to_string()],
        vec!["Stop forwarding build:3000".to_string()],
    );
    assert_eq!(shown(&w, &build, pane), next);
}

#[test]
fn open_jump_anywhere_refreshes_when_forwards_told_changes() {
    let (mut w, _, _) = with_machines();
    w.run(Command::Jump, &[]).unwrap();
    let recent = w.recent.clone();
    w.win_mut().jump.as_mut().unwrap().type_text("Stop forwarding", &recent);
    let results = |w: &Workspace| -> Vec<String> {
        let j = w.win().jump.as_ref().unwrap();
        (0..j.results.len()).filter_map(|i| j.result(i)).map(|item| item.title.text().to_string()).collect()
    };
    assert!(results(&w).is_empty());

    w.on_forwards(ForwardsNotice::Told(Some(vec![forward(3000, 3001)])));
    assert_eq!(results(&w), ["Stop forwarding build:3000"]);

    w.on_forwards(ForwardsNotice::Told(None));
    assert!(results(&w).is_empty());
}

#[test]
fn the_ports_menu_clamps_selection_when_ports_shrink_and_closes_when_none_overflow() {
    use crate::model::panebar::ports::PortChip;
    use crate::model::workspace::PaneMenuAction;

    let (mut w, build, pane) = far_shell(3);
    far_listens_on(&mut w, &build, &[3000, 4000, 5173, 8080]);
    w.forwards_click(Hit::MorePorts(pane), (40.0, 30.0)).unwrap();
    // 4000, 5173, 8080 in menu; step up wraps to the last row (index 2).
    w.pane_menu_step(-1);
    assert_eq!(w.win().pane_menu.as_ref().unwrap().selected_index(&w.pane_menu_items()), Some(2));

    // Drop one port: 4000 and 5173 stay; selection clamps to 1 so Enter picks 5173.
    far_listens_on(&mut w, &build, &[3000, 4000, 5173]);
    assert_eq!(w.win().pane_menu.as_ref().unwrap().selected_index(&w.pane_menu_items()), Some(1));
    assert_eq!(
        w.pane_menu_pick(None),
        Some(PaneMenuAction::OpenPort(PortChip { port: 5173, local: None, program: None }))
    );

    // Re-open with 3 ports, then drop to <= 2: menu closes.
    w.forwards_click(Hit::MorePorts(pane), (40.0, 30.0)).unwrap();
    assert!(w.win().pane_menu.is_some());
    far_listens_on(&mut w, &build, &[3000, 4000]);
    assert!(w.win().pane_menu.is_none());

    // Re-open with 3 ports, then close the pane: menu closes.
    far_listens_on(&mut w, &build, &[3000, 4000, 5173]);
    w.forwards_click(Hit::MorePorts(pane), (40.0, 30.0)).unwrap();
    assert!(w.win().pane_menu.is_some());
    w.on_machine_sessions(&build, vec![]);
    assert!(w.win().pane_menu.is_none());
}

#[test]
fn card_forward_and_stop_answers_for_a_removed_machine_leave_no_ghost_card() {
    let (mut w, build, _) = with_machines();
    w.on_machines(vec![]);
    assert!(!w.machine_settings.cards.contains_key(&build));

    opened(&mut w, &build, 3000, Asker::Card, forwarded(3000, 3000, None));
    assert!(!w.machine_settings.cards.contains_key(&build));
    opened(&mut w, &build, 3000, Asker::Card, Err("gone".into()));
    assert!(!w.machine_settings.cards.contains_key(&build));

    w.on_forwards(ForwardsNotice::Stopped { machine: build.clone(), port: 3000, asker: Asker::Card, result: Ok(()) });
    assert!(!w.machine_settings.cards.contains_key(&build));
    w.on_forwards(ForwardsNotice::Stopped {
        machine: build.clone(),
        port: 3000,
        asker: Asker::Card,
        result: Err("gone".into()),
    });
    assert!(!w.machine_settings.cards.contains_key(&build));
    assert_eq!(w.footer(), None);
}
