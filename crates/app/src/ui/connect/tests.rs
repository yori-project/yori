use super::*;
use crate::model::connect::NearbyMachine;
use crate::model::keymap::{Keymap, Platform};
use crate::model::theme::Theme;
use crate::ui::terminal::Terminals;
use yori_client::Fingerprint;

/// The window the scenarios' apps open in.
const WINDOW: (f32, f32) = (960.0, 640.0);

/// A workspace whose daemon has told of these machines waiting nearby.
fn waiting(names: &[&str]) -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Other), None, "laptop".into(), None);
    let machine = |name: &&str| NearbyMachine {
        name: name.to_string(),
        fingerprint: Fingerprint::parse("7a1e03c95bd2e640").unwrap(),
        addresses: vec!["127.0.0.1:4710".into()],
    };
    w.connect.nearby.found = Some(Ok(names.iter().map(machine).collect()));
    w.connect.nearby.told = true;
    w
}

/// Add a machine's card over a window of `size`.
fn card(w: &Workspace, size: (f32, f32)) -> Scene {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Other,
        focused: true,
        hover: None,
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
    let mut s = Scene { size, ..Scene::default() };
    draw(&mut s, w, &look, &mut Fonts::bundled());
    s
}

/// The names of the machines nearby listed with Add.
fn listed(s: &Scene) -> Vec<&str> {
    s.hits.iter().filter(|h| matches!(h.target, Target::Connect(Hit::Pair(_)))).map(|h| h.label.text()).collect()
}

/// Where the card ends.
fn card_foot(s: &Scene) -> f32 {
    s.hits.iter().find(|h| h.target == Target::Connect(Hit::Card)).unwrap().rect.bottom()
}

/// The line counting the machines not listed, if there is one.
fn counted(s: &Scene) -> Option<&str> {
    s.items.iter().find_map(|i| match i {
        Item::Text { text, .. } if text.text().ends_with("more nearby") => Some(text.text()),
        _ => None,
    })
}

#[test]
fn machines_nearby_get_the_room_the_rest_of_the_list_leaves_in_the_window() {
    let s = card(&waiting(&["studio", "build"]), WINDOW);
    assert_eq!(listed(&s), ["Add studio", "Add build"]);
    assert_eq!(counted(&s), None);
    assert!(card_foot(&s) <= WINDOW.1 - MARGIN, "the card ends at {}", card_foot(&s));
}

#[test]
fn machines_past_the_room_are_counted_and_the_card_stays_in_the_window() {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    for height in [WINDOW.1, 900.0] {
        let s = card(&waiting(&names), (WINDOW.0, height));
        let shown = listed(&s).len();
        assert!((1..names.len()).contains(&shown), "{shown} listed in {height} px");
        assert_eq!(counted(&s), Some(format!("and {} more nearby", names.len() - shown).as_str()));
        assert!(card_foot(&s) <= height - MARGIN, "the card ends at {} in {height} px", card_foot(&s));
    }
}

#[test]
fn a_window_too_short_for_any_row_still_lists_one_machine() {
    let s = card(&waiting(&["studio", "build"]), (WINDOW.0, 400.0));
    assert_eq!(listed(&s), ["Add studio"]);
    assert_eq!(counted(&s), Some("and 1 more nearby"));
}

#[test]
fn a_machine_this_home_paired_is_listed_after_the_others_saying_paired_with_no_add() {
    let mut w = waiting(&[]);
    let near = |name: &str, n: u8| NearbyMachine {
        name: name.into(),
        fingerprint: crate::model::machines::tests_support::fingerprint(n),
        addresses: vec!["127.0.0.1:4710".into()],
    };
    w.on_machines(vec![yori_client::Machine {
        name: "studio".into(),
        fingerprint: crate::model::machines::tests_support::fingerprint(2),
        addresses: vec!["127.0.0.1:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }]);
    w.connect.nearby.found = Some(Ok(vec![near("studio", 2), near("build", 3)]));
    let s = card(&w, WINDOW);
    assert_eq!(listed(&s), ["Add build"]);
    let said = |t: &str| {
        s.items.iter().find_map(|i| match i {
            Item::Text { text, x, baseline, colour, .. } if text.text() == t => Some((*x, *baseline, *colour)),
            _ => None,
        })
    };
    let (build, studio) = (said("build").unwrap(), said("studio").unwrap());
    let paired = said("paired").expect("studio's row says paired");
    assert!(build.1 < studio.1, "build's row comes first");
    assert!(paired.0 > studio.0 && paired.1 > build.1 + ROW / 2.0, "paired is at the end of studio's row");
    assert_eq!(paired.2, Theme::dark().ui.label, "in the board's muted text");
}

/// A pairing of `kind` at its code, not yet answered here, the other
/// side's person having said yes or not.
fn at_its_code(kind: PairKind, peer_said_yes: bool) -> Workspace {
    let mut w = waiting(&[]);
    let fingerprint = Fingerprint::parse("7a1e03c95bd2e640").unwrap();
    let stage = Stage::Code {
        peer: "build".into(),
        fingerprint,
        code: "482 · 913".into(),
        lets_in: crate::language::Said::AsSent("This machine will be able to run anything on build as bob.".into()),
        answered: None,
        peer_said_yes,
    };
    w.connect.pairing = Some(crate::model::connect::Pairing { id: 1, kind, stage, note: None });
    w
}

/// Where "They match" and "They don't" are drawn.
fn answers(s: &Scene) -> Vec<Rect> {
    s.hits.iter().filter(|h| matches!(h.target, Target::Connect(Hit::Answer(_)))).map(|h| h.rect).collect()
}

#[test]
fn the_answers_stay_put_when_the_other_side_says_yes() {
    let fingerprint = Fingerprint::parse("7a1e03c95bd2e640").unwrap();
    let kinds = [
        PairKind::With { name: "build".into(), fingerprint },
        PairKind::Anywhere { relay: "relay.example.org".into() },
    ];
    for kind in kinds {
        let before = card(&at_its_code(kind.clone(), false), WINDOW);
        let after = card(&at_its_code(kind.clone(), true), WINDOW);
        let said =
            after.items.iter().any(|i| matches!(i, Item::Text { text, .. } if text.text() == "build says they match."));
        assert!(said, "{kind:?}: the other side's yes is shown");
        assert_eq!(answers(&before).len(), 2, "{kind:?}");
        // A click aimed at an answer as the yes comes lands on it.
        assert_eq!(answers(&before), answers(&after), "{kind:?}: the answers moved");
    }
}
