//! The sidebar's folders and pins' tests.

use super::*;
use yori_client::{PinId, PinItem};

fn listing(folder: &str, names: &[(&str, EntryKind)]) -> Listing {
    Listing {
        folder: folder.into(),
        entries: names.iter().map(|(n, k)| Entry { name: n.to_string(), kind: *k, size: 1, link: false }).collect(),
        cut: false,
    }
}

#[test]
fn listings_go_four_at_a_time_and_the_rest_wait_at_most_64() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    let asked: Vec<Ask> = (0..6).filter_map(|i| f.list(&m, &format!("d{i}"))).collect();
    assert_eq!(asked.len(), IN_FLIGHT);
    // Answering one asks the next waiting.
    let next = f.listed(&m, "d0", Ok(listing("/h/d0", &[]))).unwrap();
    assert_eq!(next.path, "d4");
    for i in 0..100 {
        assert!(f.list(&m, &format!("w{i}")).is_none());
    }
    assert_eq!(f.trees[&m].queue.len(), QUEUED);
    assert_eq!(f.trees[&m].queue.front().map(String::as_str), Some("w36"), "the oldest waiting went");
}

#[test]
fn home_is_where_its_listing_says_and_entries_are_folders_first_by_name() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    assert!(f.toggle(&m, "").is_some());
    let home =
        listing("/home/b", &[("zeta", EntryKind::Folder), ("a.txt", EntryKind::File), ("src", EntryKind::Folder)]);
    f.listed(&m, "", Ok(home));
    let tree = &f.trees[&m];
    assert_eq!(tree.home.as_deref(), Some(Path::new("/home/b")));
    let Some(Listed::Done(l)) = tree.listings.get("") else { panic!() };
    let names: Vec<&str> = l.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["src", "zeta", "a.txt"]);
}

#[test]
fn at_most_64_folders_stay_expanded_and_collapsing_one_collapses_what_is_under_it() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    f.toggle(&m, "");
    for i in 0..65 {
        f.toggle(&m, &format!("f{i}"));
    }
    let tree = &f.trees[&m];
    assert_eq!(tree.expanded.len(), MAX_EXPANDED);
    assert!(!tree.is_expanded("f0") && tree.is_expanded("f64"));
    f.toggle(&m, "f5/x");
    f.toggle(&m, "f5");
    assert!(!f.trees[&m].expanded.iter().any(|e| e == "f5" || e.starts_with("f5/")));
}

#[test]
fn a_pin_edit_shows_at_once_as_the_daemon_would_make_it() {
    let (a, b, c) = (PinId::fresh(), PinId::fresh(), PinId::fresh());
    let home = Path::new("/home/s");
    let mut pinned = Vec::new();
    for (id, f) in [(a, "api"), (b, "web"), (c, "/srv/ci")] {
        apply(&mut pinned, &PinEdit::Pin { pin: id, folder: f.into(), before: None }, Some(home));
    }
    let group = GroupId::fresh();
    apply(&mut pinned, &PinEdit::Group { pin: b, onto: PinItem::Pin(a), group }, Some(home));
    let Pinned::Group(g) = &pinned[0] else { panic!("{pinned:?}") };
    assert_eq!((g.name.as_str(), g.pins.len()), ("Group", 2));
    assert_eq!(g.pins[1].folder, Path::new("/home/s/web"));
    apply(&mut pinned, &PinEdit::Rename { group, name: "product".into() }, None);
    assert_eq!(find_pin(&pinned, "web", Some(home)).unwrap().id, b);
    assert_eq!(group_of(&pinned, b).map(|g| g.name.as_str()), Some("product"));
    // A group left with one pin is undone.
    apply(&mut pinned, &PinEdit::Ungroup { pin: b, before: None }, None);
    assert!(matches!(&pinned[0], Pinned::Pin(p) if p.id == a));
    assert_eq!(pinned.len(), 3);
    assert!(find_pin(&pinned, "nope", Some(home)).is_err());
}
