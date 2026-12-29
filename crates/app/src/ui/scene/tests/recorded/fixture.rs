//! The window every recording starts from: three machines with sessions,
//! pins, a group and open folders, agents in most states, and a tab of two
//! panes whose session has a chat and a helper. More than its sidebar
//! holds, so both its lists scroll.

use crate::model::chat::ChatNotice;
use crate::model::files::Asker;
use crate::model::layout::PaneId;
use crate::model::machines::{MachineId, Reach, tests_support::fingerprint};
use crate::model::workspace::tests::{T, connected, listed_again, started};
use bytes::Bytes;
use std::time::{Duration, Instant, SystemTime};
use yori_client::files::{Entry, EntryKind, Listing};
use yori_client::orchestrate::ScreenText;
use yori_client::session_chat::{ChatEvent, ChatStatus, DeviceNames, Entry as Said, Happened, MessageNumber};
use yori_client::session_chat::{Placed, Standing};
use yori_client::{Agent, AgentNeeds, AgentState, Event, Gives, Group, GroupId, Machine, Pin, PinId, Pinned, Pins};
use yori_client::{Role, Session, SessionId, Size, Terminal, TerminalId, TerminalState};

const ME: [u8; 32] = [1; 32];
const KAI: [u8; 32] = [2; 32];
/// Noon, two days into 1970: one date in every zone.
const LONG_AGO: u64 = 36 * 60 * 60 * 1000;

/// This machine, with everything on it.
pub(super) fn this_machine() -> MachineId {
    MachineId::of(&fingerprint(1))
}

/// A machine of this home's that answers.
pub(super) fn build() -> MachineId {
    MachineId::of(&fingerprint(3))
}

/// The window, its size and sidebar for the case to choose.
pub(super) fn window() -> T {
    // SAFETY: the first thing the test does, on its own thread, before
    // anything of it reads a time.
    unsafe { std::env::set_var("TZ", "UTC") };
    let mut w = connected(None, vec![]);
    w.win_mut().quick_start = None;
    w.win_mut().window_focused = true;
    let first = driven(&mut w);
    w.run(crate::model::commands::Command::SplitRight, &[]).unwrap();
    driven(&mut w);
    w.layout.focus(first);
    other_machines(&mut w);
    this_machines_sessions(&mut w, first);
    folders(&mut w);
    w.take_effects();
    w
}

/// The terminal asked for starts, driven from here: a change of its pane's
/// size is told its daemon.
pub(super) fn driven(w: &mut T) -> PaneId {
    let pane = started(w);
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    let said = Event::Redraw(Bytes::from_static(b"$ make\r\nall built\r\n$ "));
    w.on_pane_event(pane, said);
    pane
}

fn terminal(session: &str, id: &str) -> Terminal {
    Terminal {
        id: TerminalId::new(id),
        session: SessionId::new(session),
        name: id.into(),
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
    }
}

fn session(id: &str, terminals: Vec<Terminal>) -> Session {
    Session {
        id: SessionId::new(id),
        name: id.into(),
        terminals,
        structure: Default::default(),
        role: Role::Owner,
        shared: true,
    }
}

/// A session of one agent, which says it is `state`.
pub(super) fn agent(id: &str, state: AgentState) -> Session {
    let says = Agent {
        state,
        needs: (state == AgentState::Blocked).then_some(AgentNeeds::Permission),
        app: Some("bot".into()),
        title: Some(format!("{id} at work")),
        msg: None,
        progress: None,
        turn: 1,
        held_when_heard: Duration::from_secs(150),
        heard: Instant::now(),
        seen: 0,
        asked_at: None,
        moved_since_asked: false,
    };
    session(id, vec![Terminal { agent: Some(says), ..terminal(id, &format!("{id}/bot")) }])
}

fn machine(name: &str, n: u8, gives: Gives) -> Machine {
    Machine {
        name: name.into(),
        fingerprint: fingerprint(n),
        addresses: vec!["192.0.2.7:4710".into()],
        gives,
        ssh: None,
        // Two days and a half: said in days, whenever this runs.
        last_seen: Some(SystemTime::now() - Duration::from_secs(60 * 60 * 60)),
        let_in: vec![],
        relay: None,
    }
}

fn other_machines(w: &mut T) {
    let shared = Gives::Sessions(Vec::new());
    w.on_machines(vec![
        machine("build", 3, Gives::Owner),
        machine("old-laptop", 5, Gives::Owner),
        machine("kai-box", 4, shared),
    ]);
    w.on_machine_reach(&build(), Reach::online(Duration::from_millis(18)));
    let offline = Reach::Offline { why: "no answer".into(), silent: true, last_seen: None };
    w.on_machine_reach(&MachineId::of(&fingerprint(5)), offline);
    w.on_machine_sessions(&build(), vec![session("deploy", vec![terminal("deploy", "d1"), terminal("deploy", "d2")])]);
    let pairing = vec![session("pairing", vec![terminal("pairing", "p1")])];
    w.on_machine_sessions(&MachineId::of(&fingerprint(4)), pairing);
}

/// The tab's session with a helper of its first terminal, four plain ones,
/// and an agent in each state that stands still.
fn this_machines_sessions(w: &mut T, first: PaneId) {
    let parent = w.panes[&first].terminal.clone();
    let mut sessions = listed_again(w.local_sessions());
    let own = &mut sessions[0];
    let mut helper = terminal(own.id.as_str(), "helper");
    helper.parent = parent;
    own.terminals.push(helper);
    for name in ["web", "docs", "notes", "scratch"] {
        sessions.push(session(name, vec![terminal(name, &format!("{name}-1"))]));
    }
    for (name, state) in [("ask", AgentState::Blocked), ("idle", AgentState::Idle), ("done", AgentState::Done)] {
        sessions.push(agent(name, state));
    }
    w.on_sessions(sessions);
}

/// `n` more agents on `build`.
pub(super) fn more_agents(w: &mut T, n: usize) {
    let agents = (0..n).map(|i| agent(&format!("bot-{i}"), AgentState::Idle)).collect();
    w.on_machine_sessions(&build(), agents);
}

/// No agent anywhere.
pub(super) fn no_agents(w: &mut T) {
    let mut sessions = listed_again(w.local_sessions());
    sessions.retain(|s| s.terminals.iter().all(|t| t.agent.is_none()));
    w.on_sessions(sessions);
}

/// The pin that stands alone on this machine, whose files are shown.
pub(super) fn open_pin() -> PinId {
    PinId::parse("#0000000000000001").unwrap()
}

/// This machine's pins, one open, and its home's folders.
fn folders(w: &mut T) {
    let here = this_machine();
    let pin = |n: u32, folder: &str| Pin { id: PinId::parse(&format!("#{n:016x}")).unwrap(), folder: folder.into() };
    let group = Group {
        id: GroupId::parse("#00000000000000aa").unwrap(),
        name: "work".into(),
        pins: vec![pin(2, "/home/me/web"), pin(3, "/srv/site")],
    };
    let pinned = vec![Pinned::Pin(pin(1, "/home/me/api")), Pinned::Group(group)];
    w.on_machine_pins(&here, Some(Pins { pinned, read_only: None, kept_unseen: 0 }));
    w.run(crate::model::commands::Command::ToggleFolders, &[here.to_string()]).unwrap();
    w.toggle_pin_files(&here, open_pin()).unwrap();
    let listing = |folder: &str, names: &[&str]| Listing {
        folder: folder.into(),
        entries: names.iter().map(|name| entry(name)).collect(),
        cut: false,
    };
    let home = listing("/home/me", &["api/", "photos/", "web/", "todo.txt"]);
    w.on_listed(&here, "", Asker::Sidebar, Ok(home));
    w.on_listed(&here, "api", Asker::Sidebar, Ok(listing("/home/me/api", &["src/", "tests/", "README"])));
}

/// An entry of a folder: a folder's name ends in `/`.
fn entry(name: &str) -> Entry {
    let kind = if name.ends_with('/') { EntryKind::Folder } else { EntryKind::File };
    Entry { name: name.trim_end_matches('/').into(), kind, size: 1, link: false }
}

/// The focused pane's session's chat open beside the panes, twelve things
/// said in it.
pub(super) fn chat(w: &mut T) {
    w.run(crate::model::commands::Command::Chat, &[]).unwrap();
    let key = w.chat_key_here().unwrap();
    w.on_chat(ChatNotice::Names { key: key.clone(), names: DeviceNames::for_tests(ME, &[(KAI, "kai")]) });
    let status = ChatStatus {
        standing: Standing::Inside,
        devices: vec![ME, KAI],
        waiting: vec![],
        held_back: vec![],
        restarted: None,
        roles: vec![(ME, Role::Owner), (KAI, Role::Editor)],
        unread: 0,
        adding: vec![],
    };
    w.on_chat(ChatNotice::Event { key: key.clone(), event: ChatEvent::Status(status) });
    for order in 1..=12 {
        let number = MessageNumber { chat: vec![1], sender: KAI, counter: order };
        let what = Happened::Message { number, sent_at: LONG_AGO, text: format!("line {order}\nmore"), terminal: None };
        let event = ChatEvent::Kept(Said { placed: Placed::Ordered { order, at: LONG_AGO }, what });
        w.on_chat(ChatNotice::Event { key: key.clone(), event });
    }
    w.on_chat(ChatNotice::Event { key, event: ChatEvent::UpToDate });
    w.take_effects();
}

/// As [`chat`], taking the room.
pub(super) fn chat_expanded(w: &mut T) {
    chat(w);
    w.run(crate::model::commands::Command::ExpandChat, &[]).unwrap();
}

/// The focused pane's helper's log open beside the panes.
pub(super) fn shells(w: &mut T) {
    let pane = super::app::focused(w);
    w.shells_button_click(pane);
    let screen = ScreenText {
        history: vec!["booting".into()],
        lines: vec!["listening on :3000".into()],
        cursor: (0, 1),
        cols: 80,
        rows: 1,
        title: None,
        folder: None,
        alternate: false,
        agent: None,
    };
    let here = this_machine();
    assert!(w.on_shell_read(&here, &TerminalId::new("helper"), Ok(screen)), "the helper's log is shown");
    w.take_effects();
}

/// An extension open beside the panes.
pub(super) fn extension(w: &mut T) {
    w.win_mut().panel.run_sample();
}

/// Direct paths are off, which the note says.
pub(super) fn note(w: &mut T) {
    w.machines.direct_paths = yori_client::DirectPaths::OffNetworksUnreadable;
}
