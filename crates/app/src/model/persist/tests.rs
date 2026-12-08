//! `layout.json`'s tests.

use super::*;

fn sample() -> Saved {
    Saved {
        version: VERSION,
        window: SavedWindow {
            width: 1200.0,
            height: 800.0,
            x: Some(10),
            y: None,
            sidebar_width: 260.0,
            sidebar_visible: true,
            star: Some("4f2c91d077aba91e".into()),
            machine_order: vec!["0303030303030303".into()],
            collapsed: Vec::new(),
            known_machines: Vec::new(),
            agent_starts: Default::default(),
            diff_layout: Some("side-by-side".into()),
            agents_order: Some("machine".into()),
            agents_mine_only: true,
        },
        groups: vec![SavedPlace { machine: "4f2c91d077aba91e".into(), session: "#00000000000000a1".into() }],
        hidden: Vec::new(),
        selected: Some(SavedTabRef {
            machine: "4f2c91d077aba91e".into(),
            session: "#00000000000000a1".into(),
            tab: "#00000000000000b2".into(),
        }),
        focus: vec![SavedFocus {
            machine: "4f2c91d077aba91e".into(),
            session: "#00000000000000a1".into(),
            tab: "#00000000000000b2".into(),
            pane: "#00000000000000c3".into(),
        }],
        tabs: Vec::new(),
        active: 0,
        files: SavedFiles {
            folders: vec!["0303030303030303".into()],
            viewers: vec![SavedViewer {
                window: None,
                machine: "0303030303030303".into(),
                path: "src/main.rs".into(),
                session: None,
            }],
            ..SavedFiles::default()
        },
        layouts: vec![SavedLayout {
            machine: "4f2c91d077aba91e".into(),
            session: "#00000000000000a1".into(),
            tabs: vec![super::super::cache::CTab {
                id: "#00000000000000b2".into(),
                root: super::super::cache::CNode::Split {
                    id: "#00000000000000d4".into(),
                    axis: "down".into(),
                    ratio: 0.25,
                    first: Box::new(super::super::cache::CNode::Pane {
                        id: "#00000000000000c3".into(),
                        terminal: "#00000000000000e5".into(),
                    }),
                    second: Box::new(super::super::cache::CNode::Pane {
                        id: "#00000000000000c4".into(),
                        terminal: "#00000000000000e6".into(),
                    }),
                },
            }],
            known: vec!["#00000000000000e5".into(), "#00000000000000e6".into()],
        }],
        windows: vec![SavedAppWindow {
            id: "w1".into(),
            width: 1200.0,
            height: 800.0,
            x: Some(10),
            y: None,
            full_screen: false,
            sidebar_width: 260.0,
            sidebar_visible: true,
            tabs: vec![SavedTabRef {
                machine: "4f2c91d077aba91e".into(),
                session: "#00000000000000a1".into(),
                tab: "#00000000000000b2".into(),
            }],
            selected: None,
        }],
    }
}

#[test]
fn a_layout_round_trips_through_the_file() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    write(&path, &sample()).unwrap();
    assert_eq!(load(&path), Loaded::Saved(sample()));
    let text = std::fs::read_to_string(&path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(value.get("tabs").is_none(), "no part 1 tabs in this format: {text}");
    assert_eq!(value["layouts"][0]["tabs"][0]["root"]["split"]["axis"], "down", "a solo session's own: {text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_agents_views_choices_round_trip_and_a_file_without_them_reads_the_defaults() {
    use super::super::agents_view::Order;
    let dir = std::env::temp_dir().join(format!("yori-app-persist-agents-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    write(&path, &sample()).unwrap();
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!((saved.window.agents_order(), saved.window.agents_mine_only), (Order::Machine, true));
    // The defaults aren't written; an older file (or one with a word
    // this build doesn't know) reads as by urgency, every agent.
    let mut plain = sample();
    plain.window.agents_order = None;
    plain.window.agents_mine_only = false;
    write(&path, &plain).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("agents_order") && !text.contains("agents_mine_only"), "{text}");
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!((saved.window.agents_order(), saved.window.agents_mine_only), (Order::Urgency, false));
    let odd =
        text.replacen("\"sidebar_visible\": true", "\"sidebar_visible\": true, \"agents_order\": \"sideways\"", 1);
    assert_ne!(odd, text);
    std::fs::write(&path, odd).unwrap();
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!(saved.window.agents_order(), Order::Urgency);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_part_1_layout_is_read_with_its_tabs_to_move() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-part1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    let part1 = serde_json::json!({
        "version": 1,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "tabs": [{"root": {"split": {"axis": "right", "ratio": 0.4,
            "first": {"pane": {"terminal": "api"}}, "second": {"pane": {"terminal": null}}}}, "focus": 1}],
        "active": 0,
    });
    std::fs::write(&path, part1.to_string()).unwrap();
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!(saved.version, PART_1);
    assert_eq!(saved.tabs.len(), 1);
    assert!(saved.groups.is_empty() && saved.selected.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_layout_this_version_cant_read_is_kept_and_never_written_over() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    for (text, says) in [
        ("{\"version\": 99, \"tabs\": []}", "newer Yori (format 99"),
        ("not json", "can read"),
        ("{\"tabs\": 1}", "doesn't read"),
    ] {
        std::fs::write(&path, text).unwrap();
        let (store, saved) = Store::open(&path);
        assert_eq!(saved, None);
        let why = store.problem().expect("a problem").to_string();
        assert!(why.contains(says) && why.contains("left as it is"), "{why}");
        assert!(!store.save(&sample()).unwrap(), "saved over it");
        drop(Saver::start(store.clone()).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "written over");
    }
    std::fs::remove_file(&path).unwrap();
    let (store, saved) = Store::open(&path);
    assert_eq!((saved, store.problem()), (None, None));
    let saver = Saver::start(store).unwrap();
    saver.save(sample());
    drop(saver);
    assert_eq!(load(&path), Loaded::Saved(sample()));
    std::fs::remove_dir_all(&dir).unwrap();
}
