use super::super::super::list::layout::ROW;
use super::*;
use crate::model::quick_actions::{RowAt, Surfaces, parse};
use std::collections::BTreeSet;

const BAR: Surface = Surface::TopBar;
const PANEL: Rect = Rect { x: 500.0, y: 0.0, w: 300.0, h: 400.0 };

fn agent(id: &str) -> Placed {
    Placed::Agent(id.into())
}

/// `[g: a, b] c [k: d] e` on the top bar.
fn file() -> QuickActions {
    let group =
        |id, items| format!("[[action]]\nid = \"{id}\"\nlabel = \"{id}\"\nkind = \"group\"\nitems = [{items}]\n");
    let text = format!(
        "{}{}[surfaces]\ntop_bar = [\"g\", \"agent:c\", \"k\", \"agent:e\"]\n",
        group("g", "\"agent:a\", \"agent:b\""),
        group("k", "\"agent:d\"")
    );
    let parsed = parse(&text, &Surfaces::default()).unwrap();
    QuickActions { actions: parsed.actions, surfaces: parsed.surfaces }
}

/// The list with `k` closed.
fn list() -> ListLayout {
    ListLayout::new(&file(), BAR, &BTreeSet::from(["k".to_string()]), (0.0, 100.0, 400.0))
}

fn over(lifted: &Lifted, at: (f32, f32)) -> Verdict {
    judge(Field { list: &list(), panel: Some(PANEL) }, &file(), BAR, lifted, at)
}

fn row(placed: Placed) -> Lifted {
    Lifted::Row(RowAt::top(placed))
}

/// Where `placed`'s own row is, `down` of its height from its top.
fn on(placed: &Placed, down: f32) -> (f32, f32) {
    let list = list();
    let head = list.blocks.iter().find(|b| b.placed == *placed).unwrap().head;
    (50.0, head.y + head.h * down)
}

fn goes(parent: Option<&str>, index: usize) -> Verdict {
    Verdict::Goes(gap(parent, index))
}

#[test]
fn a_rows_edges_are_gaps_and_its_middle_is_the_row() {
    let e = row(agent("e"));
    assert_eq!(over(&e, on(&agent("c"), 0.1)), goes(None, 1));
    assert_eq!(over(&e, on(&agent("c"), 0.9)), goes(None, 2));
    let onto = Aim { landing: Landing::Onto(agent("c")), whole: false };
    assert_eq!(onto.ringed(), Some(agent("c")));
    assert_eq!(over(&e, on(&agent("c"), 0.5)), Verdict::Goes(onto));
    assert_eq!(over(&e, on(&agent("e"), 0.5)), Verdict::Stays);
}

#[test]
fn an_open_group_shows_the_gap_and_a_closed_one_is_a_whole() {
    let c = row(agent("c"));
    let list = list();
    let kids = list.group("g").unwrap().kids.as_ref().unwrap();
    let (a, b) = (kids.rows[0].1, kids.rows[1].1);
    assert_eq!(over(&c, on(&Placed::Action("g".into()), 0.5)), goes(Some("g"), 0));
    assert_eq!(over(&c, (50.0, a.bottom() - 2.0)), goes(Some("g"), 1));
    assert_eq!(over(&c, (50.0, b.bottom() - 2.0)), goes(Some("g"), 2));
    assert_eq!(over(&row(agent("e")), (50.0, kids.well.bottom() - 2.0)), goes(None, 1), "just out of its end");
    let Verdict::Goes(aim) = over(&c, on(&Placed::Action("k".into()), 0.5)) else { panic!() };
    assert_eq!((aim.closed_group(), aim.ringed()), (Some("k"), Some(Placed::Action("k".into()))));
}

#[test]
fn a_row_of_a_group_is_let_go_out_of_it_or_off_the_surface() {
    let a = Lifted::Row(RowAt::child("g", agent("a")));
    assert_eq!(over(&a, on(&agent("c"), 0.1)), goes(None, 1));
    let away = Aim { landing: Landing::Away, whole: false };
    assert_eq!(over(&a, (600.0, 200.0)), Verdict::Goes(away));
    assert_eq!(over(&Lifted::Added(agent("z")), (600.0, 200.0)), Verdict::Nowhere, "it came from there");
    assert_eq!(over(&a, (50.0, 900.0)), Verdict::Nowhere);
}

#[test]
fn a_group_goes_between_entries_wherever_it_is_held() {
    let k = row(Placed::Action("k".into()));
    let blocks = list().blocks;
    assert_eq!(over(&k, (50.0, blocks[0].rect.y + ROW)), goes(None, 0));
    assert_eq!(over(&k, (50.0, blocks[0].rect.bottom() - 2.0)), goes(None, 1));
    assert_eq!(over(&k, on(&agent("e"), 0.6)), goes(None, 4));
}

#[test]
fn what_a_place_has_already_is_refused_there() {
    let refused = over(&Lifted::Added(agent("a")), on(&Placed::Action("g".into()), 0.6));
    assert_eq!(refused, Verdict::Refused(gap(Some("g"), 0), Refusal::Already("g".into())));
}

#[test]
fn each_gap_has_its_line() {
    let list = list();
    let line = |parent: Option<&str>, index| list.line_at(&Slot { parent: parent.map(Into::into), index });
    let c = list.blocks[1].rect;
    assert!(line(None, 1).unwrap().y < c.y && line(None, 2).unwrap().y > c.bottom() - 2.0);
    assert!(line(Some("g"), 2).is_some());
    assert_eq!(line(Some("k"), 0), None, "closed");
}
