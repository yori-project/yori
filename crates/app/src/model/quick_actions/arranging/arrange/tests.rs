use super::*;
use crate::model::quick_actions::Runs;
use crate::model::quick_actions::{Builtin, Panel, Surfaces};

const BAR: Surface = Surface::TopBar;

fn agent(id: &str) -> Placed {
    Placed::Agent(id.into())
}

fn own(id: &str) -> Placed {
    Placed::Action(id.into())
}

/// `[g: a, b] [c] [k: d] [changes]` on the top bar, and `g` on the pane bar.
fn all() -> QuickActions {
    let mut all = QuickActions {
        actions: vec![new_group("g", "G", vec![agent("a"), agent("b")]), new_group("k", "K", vec![agent("d")])],
        surfaces: Surfaces::default(),
    };
    all.surfaces.set(BAR, vec![own("g"), agent("c"), own("k"), Placed::Panel(Panel::Changes)]);
    all.surfaces.set(Surface::PaneBar, vec![own("g")]);
    all
}

/// The top bar in short: `g(a b) c k(d) changes`.
fn shown(all: &QuickActions) -> String {
    let word = |p: &Placed| p.word().rsplit(':').next().unwrap_or_default().to_string();
    let entry = |p: &Placed| {
        let inside: Vec<String> = all.items_of(p).iter().map(word).collect();
        if all.is_group(p) { format!("{}({})", word(p), inside.join(" ")) } else { word(p) }
    };
    all.items(BAR, None).iter().map(entry).collect::<Vec<_>>().join(" ")
}

fn at(parent: Option<&str>, index: usize) -> Landing {
    Landing::At(Slot { parent: parent.map(Into::into), index })
}

#[test]
fn an_entry_lands_in_the_gap_it_is_let_go_at() {
    let (a, c) = (RowAt::child("g", agent("a")), RowAt::top(agent("c")));
    for (row, landing, after) in [
        (&a, at(Some("g"), 2), "g(b a) c k(d) changes"),
        (&a, at(None, 1), "g(b) a c k(d) changes"),
        (&a, at(Some("k"), 0), "g(b) c k(a d) changes"),
        (&c, at(Some("g"), 1), "g(a c b) k(d) changes"),
        (&c, at(Some("k"), usize::MAX), "g(a b) k(d c) changes"),
        (&c, at(None, 0), "c g(a b) k(d) changes"),
        (&c, at(None, 4), "g(a b) k(d) changes c"),
        (&RowAt::top(own("k")), at(None, 0), "k(d) g(a b) c changes"),
        (&a, Landing::Away, "g(b) c k(d) changes"),
        (&c, Landing::Onto(Placed::Panel(Panel::Changes)), "g(a b) k(d) new(changes c)"),
    ] {
        let mut now = all();
        now.land(BAR, &Lifted::Row(row.clone()), &landing, "new").unwrap();
        assert_eq!(shown(&now), after, "{landing:?}");
    }
}

#[test]
fn something_added_lands_like_an_entry_and_leaves_nowhere() {
    let mut now = all();
    now.land(BAR, &Lifted::Added(agent("e")), &at(Some("g"), 1), "new").unwrap();
    now.land(BAR, &Lifted::Added(agent("f")), &Landing::Onto(agent("c")), "new").unwrap();
    assert_eq!(shown(&now), "g(a e b) new(c f) k(d) changes");
    assert_eq!(now.find("new").unwrap().definition.label, "Agents", "named after what both are");
}

#[test]
fn a_group_goes_nowhere_but_the_top_level() {
    let group = Lifted::Row(RowAt::top(own("k")));
    for landing in [at(Some("g"), 0), Landing::Onto(own("g")), Landing::Onto(agent("c"))] {
        let mut now = all();
        assert_eq!(now.land(BAR, &group, &landing, "new"), Err(Refusal::GroupInGroup), "{landing:?}");
        assert_eq!(now, all(), "and nothing moved");
    }
    let action = Lifted::Row(RowAt::top(agent("c")));
    assert_eq!(all().land(BAR, &action, &Landing::Onto(own("g")), "new"), Err(Refusal::GroupInGroup));
}

#[test]
fn a_place_refuses_what_it_has_what_it_cant_run_and_a_13th() {
    let mut now = all();
    let refused = |now: &mut QuickActions, surface, placed: Placed, landing| {
        now.land(surface, &Lifted::Added(placed), &landing, "new").unwrap_err()
    };
    assert_eq!(refused(&mut now, BAR, agent("a"), at(Some("g"), 0)), Refusal::Already("G".into()));
    assert_eq!(refused(&mut now, BAR, agent("c"), at(None, 0)), Refusal::Already("Top bar".into()));
    assert_eq!(refused(&mut now, Surface::File, Placed::Builtin(Builtin::Find), at(None, 0)), Refusal::NeedsPane);
    let gone = Lifted::Row(RowAt::child("g", agent("z")));
    assert_eq!(now.land(BAR, &gone, &Landing::Away, "new"), Err(Refusal::Gone));
    let twelve: Vec<Placed> = (0..MAX_PLACED).map(|i| agent(&format!("x{i}"))).collect();
    now.surfaces.set(BAR, twelve);
    assert_eq!(refused(&mut now, BAR, agent("c"), at(None, 3)), Refusal::Full("Top bar".into()));
    // Full, it is still put in order.
    now.land(BAR, &Lifted::Row(RowAt::top(agent("x0"))), &at(None, MAX_PLACED), "new").unwrap();
    assert_eq!(now.items(BAR, None).last(), Some(&agent("x0")));
}

#[test]
fn an_entry_let_go_beside_itself_stays() {
    let (c, b) = (Lifted::Row(RowAt::top(agent("c"))), Lifted::Row(RowAt::child("g", agent("b"))));
    let stays = |lifted: &Lifted, parent: Option<&str>, index| {
        all().stays_at(BAR, lifted, &Slot { parent: parent.map(Into::into), index })
    };
    assert!(stays(&c, None, 1) && stays(&c, None, 2) && !stays(&c, None, 0) && !stays(&c, None, 3));
    assert!(stays(&b, Some("g"), 1) && !stays(&b, None, 1));
    assert!(!stays(&Lifted::Added(agent("c")), None, 1));
}

#[test]
fn an_ungrouped_groups_items_take_its_place_and_it_goes_with_its_last_surface() {
    let mut now = all();
    now.append(BAR, None, agent("a"));
    now.ungroup(BAR, "g").unwrap();
    assert_eq!(shown(&now), "b c k(d) changes a", "one the surface has already isn't there twice");
    assert!(now.find("g").is_some(), "the pane bar shows it");
    now.ungroup(Surface::PaneBar, "g").unwrap();
    assert!(now.find("g").is_none());
    assert_eq!(now.items(Surface::PaneBar, None), [agent("a"), agent("b")]);
}

#[test]
fn a_group_isnt_unpacked_where_its_items_cant_be() {
    let mut now = all();
    now.append(BAR, Some("g"), Placed::Builtin(Builtin::Find));
    now.surfaces.set(Surface::Pin, vec![own("g")]);
    assert_eq!(now.ungroup(Surface::Pin, "g"), Err(Refusal::NeedsPane));
    now.surfaces.set(Surface::PaneBar, (0..10).map(|i| agent(&format!("x{i}"))).chain([own("g")]).collect());
    assert_eq!(now.ungroup(Surface::PaneBar, "g"), Err(Refusal::Full("Pane bar".into())));
}

#[test]
fn an_entry_is_wrapped_where_it_is_or_after_its_group() {
    let mut now = all();
    now.wrap(BAR, &RowAt::top(agent("c")), "new").unwrap();
    now.wrap(BAR, &RowAt::child("g", agent("a")), "out").unwrap();
    assert_eq!(shown(&now), "g(b) out(a) new(c) k(d) changes");
}

#[test]
fn a_forgotten_action_leaves_every_surface_and_group() {
    let mut now = all();
    let does =
        Does::Snippet { id: "s".into(), runs: Runs::Sent, icon: ChosenIcon::Glyph(Glyph::Bolt), tint: Tint::Lime };
    let definition = Definition { label: "S".into(), does, machines: Machines::Every };
    now.actions.push(Action { handle: "s".into(), definition });
    now.append(BAR, Some("g"), own("s"));
    now.append(Surface::Pin, None, own("s"));
    assert_eq!(now.surfaces_of(&own("s")), [BAR, Surface::PaneBar, Surface::Pin]);
    now.forget("s");
    assert_eq!((now.surfaces_of(&own("s")), shown(&now)), (vec![], shown(&all())));
}
