use crate::model::blocks::MACHINES;
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::{MachineId, Reach, tests_support::fingerprint};
use crate::model::theme::Theme;
use crate::model::workspace::{SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN, Workspace};
use crate::ui::scene::{Item, Look, Scene, Target, build, geometry};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
use std::time::{Duration, SystemTime};

/// This machine and old-laptop, an Owner reached three minutes ago and
/// offline now, in a sidebar `width` wide.
fn with_old_laptop_offline(width: f32) -> (Workspace, MachineId) {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.on_this_machine(MachineId::of(&fingerprint(1)), "laptop".into());
    w.on_connected();
    w.on_machines(vec![yori_client::Machine {
        name: "old-laptop".into(),
        fingerprint: fingerprint(3),
        addresses: vec!["10.0.0.3:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: Some(SystemTime::now() - Duration::from_secs(180)),
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }]);
    let id = MachineId::of(&fingerprint(3));
    w.on_machine_reach(&id, Reach::Offline { why: "no answer".into(), silent: true, last_seen: None });
    w.size_node(&"sidebar".into(), width);
    (w, id)
}

/// The window drawn, the pointer over `hover`.
fn drawn(w: &mut Workspace, hover: Option<Target>) -> Scene {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    w.set_geometry(geometry(w, &theme, (8.0, 20.0)));
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    build(w, &look, &mut Fonts::bundled())
}

#[test]
fn an_offline_machines_row_draws_its_name_whole_at_the_default_and_least_sidebar() {
    for width in [SIDEBAR_DEFAULT, SIDEBAR_MIN] {
        let (mut w, id) = with_old_laptop_offline(width);
        for hover in [None, Some(Target::Machine(id.clone()))] {
            let s = drawn(&mut w, hover.clone());
            let row = s.machine_rows.iter().find(|r| r.machine == id).expect("old-laptop's row drawn");
            assert_eq!(row.name, "old-laptop", "{width} px, hovered {}: {row:?}", hover.is_some());
            let tip = s.hits.iter().find(|h| h.target == Target::Machine(id.clone())).unwrap().label.clone();
            // What the row has no room to say, its tooltip does.
            if row.words.is_empty() || row.words == "offline" {
                assert!(tip.text().starts_with("offline · seen 3 min ago"), "{width} px: {tip:?}");
            } else {
                assert!(row.words.starts_with("offline · "), "{width} px: {row:?}");
            }
        }
    }
}

/// This machine, in a window 400 high, listing `api` with twenty
/// terminals, kai watching the first: each terminal's row draws him.
fn api_with_kai() -> Workspace {
    use yori_client::{Member, MemberId, Role, Session, SessionId, Size, Terminal, TerminalId, TerminalState};
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.on_this_machine(MachineId::of(&fingerprint(1)), "box".into());
    w.on_connected();
    w.win_mut().window = (1000.0, 400.0);
    let kai = Member {
        id: MemberId::for_tests(2),
        name: "kai".into(),
        fingerprint: Some(fingerprint(2)),
        role: Role::Editor,
        is_you: false,
        counted_as: None,
        this_connection: false,
    };
    let terminal = |n: usize| Terminal {
        id: TerminalId::new(format!("t{n}")),
        session: SessionId::new("api"),
        name: format!("t{n}"),
        folder: None,
        command: "sh".into(),
        title: None,
        size: Size::new(80, 24),
        state: TerminalState::Running,
        driver: None,
        watchers: if n == 0 { vec![kai.clone()] } else { Vec::new() },
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    };
    w.on_sessions(vec![Session {
        id: SessionId::new("api"),
        name: "api".into(),
        terminals: (0..20).map(terminal).collect(),
        structure: Default::default(),
        role: Role::Owner,
        shared: true,
    }]);
    w
}

/// Kai's avatar on terminal `n`'s row.
fn kai_on(n: usize) -> crate::model::person_card::Place {
    use crate::model::person_card::{Place, SidebarRow};
    let row = SidebarRow { terminal: Some(yori_client::TerminalId::new(format!("t{n}"))), pin: None };
    Place::Session {
        machine: MachineId::of(&fingerprint(1)),
        session: yori_client::SessionId::new("api"),
        row,
        key: fingerprint(2),
    }
}

#[test]
fn a_card_from_a_terminals_row_is_drawn_there_and_goes_once_that_row_scrolls_away() {
    let mut w = api_with_kai();
    // Where kai's avatar on terminal `n`'s row shows: a hit clipped to
    // nothing shows nowhere.
    let hit_of =
        |s: &Scene, n| s.hits.iter().find(|h| h.target == Target::Person(kai_on(n)) && h.rect.h > 0.0).map(|h| h.rect);
    let s = drawn(&mut w, None);
    let (first, second) = (hit_of(&s, 0).expect("kai on t0's row"), hit_of(&s, 1).expect("kai on t1's row"));
    assert!(second.y > first.y);
    w.open_person(kai_on(1));
    let s = drawn(&mut w, None);
    assert!(!s.person_card_lost);
    let card = s.hits.iter().find(|h| h.target == Target::PersonCard(crate::model::person_card::Hit::Card)).unwrap();
    assert_eq!(card.rect.y, second.bottom() + 6.0, "under t1's avatar, not t0's");
    // t1's avatar scrolled out of view (its row's foot still in it) while
    // t3's still draws kai: gone.
    w.win_mut().scroll_to("machines", 3.0 * 30.0);
    let s = drawn(&mut w, None);
    assert!(hit_of(&s, 1).is_none() && hit_of(&s, 3).is_some(), "t1 out of view, t3 in");
    assert!(s.person_card_lost, "the card goes with the row it was opened from");
}

#[test]
fn the_rows_stop_over_the_note_however_many_lines_it_takes() {
    let (mut w, _) = with_old_laptop_offline(SIDEBAR_DEFAULT);
    w.machines.direct_paths = yori_client::DirectPaths::OffNetworksUnreadable;
    let mut fonts = Fonts::bundled();
    let mut lines = Vec::new();
    for width in [SIDEBAR_MIN, SIDEBAR_MAX] {
        w.size_node(&"sidebar".into(), width);
        super::note::measure(&mut w, 13.0, &mut fonts);
        lines.push(w.win().note_lines);
        let rows_foot = w.places().spot(MACHINES).unwrap().content.bottom();
        let note_top = drawn(&mut w, None)
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { baseline, text, .. } if text.text().starts_with("Direct") => Some(*baseline),
                _ => None,
            })
            .fold(f32::INFINITY, f32::min);
        // Its first line stands 10 px in, and at least 8 px tall.
        let note_top = note_top - 18.0;
        assert!(rows_foot <= note_top, "{width}: {rows_foot} over {note_top}");
    }
    assert!(lines[0] > lines[1], "a narrower note is taller: {lines:?}");
}
