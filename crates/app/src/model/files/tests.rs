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
    let asked: Vec<Ask> = (0..6).filter_map(|i| f.list(&m, &format!("d{i}"), Purpose::Drawn)).collect();
    assert_eq!(asked.len(), IN_FLIGHT);
    // Answering one asks the next waiting.
    let next = f.listed(&m, "d0", Ok(listing("/h/d0", &[]))).unwrap();
    assert_eq!(next.path, "d4");
    for i in 0..100 {
        assert!(f.list(&m, &format!("w{i}"), Purpose::Drawn).is_none());
    }
    assert_eq!(f.trees[&m].queue.len(), QUEUED);
    assert_eq!(f.trees[&m].queue.front().map(|(k, _)| k.as_str()), Some("w36"), "the oldest waiting went");
}

#[test]
fn home_is_where_its_listing_says_and_entries_are_folders_first_by_name() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    assert!(f.toggle(&m, Top::Home, "").is_some());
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
    f.toggle(&m, Top::Home, "");
    for i in 0..65 {
        f.toggle(&m, Top::Home, &format!("f{i}"));
    }
    let tree = &f.trees[&m];
    assert_eq!(tree.expanded.len(), MAX_EXPANDED);
    assert!(!tree.is_expanded(Top::Home, "f0") && tree.is_expanded(Top::Home, "f64"));
    f.toggle(&m, Top::Home, "f5/x");
    f.toggle(&m, Top::Home, "f5");
    let under_f5 = |e: &Expansion| matches!(e, Expansion::Folder { path, .. } if Path::new(path).starts_with("f5"));
    assert!(!f.trees[&m].expanded.iter().any(under_f5));
}

fn folder(name: &str) -> (&str, EntryKind) {
    (name, EntryKind::Folder)
}

#[test]
fn a_pin_under_home_and_the_folder_tree_share_one_listing() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    f.toggle(&m, Top::Home, "");
    f.listed(&m, "", Ok(listing("/home/b", &[folder("code")])));
    f.toggle(&m, Top::Home, "code");
    f.listed(&m, "code", Ok(listing("/home/b/code", &[folder("ci")])));
    let ci = PinId::fresh();
    // The pin's folder, absolute, is the folder tree's `code/ci`: one key,
    // asked once however many places draw it.
    let ask = f.toggle_pin(&m, ci, Path::new("/home/b/code/ci")).unwrap();
    assert_eq!(ask.path, "code/ci");
    assert!(f.toggle(&m, Top::Home, "code/ci").is_some(), "each expansion reads again");
    f.listed(&m, "code/ci", Ok(listing("/home/b/code/ci", &[folder("src")])));
    let tree = &f.trees[&m];
    assert!(matches!(tree.listing("/home/b/code/ci"), Some(Listed::Done(_))));
    assert_eq!(tree.listing("/home/b/code/ci"), tree.listing("code/ci"));
    // `/home/b2` is beside home, not under it: by components.
    assert_eq!(tree.key("/home/b2/x"), "/home/b2/x");
    // A pin outside home keeps its absolute key.
    let out = PinId::fresh();
    assert_eq!(f.toggle_pin(&m, out, Path::new("/srv/out")).unwrap().path, "/srv/out");
    assert!(f.toggle_pin(&m, out, Path::new("/srv/out")).is_none(), "a second click closes it");
    assert!(!f.trees[&m].is_open(out));
}

#[test]
fn an_open_pin_counts_as_one_expansion_and_goes_with_its_folders_when_oldest() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    let ci = PinId::fresh();
    f.toggle_pin(&m, ci, Path::new("/srv/ci"));
    f.toggle(&m, Top::Pin(ci), "/srv/ci/src");
    assert!(f.trees[&m].is_expanded(Top::Pin(ci), "/srv/ci/src"));
    assert!(!f.trees[&m].is_expanded(Top::Home, "/srv/ci/src"), "each tree expands on its own");
    for i in 0..MAX_EXPANDED - 1 {
        f.toggle(&m, Top::Home, &format!("f{i}"));
    }
    let tree = &f.trees[&m];
    assert!(!tree.is_open(ci), "the 65th closed the oldest, the pin");
    assert!(!tree.expanded.iter().any(|e| matches!(e, Expansion::Folder { top: Top::Pin(_), .. })), "with its folders");
    assert_eq!(tree.expanded.len(), MAX_EXPANDED - 1);
    assert_eq!((tree.in_flight, f.pending()), (IN_FLIGHT, MAX_EXPANDED + 1), "four in flight, the rest waiting");
}

#[test]
fn a_full_queue_drops_checks_before_listings_a_place_draws() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    for i in 0..IN_FLIGHT {
        f.list(&m, &format!("/busy/{i}"), Purpose::Drawn);
    }
    // A drawn one waiting first, then checks.
    f.list(&m, "/drawn/first", Purpose::Drawn);
    for i in 0..QUEUED - 1 {
        f.list(&m, &format!("/check/{i}"), Purpose::Check);
    }
    // Drawn ones take the checks' places, oldest check first, before any
    // drawn one waiting longer.
    f.list(&m, "/drawn/0", Purpose::Drawn);
    let queue = &f.trees[&m].queue;
    assert_eq!(queue.front().map(|(k, _)| k.as_str()), Some("/drawn/first"), "{queue:?}");
    assert!(!queue.iter().any(|(k, _)| k == "/check/0"), "the oldest check dropped: {queue:?}");
    for i in 1..QUEUED - 1 {
        f.list(&m, &format!("/drawn/{i}"), Purpose::Drawn);
    }
    let queue = &f.trees[&m].queue;
    assert!(queue.iter().all(|(k, p)| *p == Purpose::Drawn && k.starts_with("/drawn/")), "{queue:?}");
    // A check finds no check to drop: it isn't kept, nor its "reading…".
    assert!(f.list(&m, "/late", Purpose::Check).is_none());
    assert!(!f.trees[&m].queue.iter().any(|(k, _)| k == "/late"));
    assert!(f.trees[&m].listing("/late").is_none());
    // A waiting check asked for again as drawn is drawn.
    let mut f = Files::default();
    for i in 0..IN_FLIGHT {
        f.list(&m, &format!("/busy/{i}"), Purpose::Drawn);
    }
    f.list(&m, "/srv/ci", Purpose::Check);
    f.list(&m, "/srv/ci", Purpose::Drawn);
    assert_eq!(f.trees[&m].queue.iter().collect::<Vec<_>>(), [&("/srv/ci".to_string(), Purpose::Drawn)]);
}

#[test]
fn keys_from_before_home_was_known_are_written_from_home_once_it_is() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    // Asked before home is known: absolute keys.
    for i in 0..IN_FLIGHT {
        f.list(&m, &format!("/busy/{i}"), Purpose::Drawn);
    }
    f.list(&m, "", Purpose::Drawn);
    f.list(&m, "/home/b/ci", Purpose::Check);
    f.list(&m, "ci", Purpose::Drawn);
    f.tree(&m).listings.insert("/home/b/web".into(), Listed::Done(listing("/home/b/web", &[])));
    f.tree(&m).listings.insert("web".into(), Listed::Reading);
    f.tree(&m).all_rows.insert("/home/b/web".into());
    f.listed(&m, "", Ok(listing("/home/b", &[])));
    let tree = &f.trees[&m];
    assert!(matches!(tree.listings.get("web"), Some(Listed::Done(_))), "a listing done beats one reading");
    assert!(!tree.listings.contains_key("/home/b/web"));
    assert!(tree.all_rows.contains("web"));
    let waiting: Vec<_> = tree.queue.iter().filter(|(k, _)| k == "ci").collect();
    assert_eq!(waiting, [&("ci".to_string(), Purpose::Drawn)], "one waiting, drawn as either was");
}

#[test]
fn only_the_daemons_reason_collapses_a_folder_and_an_open_pin_stays_open_saying_why() {
    let mut f = Files::default();
    let m = MachineId::new("build");
    let ci = PinId::fresh();
    f.toggle_pin(&m, ci, Path::new("/srv/ci"));
    f.listed(&m, "/srv/ci", Ok(listing("/srv/ci", &[folder("src")])));
    f.toggle(&m, Top::Pin(ci), "/srv/ci/src");
    f.toggle(&m, Top::Pin(ci), "/srv/ci/src/a");
    // Words alone, a machine away: what was listed stays, expanded.
    f.listed(&m, "/srv/ci", Err(Refusal::Other("there is nothing at /srv/ci".into())));
    assert!(matches!(f.trees[&m].listing("/srv/ci"), Some(Listed::Done(_))));
    assert!(f.trees[&m].is_expanded(Top::Pin(ci), "/srv/ci/src"));
    // Its daemon says it isn't there: its folders collapse, the pin stays
    // open with the daemon's words.
    let gone = Refusal::NotThere("there is nothing at /srv/ci".into());
    f.list(&m, "/srv/ci", Purpose::Drawn);
    f.listed(&m, "/srv/ci", Err(gone.clone()));
    let tree = &f.trees[&m];
    assert_eq!(tree.listing("/srv/ci"), Some(&Listed::Failed(gone)));
    assert!(tree.is_open(ci));
    assert!(!tree.is_expanded(Top::Pin(ci), "/srv/ci/src") && !tree.is_expanded(Top::Pin(ci), "/srv/ci/src/a"));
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

/// `build`'s tree under `/home/b`, its folders `web`, `web/src` and
/// `web2` expanded, and `web`'s pin open with its `src` expanded too.
fn expanded() -> (Files, MachineId, PinId) {
    let mut f = Files::default();
    let (m, web) = (MachineId::new("build"), PinId::fresh());
    f.toggle(&m, Top::Home, "");
    f.listed(&m, "", Ok(listing("/home/b", &[folder("web"), folder("web2")])));
    for path in ["web", "web/src", "web2"] {
        f.toggle(&m, Top::Home, path);
        f.listed(&m, path, Ok(listing(&format!("/home/b/{path}"), &[])));
    }
    f.toggle(&m, Top::Pin(web), "/home/b/web");
    f.toggle(&m, Top::Pin(web), "/home/b/web/src");
    (f, m, web)
}

#[test]
fn a_deleted_folder_collapses_with_what_is_under_it() {
    let (mut f, m, pin) = expanded();
    f.deleted(&m, "web/src");
    let tree = &f.trees[&m];
    assert!(tree.is_expanded(Top::Home, "web") && !tree.is_expanded(Top::Home, "web/src"));
    assert!(!tree.is_expanded(Top::Pin(pin), "/home/b/web/src"));
    f.deleted(&m, "web");
    let tree = &f.trees[&m];
    assert!(!tree.is_expanded(Top::Home, "web") && tree.is_expanded(Top::Home, "web2"));
    assert!(tree.listing("web").is_none(), "one made there later is listed anew");
}

#[test]
fn a_renamed_folder_stays_expanded_under_its_new_name() {
    let (mut f, m, _) = expanded();
    let asked: Vec<String> = f.renamed(&m, "web/src", "web/lib").into_iter().map(|a| a.path).collect();
    let tree = &f.trees[&m];
    assert!(tree.is_expanded(Top::Home, "web/lib") && !tree.is_expanded(Top::Home, "web/src"));
    assert_eq!(asked, ["web/lib"], "listed again once, for both trees");
    f.renamed(&m, "web", "site");
    let tree = &f.trees[&m];
    assert!(tree.is_expanded(Top::Home, "site") && tree.is_expanded(Top::Home, "site/lib"));
    assert!(tree.is_expanded(Top::Home, "web2"), "its name only starts the same");
}
