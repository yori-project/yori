//! Layouts unlike Yori's: lists repeated, stacked, folded, floating, beside
//! no tabs, and windows without the blocks something needs.

use super::*;
use crate::model::blocks::{Block, Draws, Extent, Float, Holds, Length, Narrow, Near, NodeId, Side, Stack, Switcher};
use crate::model::sidebar::{ListRows, Row};

fn block(id: &str, block: Block) -> Node {
    Node::new(id, Holds::Block(block))
}

/// A card `width` wide with `nodes`, which folds.
fn card(id: &str, width: f32, nodes: Vec<Node>) -> Node {
    Node {
        size: Length::Fixed(width),
        least: 160.0,
        without_room: crate::model::blocks::WithoutRoom::Fold,
        draws: Draws { card: true, edge: Some(Side::Right), ..Draws::default() },
        ..Node::new(id, Holds::Column(nodes))
    }
}

/// A window whose own layout is a row of `nodes`.
fn showing(nodes: Vec<Node>) -> T {
    let mut w = window(yoris_tree(&LookNumbers::default()));
    w.win_mut().tree = Some(Node::new("root", Holds::Row(nodes)).into());
    w
}

fn press(w: &mut T, s: &Scene, wanted: impl Fn(&Target) -> bool) {
    let hit = s.hits.iter().find(|hit| wanted(&hit.target)).expect("a target to press");
    match hit.target.clone() {
        Target::TurnFold(node) => w.turn_fold(&node),
        Target::TurnStack(stack, node) => w.turn_stack(stack, node),
        other => panic!("not pressed here: {other:?}"),
    }
}

#[test]
fn two_lists_of_the_same_machines_scroll_and_are_pointed_at_apart() {
    let list = |id, inner| card(id, 220.0, vec![block(inner, Block::Machines)]);
    let mut w = showing(vec![list("left", "near"), list("right", "far"), block("panes", Block::Panes)]);
    let s = drawn(&mut w);
    assert!(wheel(&mut w, &s.places, middle(slot(&s, "far")), 40.0));
    assert_eq!((w.win().scroll_of("near"), w.win().scroll_of("far")), (0.0, 40.0));
    let s = drawn(&mut w);
    for list in ["near", "far"] {
        let rows: Vec<_> = s.hits.iter().filter(|hit| hit.node.as_ref().is_some_and(|n| n.as_str() == list)).collect();
        assert!(rows.len() > 2, "{list}");
        assert!(rows.iter().all(|hit| within(hit.rect, slot(&s, list))), "{list}: {rows:?}");
    }
}

#[test]
fn files_has_the_folders_and_machines_without_them_the_terminals() {
    let mut w = window(yoris_tree(&LookNumbers::default()));
    w.set_window(WINDOW, None);
    let rows = |block, without_folders| {
        let draws = Draws { without_folders, ..Draws::default() };
        ListRows::of(&w).get(block, &draws).placed.iter().map(|placed| placed.row.clone()).collect::<Vec<_>>()
    };
    let is_terminal = |row: &Row| matches!(row, Row::Terminal { .. });
    let machines = |rows: &[Row]| rows.iter().filter(|row| matches!(row, Row::Machine(_))).count();
    let (files, terminals) = (rows(Block::Files, false), rows(Block::Machines, true));
    assert_eq!((machines(&files), machines(&terminals)), (2, 2));
    assert!(!files.iter().any(is_terminal), "{files:?}");
    assert!(terminals.iter().any(is_terminal), "{terminals:?}");
}

#[test]
fn a_folded_card_is_a_strip_that_opens_again_when_pressed() {
    // The first is what ⌘B folds; this is the other.
    let sidebar = card("where", 200.0, vec![block("machines", Block::Machines)]);
    let lists = card("lists", 300.0, vec![block("who", Block::Agents)]);
    let mut w = showing(vec![sidebar, lists, block("panes", Block::Panes)]);
    let lists: NodeId = "lists".into();
    w.fold(&lists);
    let s = drawn(&mut w);
    assert!(s.places.get("lists").unwrap().folded);
    assert!(slot(&s, "lists").w < 60.0);
    assert!(!s.hits.iter().any(|hit| matches!(hit.target, Target::Agent { .. })), "no row of what is folded");
    press(&mut w, &s, |target| *target == Target::TurnFold(lists.clone()));
    let s = drawn(&mut w);
    assert_eq!(slot(&s, "lists").w, 300.0);
}

#[test]
fn a_stack_shows_one_and_its_switcher_turns_it() {
    let stack = Stack {
        nodes: vec![block("who", Block::Agents), block("where", Block::Machines)],
        first: None,
        switcher: Switcher::Top(36.0),
    };
    let lists = Node { size: Length::Fixed(300.0), ..Node::new("lists", Holds::Stack(stack)) };
    let mut w = showing(vec![lists, block("panes", Block::Panes)]);
    let listed = |s: &Scene, list| s.hits.iter().filter(|hit| list_of(&hit.target) == Some(list)).count();
    let s = drawn(&mut w);
    assert!(listed(&s, AGENTS) > 0 && listed(&s, MACHINES) == 0);
    press(&mut w, &s, |target| matches!(target, Target::TurnStack(_, node) if node.as_str() == "where"));
    let s = drawn(&mut w);
    assert!(listed(&s, AGENTS) == 0 && listed(&s, MACHINES) > 0);
}

#[test]
fn what_floats_over_the_panes_has_the_pointer_there() {
    let over = Float {
        node: block("who", Block::Agents),
        at: (Near::End, Near::Start),
        from: (16.0, 16.0),
        width: Extent::Fixed(280.0),
        height: Extent::Share(0.5),
    };
    let mut w = showing(vec![Node { floats: vec![over], ..block("panes", Block::Panes) }]);
    let s = drawn(&mut w);
    let list = slot(&s, "who");
    assert_eq!((list.w, list.right()), (280.0, WINDOW.0 - 16.0));
    let (x, y) = middle(list);
    assert_eq!(s.places.at((x, y)).unwrap().id.as_str(), "who");
    assert!(wheel(&mut w, &s.places, (x, y), 30.0), "the list's, and not the terminal's under it");
    let row = s.hits.iter().find(|hit| matches!(hit.target, Target::Agent { .. })).unwrap().rect;
    assert!(matches!(s.hit(middle(row).0, middle(row).1).unwrap().target, Target::Agent { .. }));
    assert_eq!(s.places.at((x, list.bottom() + 20.0)).unwrap().id.as_str(), "panes");
}

#[test]
fn a_window_of_one_block_draws_it_and_nothing_of_the_others() {
    for only in [Block::Panes, Block::Agents, Block::Files, Block::Account, Block::Tabs, Block::Empty] {
        let mut w = showing(vec![block("only", only)]);
        let s = drawn(&mut w);
        assert_eq!((slot(&s, "only").w, slot(&s, "only").h), WINDOW, "{only:?}");
        let lists = s.hits.iter().filter_map(|hit| list_of(&hit.target));
        match only {
            Block::Agents => assert!(lists.count() > 0),
            Block::Files => assert!(lists.into_iter().all(|list| list == MACHINES)),
            _ => assert_eq!(lists.count(), 0, "{only:?}"),
        }
        w.close_sidebar();
        assert!(w.win().sidebar_visible, "{only:?}: it has no sidebar to fold");
    }
}

#[test]
fn a_drag_in_a_narrow_window_is_kept_for_narrow_ones() {
    let narrow = Narrow { below: 900.0, size: Some(Length::Fixed(200.0)), ..Narrow::default() };
    let lists = Node { narrow: vec![narrow], ..card("lists", 300.0, vec![block("who", Block::Agents)]) };
    let mut w = showing(vec![lists, block("panes", Block::Panes)]);
    let lists: NodeId = "lists".into();
    let wide = |w: &T| w.outside().spot("lists").unwrap().slot.w;
    w.size_node(&lists, 350.0);
    assert_eq!(wide(&w), 350.0);
    w.set_window((800.0, 500.0), None);
    assert_eq!(wide(&w), 200.0, "the layout's word on narrow windows");
    w.size_node(&lists, 240.0);
    assert_eq!(wide(&w), 240.0);
    w.set_window(WINDOW, None);
    assert_eq!(wide(&w), 350.0);
}

#[test]
fn a_composer_nobody_sees_has_no_keys() {
    let mut w = window(yoris_tree(&LookNumbers::default()));
    w.set_window((1440.0, 900.0), None);
    let session = sessions()[1].id.clone();
    w.chat_go(&MachineId::of(&fingerprint(1)), &session).unwrap();
    assert!(w.chat_typing());
    w.win_mut().tree = Some(Node::new("root", Holds::Row(vec![block("panes", Block::Panes)])).into());
    assert!(!w.chat_typing(), "its layout has no chat");
}

#[test]
fn a_stack_can_put_the_names_below_its_content_or_hide_them() {
    for switcher in [Switcher::Top(36.0), Switcher::Bottom(36.0), Switcher::None] {
        let stack = Stack {
            nodes: vec![block("who", Block::Agents), block("where", Block::Machines)],
            first: Some(NodeId::from("where")),
            switcher,
        };
        let mut w = showing(vec![Node::new("lists", Holds::Stack(stack))]);
        let scene = drawn(&mut w);
        let content = scene.places.spot("where").unwrap().content;
        let names: Vec<_> = scene.hits.iter().filter(|h| matches!(h.target, Target::TurnStack(..))).collect();
        match switcher {
            Switcher::Top(_) => assert!(names.iter().all(|h| h.rect.bottom() <= content.y)),
            Switcher::Bottom(_) => assert!(names.iter().all(|h| h.rect.y >= content.bottom())),
            Switcher::None => {
                assert!(names.is_empty());
                continue;
            }
        }
        assert_eq!(names.len(), 2);
    }
}

#[test]
fn files_opens_home_when_revealed_without_changing_machines() {
    use yori_client::files::{Entry, EntryKind, Listing};
    let stack = Stack {
        nodes: vec![block("machines", Block::Machines), block("files", Block::Files)],
        first: None,
        switcher: Switcher::Top(36.0),
    };
    let mut w = showing(vec![Node::new("lists", Holds::Stack(stack))]);
    let local = w.machines.local_id().clone();
    drawn(&mut w);
    assert!(!w.files.trees.get(&local).is_some_and(|t| t.open));
    w.turn_stack("lists".into(), "files".into());
    drawn(&mut w);
    assert!(w.files.trees.get(&local).is_some_and(|t| t.open));
    let entry = Entry { name: "src".into(), kind: EntryKind::Folder, size: 1, link: false };
    w.on_listed(
        &local,
        "",
        crate::model::files::Asker::Sidebar,
        Ok(Listing { folder: "/home/example".into(), entries: vec![entry], cut: false }),
    );
    let has_entry = |w: &T, block| {
        ListRows::of(w)
            .get(block, &Draws::default())
            .placed
            .iter()
            .any(|p| matches!(&p.row, Row::Entry { name, .. } if name == "src"))
    };
    assert!(has_entry(&w, Block::Files));
    assert!(!has_entry(&w, Block::Machines));
    w.machines.collapsed.insert(local.clone());
    assert!(!has_entry(&w, Block::Files));
    w.machines.collapsed.remove(&local);
    assert!(has_entry(&w, Block::Files));
    assert!(!w.folders_shown(&local));
}

#[test]
fn folder_buttons_follow_the_machine_list() {
    use crate::model::quick_actions::{Panel, Placed};
    let (s, _) = machine_lists();
    let buttons: Vec<_> = s
        .hits
        .iter()
        .filter(|h| matches!(h.target, Target::QuickAction(Placed::Panel(Panel::Folders), _, _)))
        .map(|h| h.node.as_ref().unwrap().as_str())
        .collect();
    assert!(!buttons.is_empty());
    assert!(buttons.iter().all(|n| *n == "usual"), "{buttons:?}");
}

#[test]
fn folder_context_items_follow_the_machine_list() {
    use crate::model::workspace::files::{SidebarMenuAction, SidebarMenuTarget};
    let (s, mut w) = machine_lists();
    for list in ["usual", "sessions", "files"] {
        let hit = s
            .hits
            .iter()
            .find(|h| h.node.as_ref().is_some_and(|n| n.as_str() == list) && matches!(h.target, Target::Machine(_)))
            .unwrap();
        let Target::Machine(id) = &hit.target else { unreachable!() };
        w.open_sidebar_menu(SidebarMenuTarget::Machine(id.clone()), middle(hit.rect));
        let items = w.sidebar_menu_items();
        assert!(!items.is_empty());
        assert_eq!(items.iter().any(|item| item.action == SidebarMenuAction::ToggleFolders), list == "usual", "{list}");
    }
}

fn machine_lists() -> (Scene, T) {
    let mut sessions = block("sessions", Block::Machines);
    sessions.draws.without_folders = true;
    let mut w = showing(vec![block("usual", Block::Machines), sessions, block("files", Block::Files)]);
    (drawn(&mut w), w)
}

#[test]
fn picked_scrolls_to_the_last_agent_and_shows_it_without_changing_tabs() {
    let mut w = showing(vec![block("picked", Block::Terminal), block("panes", Block::Panes)]);
    let s = drawn(&mut w);
    let button = s.hits.iter().find(|h| matches!(h.target, Target::BlockMenu(..))).unwrap().rect;
    let tabs = w.layout.tabs().len();
    w.open_block_menu("picked".into(), button).unwrap();
    let last = |s: &Scene| s.hits.iter().any(|h| matches!(h.target, Target::NewTabItem(14, _)));
    assert!(!last(&drawn(&mut w)));
    w.new_tab_menu_step(-1);
    assert!(last(&drawn(&mut w)));
    w.new_tab_menu_pick(None).unwrap();
    assert_eq!(w.layout.tabs().len(), tabs);
    assert!(w.placement().views().blocks.iter().any(|(_, v)| v.node().as_str() == "picked"));
}

#[test]
fn browse_and_drop_in_files_leave_the_machine_toggle_alone() {
    use crate::model::settings::FolderMode;
    use crate::model::workspace::Effect;
    let (_, mut w) = machine_lists();
    let local = w.machines.local_id().clone();
    w.set_folder_mode(FolderMode::Browse);
    w.take_effects();
    w.home = Some("/home/example".into());
    w.set_default_folder_from_path(&local, std::path::Path::new("/home/example/projects")).unwrap();
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::ListFolder { machine, path, .. }
        if machine == &local && path == "projects")));
    w.browse_open(&local, None, "projects/source").unwrap();
    assert!(!w.folders_shown(&local));
    let s = drawn(&mut w);
    let files = slot(&s, "files");
    let header = s.hits.iter().find(|h| h.target == Target::Machine(local.clone()) && within(h.rect, files)).unwrap();
    assert_eq!(folder_at(&w, &s, middle(header.rect)).unwrap().folder, "projects/source");
    let crumbs: Vec<_> =
        s.hits.iter().filter(|h| matches!(&h.target, Target::FolderNav(hit) if hit.machine() == &local)).collect();
    assert!(!crumbs.is_empty());
    assert!(crumbs.iter().all(|h| within(h.rect, files)));
    assert!(crumbs.iter().any(|h| folder_at(&w, &s, middle(h.rect)).is_some_and(|d| d.folder == "projects")));
    let state = crate::model::state::state(&w, &Default::default());
    let sidebar = &state["sidebar"];
    assert_eq!(sidebar["machines"][0]["current_folder"], "projects/source");
    assert!(sidebar["files"].as_array().unwrap().iter().any(|r| r["kind"] == "nav" && r["path"] == "projects/source"));
}

#[test]
fn reordering_in_a_repeated_list_uses_only_the_target_block() {
    use crate::ui::machine_drag::machine_drop;
    let mut w = showing(vec![block("files", Block::Files), block("panes", Block::Panes), block("other", Block::Files)]);
    let mut peer = w.machines.list[1].clone();
    peer.id = MachineId::new("sandbox");
    let sandbox = peer.id.clone();
    w.machines.list.push(peer);
    w.machines.set_sandbox_id(Some(sandbox.clone()));
    let s = drawn(&mut w);
    let files = slot(&s, "files");
    let other = slot(&s, "other");
    assert_eq!(w.machines.list[1].id, sandbox);
    let at = (middle(files).0, files.bottom() - 10.);
    let drop = machine_drop(&s, &w, &sandbox, at).unwrap();
    assert!(within(drop.line, files));
    assert_eq!(drop.to, 3);
    let second = machine_drop(&s, &w, &sandbox, (middle(other).0, at.1)).unwrap();
    assert!(within(second.line, other));
    assert_eq!(second.to, drop.to);
    assert!(machine_drop(&s, &w, &sandbox, (middle(slot(&s, "panes")).0, at.1)).is_none());
    assert!(w.machines.move_row(&sandbox, drop.to));
    assert_eq!(w.saved().window.machine_order.last().unwrap(), sandbox.as_str());
}
