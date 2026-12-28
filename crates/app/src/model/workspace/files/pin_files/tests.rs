//! A pin's files in the sidebar: shown and hidden by its click, listed in
//! Jump anywhere, kept true as the pins and the machine change.

use super::super::super::tests::{T, with_machines};
use super::*;
use crate::language::InEnglish as _;
use crate::model::commands::Command;
use crate::model::files::{Asker, Listed, Top};
use crate::model::jump::Target as JumpTarget;
use crate::model::layout::PaneId;
use crate::model::machines::Reach;
use crate::model::sidebar::{CHILD, Row, rows};
use crate::model::workspace::Effect;
use std::time::Duration;
use yori_client::files::{Entry, EntryKind};
use yori_client::{Connection, Group, GroupId, Pin, Pinned, Pins};

fn listing(folder: &str, names: &[(&str, EntryKind)]) -> Listing {
    let entries = names.iter().map(|(n, k)| Entry { name: n.to_string(), kind: *k, size: 1, link: false }).collect();
    Listing { folder: folder.into(), entries, cut: false }
}

fn pins(pinned: Vec<Pinned>) -> Option<Pins> {
    Some(Pins { pinned, read_only: None, kept_unseen: 0 })
}

fn pin(id: PinId, folder: &str) -> Pinned {
    Pinned::Pin(Pin { id, folder: folder.into() })
}

/// Build, answering, its home `/home/b` known, pinning `ci` under home (in
/// a group) and `out` outside it.
fn build_with_pins() -> (T, MachineId, PinId, PinId) {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(Duration::from_millis(2)));
    w.on_machine_sessions(&build, Vec::new());
    w.files.tree(&build).home = Some("/home/b".into());
    let (ci, out) = (PinId::fresh(), PinId::fresh());
    let group = Pinned::Group(Group {
        id: GroupId::fresh(),
        name: "work".into(),
        pins: vec![Pin { id: ci, folder: "/home/b/code/ci".into() }],
    });
    w.on_machine_pins(&build, pins(vec![group, pin(out, "/srv/out")]));
    w.take_effects();
    (w, build, ci, out)
}

/// The listings asked for, each with who asked.
fn listings(w: &mut T) -> Vec<(String, Asker)> {
    w.take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::ListFolder { path, asker, .. } => Some((path, asker)),
            _ => None,
        })
        .collect()
}

fn is_open(w: &T, machine: &MachineId, pin: PinId) -> bool {
    w.files.trees.get(machine).is_some_and(|t| t.is_open(pin))
}

#[test]
fn a_pins_click_shows_its_files_under_its_sessions_and_a_second_hides_them_opening_no_tab() {
    let (mut w, build, ci, _) = build_with_pins();
    w.toggle_pin_files(&build, ci).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Start { .. })), "no tab, no session");
    let asked: Vec<_> = effects.iter().filter(|e| matches!(e, Effect::ListFolder { .. })).collect();
    assert!(matches!(asked[..], [Effect::ListFolder { path, asker: Asker::Sidebar, .. }] if path == "code/ci"));
    let src = listing("/home/b/code/ci", &[("src", EntryKind::Folder), ("a.txt", EntryKind::File)]);
    w.on_listed(&build, "code/ci", Asker::Sidebar, Ok(src));
    let (placed, _) = rows(&w);
    let at = placed.iter().position(|p| matches!(p.row, Row::Pin { pin, open: true, .. } if pin == ci)).unwrap();
    let under = &placed[at + 1];
    assert!(
        matches!(&under.row, Row::Entry { pin: Some(p), path, depth: 0, .. } if *p == ci && path == "/home/b/code/ci/src"),
        "{:?}",
        under.row
    );
    assert_eq!(under.indent, 2.0 * CHILD, "set in as its sessions are, in its group");
    // Its folders expand in its own tree, by `folder.toggle`'s pin.
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    w.run(Command::ToggleFolder, &args(&["build", "/home/b/code/ci/src", "ci"])).unwrap();
    assert!(w.files.trees[&build].is_expanded(Top::Pin(ci), "/home/b/code/ci/src"));
    assert_eq!(listings(&mut w), [("code/ci/src".to_string(), Asker::Sidebar)]);
    let outside = w.run(Command::ToggleFolder, &args(&["build", "/srv/x", "ci"])).unwrap_err();
    assert_eq!(outside.in_english(), "/srv/x isn't in ci");
    let closed = w.run(Command::ToggleFolder, &args(&["build", "/srv/out/a", "out"])).unwrap_err();
    assert_eq!(closed.in_english(), "out's files aren't shown");
    // `pin.files` does what the click does: hidden, its folders forgotten.
    w.run(Command::PinFiles, &args(&["build", "ci"])).unwrap();
    assert!(!is_open(&w, &build, ci));
    assert!(w.files.trees[&build].expanded.is_empty());
    assert!(listings(&mut w).is_empty(), "hiding asks nothing");
}

#[test]
fn a_closed_pin_isnt_opened_while_its_machine_cant_list_it_or_it_is_still_being_pinned() {
    let (mut w, build, ci, out) = build_with_pins();
    w.toggle_pin_files(&build, ci).unwrap();
    w.on_machine_reach(&build, Reach::NotAnswering);
    w.take_effects();
    assert_eq!(w.toggle_pin_files(&build, out).in_english(), Err("build isn't answering".into()));
    assert!(!is_open(&w, &build, out) && listings(&mut w).is_empty());
    // An open one keeps its place, and closes whatever the machine says.
    assert!(is_open(&w, &build, ci));
    w.toggle_pin_files(&build, ci).unwrap();
    assert!(!is_open(&w, &build, ci));
    // Sent as typed, not kept yet by build: nothing to list.
    let (mut w, fresh, _) = with_machines();
    w.on_machine_reach(&fresh, Reach::online(Duration::from_millis(2)));
    w.run(Command::Pin, &["build".into(), "web".into()]).unwrap();
    let web = crate::model::files::all_pins(&w.shown_pins(&fresh))[0].0.id;
    assert_eq!(w.toggle_pin_files(&fresh, web).in_english(), Err("web is still being pinned".into()));
    let relative =
        w.run(Command::ToggleFolder, &["build".into(), "web/src".into(), "web".into()]).unwrap_err().in_english();
    assert!(relative.contains("isn't known yet"), "{relative}");
}

#[test]
fn an_unpinned_pin_closes_and_pins_not_known_close_nothing() {
    let (mut w, build, ci, out) = build_with_pins();
    w.toggle_pin_files(&build, ci).unwrap();
    w.toggle_pin_files(&build, out).unwrap();
    // Unpinned from another device: build's pins come without ci.
    w.on_machine_pins(&build, pins(vec![pin(out, "/srv/out")]));
    assert!(!is_open(&w, &build, ci) && is_open(&w, &build, out));
    // Pins not known (a member's, or not told yet): nothing closes.
    w.on_machine_pins(&build, None);
    assert!(is_open(&w, &build, out));
    w.on_machine_pins(&build, pins(vec![pin(out, "/srv/out")]));
    // Unpinned here: closed as the edit is drawn.
    w.run(Command::Unpin, &["build".into(), "/srv/out".into()]).unwrap();
    assert!(!is_open(&w, &build, out));
}

#[test]
fn a_pin_is_missing_only_when_its_daemon_says_its_folder_isnt_there() {
    let (mut w, build, ci, out) = build_with_pins();
    let missing = |w: &T, folder: &str| w.files.missing.contains(&(build.clone(), folder.into()));
    w.toggle_pin_files(&build, ci).unwrap();
    let gone = Refusal::NotThere("there is nothing at /home/b/code/ci".into());
    w.on_listed(&build, "code/ci", Asker::Sidebar, Err(gone.clone()));
    assert!(missing(&w, "/home/b/code/ci"));
    // It stays open, its note the daemon's words.
    assert!(is_open(&w, &build, ci));
    let (placed, _) = rows(&w);
    assert!(
        placed
            .iter()
            .any(|p| matches!(&p.row, Row::EntryNote { pin: Some(p), text, .. } if *p == ci && text == gone.words()))
    );
    // The same words with no reason (an older daemon) mark nothing.
    w.toggle_pin_files(&build, out).unwrap();
    w.on_listed(&build, "/srv/out", Asker::Sidebar, Err(Refusal::Other("there is nothing at /srv/out".into())));
    assert!(!missing(&w, "/srv/out"));
    // Made again: the next opening lists it, and the mark goes.
    w.toggle_pin_files(&build, ci).unwrap();
    w.toggle_pin_files(&build, ci).unwrap();
    assert_eq!(listings(&mut w).last().map(|(p, _)| p.as_str()), Some("code/ci"));
    w.on_listed(&build, "code/ci", Asker::Sidebar, Ok(listing("/home/b/code/ci", &[])));
    assert!(!missing(&w, "/home/b/code/ci"));
}

#[test]
fn jump_anywhere_lists_each_pin_and_its_pick_opens_and_shows_it_at_the_top() {
    let (mut w, build, ci, out) = build_with_pins();
    let local = w.machines.local_id().clone();
    let api = PinId::fresh();
    w.on_machine_pins(&local, pins(vec![pin(api, "/home/me/api")]));
    let items = w.jump_items();
    let said = |pin: PinId| {
        let item = items.iter().find(|i| matches!(&i.target, JumpTarget::Pin { pin: p, .. } if *p == pin)).unwrap();
        let (title, detail) = item.in_english();
        (title, detail, item.target.kind())
    };
    assert_eq!(said(ci), ("ci · build".to_string(), "pin · ~/code/ci".to_string(), "pin"));
    assert_eq!(said(out), ("out · build".to_string(), "pin · /srv/out".to_string(), "pin"));
    assert_eq!(said(api), ("api · laptop".to_string(), "pin · ~/api".to_string(), "pin"));
    // Picked: its files open, its machine and its group unfold, and its
    // row stays at the top of the rows until the person scrolls.
    w.machines.collapsed.insert(build.clone());
    let group = crate::model::files::group_of(&w.shown_pins(&build), ci).unwrap().id;
    w.files.collapsed.insert((build.clone(), group));
    w.pick_pin(&build, ci).unwrap();
    assert!(is_open(&w, &build, ci));
    assert!(!w.machines.collapsed.contains(&build) && !w.files.collapsed.contains(&(build.clone(), group)));
    assert_eq!(w.win().sidebar_anchor, Some((build.clone(), ci)));
    w.scroll_list(&crate::model::blocks::MACHINES.into(), 10.0);
    assert_eq!(w.win().sidebar_anchor, None);
    // A pick that can't open changes nothing.
    w.machines.collapsed.insert(build.clone());
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert_eq!(w.pick_pin(&build, out).in_english(), Err("build isn't answering".into()));
    assert!(!is_open(&w, &build, out) && w.machines.collapsed.contains(&build));
    assert_eq!(w.win().sidebar_anchor, None);
}

#[test]
fn open_trees_read_again_when_their_machine_answers_again_never_on_a_one_off_connected() {
    let (mut w, build, ci, _) = build_with_pins();
    w.toggle_pin_files(&build, ci).unwrap();
    w.on_listed(&build, "code/ci", Asker::Sidebar, Ok(listing("/home/b/code/ci", &[])));
    w.take_effects();
    // A one-off "connected", which fires once a dial, reads nothing.
    w.on_machine_connected(&build);
    assert!(listings(&mut w).is_empty());
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert!(listings(&mut w).is_empty(), "nothing cleared or asked while it is away");
    assert!(matches!(w.files.trees[&build].listing("code/ci"), Some(Listed::Done(_))), "its rows stay");
    w.on_machine_reach(&build, Reach::online(Duration::from_millis(2)));
    assert_eq!(listings(&mut w), [("code/ci".to_string(), Asker::Sidebar)]);
}

#[test]
fn this_machines_open_pins_read_again_when_its_client_connects_again() {
    let (mut w, _, _, _) = build_with_pins();
    let local = w.machines.local_id().clone();
    let api = PinId::fresh();
    w.on_machine_pins(&local, pins(vec![pin(api, "/home/me/api")]));
    w.on_local_connection(Connection::Serving { nth: 1 });
    w.toggle_pin_files(&local, api).unwrap();
    w.take_effects();
    w.on_local_connection(Connection::Serving { nth: 1 });
    assert!(listings(&mut w).is_empty(), "the same connection told again");
    // The daemon restarts: lost. Closing still works; opening says why.
    w.on_local_connection(Connection::Lost);
    w.toggle_pin_files(&local, api).unwrap();
    assert_eq!(w.toggle_pin_files(&local, api).in_english(), Err("not connected to the daemon".into()));
    w.on_local_connection(Connection::Serving { nth: 2 });
    assert!(listings(&mut w).is_empty(), "closed: nothing to read");
    w.toggle_pin_files(&local, api).unwrap();
    w.take_effects();
    // Made again without its loss being told: a later connection.
    w.on_local_connection(Connection::Serving { nth: 3 });
    assert_eq!(listings(&mut w).len(), 1);
}

#[test]
fn a_file_opened_from_a_pins_tree_and_from_the_folder_tree_is_one_viewer() {
    let (mut w, build, _, _) = build_with_pins();
    w.run(Command::OpenFile, &["build".into(), "code/ci/a.txt".into()]).unwrap();
    w.run(Command::OpenFile, &["build".into(), "/home/b/code/ci/a.txt".into()]).unwrap();
    assert_eq!(w.viewers.len(), 1);
    assert!(w.same_file(&build, "code/ci/a.txt", (&build, "/home/b/code/ci/a.txt")));
}

#[test]
fn a_listing_a_worktrees_tab_asked_for_never_reaches_the_sidebar() {
    let (mut w, build, ci, _) = build_with_pins();
    w.toggle_pin_files(&build, ci).unwrap();
    w.take_effects();
    let theirs = Asker::Worktrees(PaneId(99));
    w.on_listed(&build, "code/ci", theirs, Ok(listing("/home/b/code/ci", &[])));
    assert_eq!(w.files.trees[&build].listing("code/ci"), Some(&Listed::Reading));
}

#[test]
fn a_pins_files_come_before_the_sessions_in_its_folder() {
    let (mut w, build, ci, _) = build_with_pins();
    let mut session = super::super::super::tests::terminal("ci", yori_client::TerminalState::Running);
    session.terminals[0].folder = Some("/home/b/code/ci".into());
    w.on_machine_sessions(&build, vec![session]);
    w.toggle_pin_files(&build, ci).unwrap();
    w.on_listed(&build, "code/ci", Asker::Sidebar, Ok(listing("/home/b/code/ci", &[("a.txt", EntryKind::File)])));
    let (placed, _) = rows(&w);
    let last_entry = placed.iter().rposition(|p| matches!(&p.row, Row::Entry { pin: Some(p), .. } if *p == ci));
    let first_session = placed.iter().position(|p| matches!(&p.row, Row::Terminal { pin: Some(p), .. } if *p == ci));
    assert!(last_entry.is_some() && first_session.is_some(), "{placed:?}");
    assert!(last_entry < first_session, "its files first, then its sessions");
}

#[test]
fn a_pin_reached_through_a_link_from_home_lists_its_folder_and_its_link_row_shows_pinned() {
    let (mut w, build, _, _) = build_with_pins();
    // ~/proj is a link to /mnt/proj; build keeps the pin as it resolved it.
    w.run(Command::ToggleFolders, &["build".into()]).unwrap();
    w.on_listed(&build, "", Asker::Sidebar, Ok(listing("/home/b", &[("proj", EntryKind::Folder)])));
    w.on_listed(&build, "proj", Asker::Sidebar, Ok(listing("/mnt/proj", &[("yori", EntryKind::Folder)])));
    let yori = PinId::fresh();
    w.on_machine_pins(&build, pins(vec![pin(yori, "/mnt/proj/yori")]));
    w.take_effects();
    w.toggle_pin_files(&build, yori).unwrap();
    assert_eq!(listings(&mut w), [("/mnt/proj/yori".to_string(), Asker::Sidebar)]);
    w.on_listed(&build, "/mnt/proj/yori", Asker::Sidebar, Ok(listing("/mnt/proj/yori", &[("a.rs", EntryKind::File)])));
    let (placed, _) = rows(&w);
    assert!(placed.iter().any(
        |p| matches!(&p.row, Row::Entry { pin: Some(p), path, .. } if *p == yori && path == "/mnt/proj/yori/a.rs")
    ));
    // The home tree's row of the link is that pin's folder: shown pinned.
    let row = w.full_path(&build, "proj/yori");
    assert_eq!(w.pin_of_folder(&build, &row).map(|p| p.id), Some(yori));
}

#[test]
fn two_open_pins_and_the_home_tree_share_the_bounds_and_a_pins_own_folder_never_closes_it() {
    let (mut w, build, ci, out) = build_with_pins();
    let toggle = |w: &mut T, path: &str| w.run(Command::ToggleFolder, &["build".into(), path.into()]).unwrap();
    w.run(Command::ToggleFolders, &["build".into()]).unwrap();
    w.toggle_pin_files(&build, ci).unwrap();
    w.toggle_pin_files(&build, out).unwrap();
    for i in 0..62 {
        toggle(&mut w, &format!("d{i:02}"));
    }
    assert!(is_open(&w, &build, ci) && is_open(&w, &build, out));
    // The 65th expansion closes the oldest: ci.
    toggle(&mut w, "d62");
    assert!(!is_open(&w, &build, ci) && is_open(&w, &build, out));
    assert_eq!(w.files.trees[&build].expanded.len(), 64);
    // out is the oldest now; a folder in its own tree closes the next
    // oldest instead, never out with it.
    w.run(Command::ToggleFolder, &["build".into(), "/srv/out/src".into(), "/srv/out".into()]).unwrap();
    let tree = &w.files.trees[&build];
    assert!(is_open(&w, &build, out) && tree.is_expanded(Top::Pin(out), "/srv/out/src"));
    assert!(!tree.is_expanded(Top::Home, "d00") && tree.is_expanded(Top::Home, "d01"));
    assert_eq!(tree.expanded.len(), 64);
}

#[test]
fn an_open_pin_is_open_in_every_window_of_this_app() {
    let (mut w, build, ci, _) = build_with_pins();
    let first = w.layout.current();
    w.toggle_pin_files(&build, ci).unwrap();
    let second = w.new_window().unwrap();
    let open_here = |w: &T| rows(w).0.iter().any(|p| matches!(p.row, Row::Pin { pin, open: true, .. } if pin == ci));
    assert_eq!(w.layout.current(), second);
    assert!(open_here(&w), "open in the new window too");
    // Hidden there: hidden here as well.
    w.toggle_pin_files(&build, ci).unwrap();
    w.focus_window(first).unwrap();
    assert!(!open_here(&w));
}

#[test]
fn folder_toggle_naming_a_pins_own_folder_shows_or_hides_its_tree() {
    let (mut w, build, ci, _) = build_with_pins();
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    w.run(Command::ToggleFolder, &args(&["build", "/home/b/code/ci", "ci"])).unwrap();
    assert!(is_open(&w, &build, ci));
    w.run(Command::ToggleFolder, &args(&["build", "code/ci", "ci"])).unwrap();
    assert!(!is_open(&w, &build, ci) && w.files.trees[&build].expanded.is_empty());
}

#[test]
fn a_stale_row_of_an_unpinned_pin_says_it_was_unpinned() {
    let (mut w, build, ci, out) = build_with_pins();
    w.toggle_pin_files(&build, ci).unwrap();
    // Unpinned elsewhere; a row drawn before still names it.
    w.on_machine_pins(&build, pins(vec![pin(out, "/srv/out")]));
    assert_eq!(
        w.toggle_pin_folder(&build, ci, "/home/b/code/ci/src").in_english(),
        Err("that pin was unpinned".into())
    );
    assert_eq!(w.toggle_pin_files(&build, ci).in_english(), Err("that pin was unpinned".into()));
}

#[test]
fn jump_anywhere_counts_pins_within_its_candidates() {
    let (mut w, _, _, _) = build_with_pins();
    let local = w.machines.local_id().clone();
    let room = crate::model::jump::MAX_CANDIDATES - 1;
    let sessions = (0..room)
        .map(|i| super::super::super::tests::terminal(&format!("s{i}"), yori_client::TerminalState::Running))
        .collect();
    w.on_machine_sessions(&local, sessions);
    let items = w.jump_items();
    let pinned = items.iter().filter(|i| matches!(i.target, JumpTarget::Pin { .. })).count();
    assert_eq!(pinned, 1, "one place left of {} for build's two pins", crate::model::jump::MAX_CANDIDATES);
}
