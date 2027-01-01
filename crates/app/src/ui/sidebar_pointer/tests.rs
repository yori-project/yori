//! The sidebar drawn and used wherever a tree puts it: Yori's own, and one
//! with the sidebar at the right and the agents over the machines.

mod other_layouts;

use super::*;
use crate::model::blocks::{AGENTS, LookNumbers, MACHINES, Node, SIDEBAR, mirrored};
use crate::model::keymap::Platform;
use crate::model::layout::Rect;
use crate::model::layouts::yoris_tree;
use crate::model::machines::{MachineId, tests_support::fingerprint};
use crate::model::sidebar;
use crate::model::theme::Theme;
use crate::model::workspace::tests::{T, connected, terminal};
use crate::ui::scene::{Item, Look, Scene, Target, build, geometry};
use crate::ui::sidebar_drop::folder_at;
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
use yori_client::{Agent, AgentState, Session, TerminalState};

const WINDOW: (f32, f32) = (1000.0, 500.0);
/// Further than any list here scrolls.
const FAR: f32 = 10_000.0;

/// Two machines and thirty sessions, every other one an agent's: more than
/// either list has room for.
fn window(tree: Node) -> T {
    let mut w = connected(None, sessions());
    w.on_machines(vec![yori_client::Machine {
        name: "build".into(),
        fingerprint: fingerprint(3),
        addresses: vec!["192.0.2.7:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }]);
    w.win_mut().quick_start = None;
    w.set_window(WINDOW, None);
    w.layouts.yoris = tree.into();
    w
}

fn sessions() -> Vec<Session> {
    let session = |n: usize| {
        let mut session = terminal(&format!("job{n}"), TerminalState::Running);
        session.terminals[0].agent = n.is_multiple_of(2).then(|| working(n));
        session
    };
    (0..30).map(session).collect()
}

fn working(n: usize) -> Agent {
    Agent {
        state: AgentState::Working,
        needs: None,
        app: Some("bot".into()),
        title: Some(format!("Job {n}")),
        msg: None,
        progress: None,
        turn: 1,
        held_when_heard: std::time::Duration::from_secs(150),
        heard: std::time::Instant::now(),
        seen: 0,
        asked_at: None,
        moved_since_asked: false,
    }
}

fn both_trees() -> [(&'static str, Node); 2] {
    let look = LookNumbers::default();
    [("yori", yoris_tree(&look)), ("mirrored", mirrored(&look))]
}

fn drawn(w: &mut T) -> Scene {
    let theme = Theme::dark();
    let measured = geometry(w, &theme, (8.0, 20.0));
    w.set_geometry(measured);
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &Terminals::default(),
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    build(w, &look, &mut Fonts::bundled())
}

fn slot(scene: &Scene, id: &str) -> Rect {
    scene.places.spot(id).unwrap().slot
}

fn middle(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

/// The list a row's target is in, if it is one of a row's.
fn list_of(target: &Target) -> Option<&'static str> {
    match target {
        Target::Machine(_) | Target::Session { .. } | Target::SessionTerminal { .. } => Some(MACHINES),
        Target::Agent { .. } => Some(AGENTS),
        _ => None,
    }
}

fn within(rect: Rect, slot: Rect) -> bool {
    rect.x >= slot.x && rect.right() <= slot.right() && rect.y >= slot.y && rect.bottom() <= slot.bottom()
}

/// The list whose row says `words`: a terminal's name, or an agent's title.
fn list_saying(words: &str) -> Option<&'static str> {
    let agent = words.starts_with("Job ").then_some(AGENTS);
    agent.or(words.starts_with("job").then_some(MACHINES))
}

/// Whether `later` paints over all of a line of text at `(x, baseline)`.
fn painted_over(later: &[Item], (x, baseline): (f32, f32)) -> bool {
    later.iter().any(|item| {
        matches!(item, Item::Rect { rect, fill, .. } if fill.a == 0xFF && rect.contains(x, baseline)
            && rect.contains(x, baseline - 4.0))
    })
}

#[test]
fn a_row_is_clicked_only_in_its_lists_slot_however_far_it_is_scrolled() {
    for (tree_name, tree) in both_trees() {
        for scroll in [0.0, 70.0, FAR] {
            let mut w = window(tree.clone());
            w.scroll_list(&MACHINES.into(), scroll);
            w.scroll_list(&AGENTS.into(), scroll);
            let s = drawn(&mut w);
            let mut seen = [0, 0];
            for hit in s.hits.iter().filter(|h| h.rect.h > 0.0) {
                let Some(list) = list_of(&hit.target) else { continue };
                seen[usize::from(list == AGENTS)] += 1;
                assert!(within(hit.rect, slot(&s, list)), "{tree_name} {scroll}: {hit:?} in {:?}", slot(&s, list));
            }
            assert!(seen.iter().all(|&rows| rows > 2), "{tree_name} {scroll}: rows of both lists {seen:?}");
        }
    }
}

#[test]
fn words_scrolled_out_of_a_lists_slot_are_painted_over() {
    for (tree_name, tree) in both_trees() {
        let mut painted = 0;
        for scroll in [0.0, 70.0, FAR] {
            let mut w = window(tree.clone());
            w.scroll_list(&MACHINES.into(), scroll);
            w.scroll_list(&AGENTS.into(), scroll);
            let s = drawn(&mut w);
            for (at, item) in s.items.iter().enumerate() {
                let Item::Text { x, baseline, text, .. } = item else { continue };
                let Some(list) = list_saying(text.text()) else { continue };
                if slot(&s, list).contains(*x, *baseline) {
                    continue;
                }
                assert!(
                    painted_over(&s.items[at + 1..], (*x, *baseline)),
                    "{tree_name} {scroll}: {text:?}, {baseline}"
                );
                painted += 1;
            }
        }
        assert!(painted > 0, "{tree_name}: some row was partly out of its slot");
    }
}

#[test]
fn the_wheel_scrolls_the_list_under_the_pointer_and_nothing_beside_the_sidebar() {
    for (tree_name, tree) in both_trees() {
        for list in [MACHINES, AGENTS] {
            let mut w = window(tree.clone());
            let s = drawn(&mut w);
            assert!(wheel(&mut w, &s.places, middle(slot(&s, list)), 30.0), "{tree_name}");
            let scrolled = (w.win().scroll_of("machines"), w.win().scroll_of("agents"));
            let expected = if list == MACHINES { (30.0, 0.0) } else { (0.0, 30.0) };
            assert_eq!(scrolled, expected, "{tree_name}, over {list:?}");
            let panes = middle(slot(&s, crate::model::blocks::PANES));
            assert!(!wheel(&mut w, &s.places, panes, 30.0), "{tree_name}: the panes' own");
            assert_eq!((w.win().scroll_of("machines"), w.win().scroll_of("agents")), expected, "{tree_name}");
        }
    }
}

#[test]
fn files_let_go_land_on_the_row_they_are_over() {
    for (tree_name, tree) in both_trees() {
        let mut w = window(tree);
        let s = drawn(&mut w);
        let this = MachineId::of(&fingerprint(1));
        let row = s.hits.iter().find(|h| h.target == Target::Machine(this.clone())).unwrap().rect;
        let onto = folder_at(&w, &s, (row.x + 40.0, middle(row).1)).expect("a machine's row takes files");
        assert_eq!((onto.machine, onto.folder), (this, String::new()), "{tree_name}");
        let agents = middle(slot(&s, AGENTS));
        assert_eq!(folder_at(&w, &s, agents), None, "{tree_name}: an agent has no folder");
        assert!(over_lists(&s.places, agents), "{tree_name}: still the sidebar's");
        assert!(!over_lists(&s.places, middle(slot(&s, crate::model::blocks::PANES))), "{tree_name}: the window's");
    }
}

#[test]
fn the_edge_dragged_away_from_the_windows_side_widens_the_sidebar_then_folds_and_opens_it() {
    for (tree_name, tree) in both_trees() {
        let mut w = window(tree);
        // Which way is wider.
        let wider = if tree_name == "yori" { 1.0 } else { -1.0 };
        let edge = |s: &Scene| {
            let held = s.hits.iter().find(|h| matches!(h.target, Target::Edge { .. })).unwrap().rect;
            middle(held).0
        };
        let s = drawn(&mut w);
        edge_dragged(&mut w, &s.places, &SIDEBAR.into(), (edge(&s) + 40.0 * wider, 0.0));
        let s = drawn(&mut w);
        assert_eq!(slot(&s, SIDEBAR).w, 300.0, "{tree_name}: 260 and 40");
        edge_dragged(&mut w, &s.places, &SIDEBAR.into(), (edge(&s) - 141.0 * wider, 0.0));
        let s = drawn(&mut w);
        assert!(s.places.get(SIDEBAR).unwrap().folded, "{tree_name}: 159");
        assert!(!wheel(&mut w, &s.places, middle(slot(&s, SIDEBAR)), 30.0), "{tree_name}: the rail has no list");
        let from = slot(&s, SIDEBAR).w;
        edge_dragged(&mut w, &s.places, &SIDEBAR.into(), (edge(&s) + (220.0 - from) * wider, 0.0));
        let s = drawn(&mut w);
        assert_eq!(slot(&s, SIDEBAR).w, 220.0, "{tree_name}: open again");
    }
}

#[test]
fn the_rails_chips_and_an_extensions_card_are_beside_the_same_edge_of_their_slots() {
    for (tree_name, tree) in both_trees() {
        let mut w = window(tree);
        w.close_sidebar();
        w.win_mut().panel.run_sample();
        let s = drawn(&mut w);
        let rail = slot(&s, SIDEBAR);
        let chips: Vec<Rect> =
            s.hits.iter().filter(|h| matches!(h.target, Target::RailMachine(_))).map(|h| h.rect).collect();
        assert_eq!(chips.len(), 2, "{tree_name}");
        assert!(chips.iter().all(|chip| within(*chip, rail)), "{tree_name}: {chips:?} in {rail:?}");
        let card = s.hits.iter().find(|h| matches!(h.target, Target::Panel(_, crate::panel::Hit::Background)));
        let (card, extension) = (card.unwrap().rect, slot(&s, crate::model::blocks::EXTENSION));
        // It reaches into the gap before its slot, and no further.
        assert!(card.x > extension.x - 10.0 && card.right() <= extension.right(), "{tree_name}: {card:?}");
    }
}

#[test]
fn a_window_behind_another_resized_then_used_before_it_is_drawn_goes_by_what_it_shows() {
    let mut w = window(yoris_tree(&LookNumbers::default()));
    let behind = w.layout.current();
    let shown = drawn(&mut w);
    let front = w.new_window().unwrap();
    drawn(&mut w);
    // Too narrow for the sidebar now, and still showing it.
    w.enter(behind);
    w.set_window((560.0, 300.0), None);
    let row = shown.hits.iter().find(|h| list_of(&h.target) == Some(AGENTS)).unwrap();
    assert_eq!(shown.hit(middle(row.rect).0, middle(row.rect).1), Some(row));
    assert!(over_lists(&shown.places, middle(row.rect)), "the click and the wheel agree on what is there");
    assert!(w.sidebar_shown().width().is_none(), "the model goes by the window's size now");
    // How far the list scrolls is the model's to say, for that size.
    assert!(wheel(&mut w, &shown.places, middle(slot(&shown, MACHINES)), FAR));
    w.open_sidebar();
    let (_, rows) = sidebar::rows(&w);
    assert_eq!(w.win().scroll_of("machines"), rows - w.places().spot(MACHINES).unwrap().content.h);
    // The window in front keeps its own.
    w.enter(front);
    assert_eq!((w.win().scroll_of("machines"), w.places().spot(SIDEBAR).unwrap().slot.h), (0.0, WINDOW.1));
}

#[test]
fn a_pointer_held_past_the_sidebars_own_side_is_still_over_it_and_past_the_other_is_not() {
    for (tree_name, tree) in both_trees() {
        let mut w = window(tree);
        let s = drawn(&mut w);
        let (own, other) = if tree_name == "yori" { (-20.0, WINDOW.0 + 20.0) } else { (WINDOW.0 + 20.0, -20.0) };
        for y in [-20.0, 0.0, WINDOW.1, WINDOW.1 + 20.0] {
            assert!(over_lists(&s.places, (own, y)), "{tree_name}, {y}");
            assert!(!over_lists(&s.places, (other, y)), "{tree_name}, {y}");
        }
    }
}

#[test]
fn an_extensions_card_stays_in_a_window_narrower_than_the_sidebar_held_open_in_it() {
    let mut w = window(yoris_tree(&LookNumbers::default()));
    w.set_window((120.0, 300.0), None);
    w.open_sidebar();
    w.win_mut().panel.run_sample();
    let s = drawn(&mut w);
    let card = s.hits.iter().find(|h| matches!(h.target, Target::Panel(_, crate::panel::Hit::Background)));
    assert_eq!(card.unwrap().rect, Rect::new(0.0, 56.0, 110.0, 234.0));
}

#[test]
fn a_sidebar_as_wide_as_the_window_ends_where_the_window_does() {
    let mut w = window(yoris_tree(&LookNumbers::default()));
    w.set_window((200.0, 300.0), None);
    w.open_sidebar();
    let s = drawn(&mut w);
    assert_eq!(slot(&s, SIDEBAR).w, 200.0);
    assert!(over_lists(&s.places, (199.0, 150.0)));
    assert!(!over_lists(&s.places, (200.0, 150.0)));
}
