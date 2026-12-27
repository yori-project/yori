//! The launch cache's tests.

use super::*;
use yori_client::{Axis, Node, PaneId, Ratio, Role, SplitId, Tab, TabId};

fn session(name: &str, tabs: usize) -> SessionView {
    let id = SessionId::new(format!("#{:016x}", name.len() as u64 + 1));
    let terminal = Terminal {
        id: TerminalId::new(format!("{name}-1")),
        session: id.clone(),
        name: "1".into(),
        folder: Some(PathBuf::from("/srv/api")),
        command: "sh".into(),
        title: Some("cargo run".into()),
        size: Size::new(80, 24),
        state: TerminalState::Exited { code: Some(3), ended_by: None },
        driver: None,
        watchers: Vec::new(),
        keep: true,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    };
    let tab = |_| {
        let (a, b) = (PaneId::fresh(), PaneId::fresh());
        Tab {
            id: TabId::fresh(),
            root: Node::Split {
                id: SplitId::fresh(),
                axis: Axis::Down,
                ratio: Ratio::new(0.25).unwrap(),
                first: Box::new(Node::Pane { id: a, terminal: terminal.id.clone() }),
                second: Box::new(Node::Pane { id: b, terminal: TerminalId::new("other") }),
            },
        }
    };
    SessionView {
        id,
        name: name.into(),
        terminals: vec![terminal.clone()],
        structure: Structure { tabs: (0..tabs).map(tab).collect(), read_only: None, kept_unseen: 0 },
        shared: true,
        source: Source::Listed { role: Role::Editor },
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yori-app-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_machines_sessions_tabs_and_pins_read_back_as_written() {
    let dir = scratch("round");
    let key = MachineId::new("4f2c91d077aba91e");
    let sessions = vec![session("api", 2), session("docs", 0)];
    let pins = Pins {
        pinned: vec![
            Pinned::Pin(Pin { id: PinId::fresh(), folder: "/srv/api".into() }),
            Pinned::Group(Group {
                id: GroupId::fresh(),
                name: "Client work".into(),
                pins: vec![
                    Pin { id: PinId::fresh(), folder: "/a".into() },
                    Pin { id: PinId::fresh(), folder: "/b".into() },
                ],
            }),
        ],
        read_only: None,
        kept_unseen: 0,
    };
    let cached = Cached::of(&key, "build", false, &sessions, Some(&pins));
    write(&dir, &cached).unwrap();
    let back = load(&dir);
    assert_eq!(back, vec![cached]);
    let read = back[0].sessions();
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].structure, sessions[0].structure, "the tabs and splits, ids and all");
    assert!(read[0].shared, "whether it was shared");
    assert_eq!(read[0].source, Source::LaunchCache, "the cache's own, with no role");
    assert_eq!(read[0].terminals[0].state, TerminalState::Exited { code: Some(3), ended_by: None });
    assert_eq!(read[0].terminals[0].title.as_deref(), Some("cargo run"));
    assert_eq!(back[0].pins(), Some(pins));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(dir.join("4f2c91d077aba91e.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_cache_is_bounded_per_machine_and_in_machines_and_a_bad_file_is_left_alone() {
    let dir = scratch("bounds");
    // 64 KiB titles: 40 sessions don't fit in 1 MiB; those with no tabs go first.
    let mut sessions: Vec<SessionView> = (0..40).map(|i| session(&format!("s{i}"), (i % 2) as usize)).collect();
    for s in &mut sessions {
        s.terminals[0].title = Some("x".repeat(64 << 10));
    }
    let cached = Cached::of(&MachineId::new("00000000000000aa"), "big", false, &sessions, None);
    let bytes = cached.encode();
    assert!(bytes.len() <= MAX_BYTES, "{}", bytes.len());
    let kept: Cached = serde_json::from_slice(&bytes).unwrap();
    assert!(kept.sessions.iter().all(|s| !s.tabs.is_empty()), "sessions with tabs kept first");
    assert!(kept.sessions.len() > 5 && kept.sessions.len() < 20, "{}", kept.sessions.len());

    for i in 0..(MAX_MACHINES + 3) {
        let key = MachineId::new(format!("{i:016x}"));
        write(&dir, &Cached::of(&key, &format!("m{i}"), false, &[], None)).unwrap();
    }
    let files = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(files, MAX_MACHINES, "the least recently answered dropped");
    assert_eq!(load(&dir).len(), MAX_MACHINES);
    // Damaged, renamed or too big: not shown, and left alone.
    std::fs::write(dir.join("00000000000000ff.json"), "not json").unwrap();
    std::fs::write(dir.join("00000000000000fe.json"), vec![b' '; MAX_BYTES + 1]).unwrap();
    let other = Cached::of(&MachineId::new("0000000000000001"), "x", false, &[], None);
    std::fs::write(dir.join("0000000000000002.json"), serde_json::to_vec(&other).unwrap()).unwrap();
    let shown = load(&dir);
    assert!(shown.iter().all(|c| c.machine != "00000000000000ff" && c.machine != "0000000000000002"));
    assert_eq!(std::fs::read_to_string(dir.join("00000000000000ff.json")).unwrap(), "not json");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_machine_forgotten_has_its_file_removed_and_the_next_launch_shows_nothing_of_it() {
    let dir = scratch("forget");
    let (build, studio) = (MachineId::new("00000000000000b1"), MachineId::new("00000000000000b2"));
    write(&dir, &Cached::of(&build, "build", false, &[session("api", 1)], None)).unwrap();
    write(&dir, &Cached::of(&studio, "studio", false, &[session("web", 1)], None)).unwrap();
    {
        // Through the writer, as the window does: after a write still waiting.
        let writer = Writer::start(dir.clone()).unwrap();
        writer.write(Cached::of(&build, "build", false, &[session("api", 2)], None));
        writer.forget(build.clone());
    }
    let shown: Vec<String> = load(&dir).into_iter().map(|c| c.name).collect();
    assert_eq!(shown, ["studio"]);
    // Again, or one never kept, or not a machine's key: nothing to do.
    forget(&dir, &build).unwrap();
    forget(&dir, &MachineId::new("../../etc")).unwrap();
    assert_eq!(load(&dir).len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_an_older_app_wrote_reads_back_and_one_that_doesnt_say_shared_reads_as_shared() {
    // As 0.1.2 wrote it: `shared` said for each session; and an older
    // app's, which doesn't say.
    let file = |shared: &str| {
        format!(
            r##"{{"version":1,"machine":"00000000000000c1","name":"build","here":false,"shared":false,
            "sessions":[{{"id":"#1","name":"api","terminals":[],"tabs":[]{shared}}}]}}"##
        )
    };
    let read = |text: String| serde_json::from_str::<Cached>(&text).unwrap().sessions();
    assert!(!read(file(r#","shared":false"#))[0].shared, "solo, as 0.1.2 said it");
    assert!(read(file(r#","shared":true"#))[0].shared);
    assert!(read(file(""))[0].shared, "not said: its kept tabs its machine's");
    assert_eq!(read(file(""))[0].source, Source::LaunchCache);
}
