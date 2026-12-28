//! The saved state through the workspace: read, restored, written again.

use super::super::super::keymap::{Keymap, Platform};
use super::super::super::machines::MachineId;
use super::super::super::persist::{COPY_FILE, Opened, STATE_FILE, Saving, Store};
use super::super::Workspace;
use super::super::tests::{dialed, geometry, terminal};
use yori_client::{Session, SessionId, Size, Terminal, TerminalId, TerminalState};

/// A layout as 0.1.1 wrote it, every part of it set: this machine's
/// session `#…a1` solo with a tab of its own, shown and with focus, and the
/// machine `build` (`0303…`) starred, with a folder and a file open.
const AS_0_1_1_WROTE_IT: &str = include_str!("../../../../golden/0.1.1/layout.json");

/// Session `#…a1` as its machine lists it, solo, with the two terminals
/// the layout places.
fn listed() -> Session {
    let id = SessionId::new("#00000000000000a1");
    let running = |t: &str| Terminal {
        id: TerminalId::new(t),
        session: id.clone(),
        name: t.into(),
        folder: None,
        command: "sh".into(),
        title: None,
        size: Size::new(80, 24),
        state: TerminalState::Running,
        driver: None,
        watchers: Vec::new(),
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    };
    Session {
        id: id.clone(),
        name: "api".into(),
        terminals: vec![running("#00000000000000e5"), running("#00000000000000e6")],
        shared: false,
        ..terminal("x", TerminalState::Running)
    }
}

/// The app opens on it, hears its machines and sessions, and writes it
/// again: exactly as it was, but for the list of features it needs and which
/// save it is.
#[test]
fn a_layout_as_0_1_1_wrote_it_is_restored_and_written_back_as_it_was() {
    let dir = std::env::temp_dir().join(format!("yori-app-workspace-0-1-1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(COPY_FILE), AS_0_1_1_WROTE_IT).unwrap();
    let Opened { mut store, saved: read, .. } = Store::open(&dir);
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), read, "box".into(), Some("/home/me".into()));
    w.set_geometry(geometry());
    w.on_this_machine(MachineId::new("4f2c91d077aba91e".to_string()), "box".into());
    w.on_connected();
    w.on_sessions(vec![listed()]);
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner)]);
    assert_eq!(store.save(w.saved()).unwrap(), Saving::Written { replaced: Vec::new(), copy_behind: None });
    let want: serde_json::Value = serde_json::from_str(AS_0_1_1_WROTE_IT).unwrap();
    for file in [STATE_FILE, COPY_FILE] {
        let mut written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(file)).unwrap()).unwrap();
        let keys = written.as_object_mut().unwrap();
        assert_eq!(keys.remove("required"), Some(serde_json::json!([])));
        assert!(keys.remove("save").is_some());
        assert_eq!(keys.remove("copies").is_some(), file == STATE_FILE);
        assert_eq!(written, want, "{file}: {}", serde_json::to_string_pretty(&written).unwrap());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Folders kept shown are listed once their machine answers, though its
/// sessions were heard before that.
#[test]
fn folders_shown_before_a_restart_are_listed_once_their_machine_answers() {
    use super::super::super::machines::Reach;
    use super::super::Effect;
    let machines = || vec![dialed("build", 3, yori_client::Gives::Owner)];
    let open = |saved| {
        let mut w = Workspace::new(Keymap::defaults(Platform::Mac), saved, "box".into(), Some("/home/me".into()));
        w.set_geometry(geometry());
        w.on_connected();
        w.on_machines(machines());
        w
    };
    let mut before = open(None);
    let build = before.machines.list[1].id.clone();
    before.on_machine_reach(&build, Reach::online(Default::default()));
    before.run(crate::model::commands::Command::ToggleFolders, &["build".into()]).unwrap();

    let mut w = open(Some(before.saved()));
    w.on_machine_sessions(&build, Vec::new());
    let listed = |w: &mut Workspace| {
        let asked =
            |e: &Effect| matches!(e, Effect::ListFolder { machine, path, .. } if machine == &build && path.is_empty());
        w.take_effects().iter().filter(|e| asked(e)).count()
    };
    assert_eq!(listed(&mut w), 0, "it doesn't answer yet");
    w.on_machine_reach(&build, Reach::online(Default::default()));
    assert_eq!(listed(&mut w), 1);
}
