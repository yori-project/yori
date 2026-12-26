use super::*;
use crate::model::quick_actions::{Action, ChosenIcon, Definition, Does, Glyph, Machines, Tint};

const BAR: Surface = Surface::TopBar;

fn agent(id: &str) -> Placed {
    Placed::Agent(id.into())
}

/// `c [g: a, b] e` on the top bar.
fn all() -> QuickActions {
    let (icon, tint) = (ChosenIcon::Glyph(Glyph::Star), Tint::Blue);
    let does = Does::Group { items: vec![agent("a"), agent("b")], icon, tint };
    let definition = Definition { label: "G".into(), does, machines: Machines::Every };
    let mut all = QuickActions::default();
    all.actions.push(Action { handle: "g".into(), definition });
    all.surfaces.set(BAR, vec![agent("c"), Placed::Action("g".into()), agent("e")]);
    all
}

/// The parent and index a step of `row` takes it to.
fn step(row: &RowAt, way: Way, shut: &[&str]) -> Option<(Option<String>, usize)> {
    let shut = shut.iter().map(|s| (*s).to_string()).collect();
    all().step_slot(BAR, row, way, &shut).map(|slot| (slot.parent, slot.index))
}

#[test]
fn a_step_goes_into_an_open_group_through_it_and_out() {
    let (c, a, b) = (RowAt::top(agent("c")), RowAt::child("g", agent("a")), RowAt::child("g", agent("b")));
    let g = || Some("g".to_string());
    assert_eq!(step(&c, Way::Down, &[]), Some((g(), 0)));
    assert_eq!(step(&a, Way::Down, &[]), Some((g(), 2)));
    assert_eq!(step(&b, Way::Down, &[]), Some((None, 2)));
    assert_eq!(step(&a, Way::Up, &[]), Some((None, 1)));
    assert_eq!(step(&RowAt::top(agent("e")), Way::Up, &[]), Some((g(), 2)));
}

#[test]
fn a_step_goes_past_a_closed_group_and_a_group_past_everything() {
    assert_eq!(step(&RowAt::top(agent("c")), Way::Down, &["g"]), Some((None, 2)));
    let g = RowAt::top(Placed::Action("g".into()));
    assert_eq!(step(&g, Way::Up, &[]), Some((None, 0)));
    assert_eq!(step(&g, Way::Down, &[]), Some((None, 3)));
}

#[test]
fn a_step_past_an_end_stays() {
    assert_eq!(step(&RowAt::top(agent("c")), Way::Up, &[]), None);
    assert_eq!(step(&RowAt::top(agent("e")), Way::Down, &[]), None);
}
