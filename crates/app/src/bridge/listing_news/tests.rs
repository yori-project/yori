use super::super::Bridge;
use super::super::played_daemon::{Connection, play, released};
use super::Notice;
use yori_client::{Removal, TerminalId};
use yori_proto as proto;

/// Terminal `id` of session 7, running.
fn running(id: u64) -> proto::TerminalInfo {
    proto::TerminalInfo {
        id,
        number: id as u32,
        name: None,
        command: "/bin/sh".into(),
        folder: None,
        title: None,
        cols: 80,
        rows: 24,
        state: proto::TerminalState::Running,
        approximate: false,
        cap_hit: false,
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

fn api() -> proto::SessionInfo {
    proto::SessionInfo {
        id: 7,
        name: "api".into(),
        members: Vec::new(),
        terminals: vec![running(1), running(2)],
        structure: Default::default(),
        role: Some(proto::Role::Owner),
        shared: false,
    }
}

/// Whether `notice` is a list of this machine's sessions (api), and
/// whether it lists `terminal`.
fn lists(notice: &Notice, terminal: &TerminalId) -> Option<bool> {
    let Notice::Sessions(sessions) = notice else { return None };
    let api = sessions.iter().find(|s| s.name == "api")?;
    Some(api.terminals.iter().any(|t| &t.id == terminal))
}

fn removes(notice: &Notice, gone: &TerminalId) -> bool {
    matches!(notice, Notice::Removed { removal: Removal::Removed { terminal, .. }, .. } if terminal == gone)
}

#[test]
fn a_removal_is_told_before_the_list_without_its_terminal() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _in = runtime.enter();
    let removed = proto::Change::TerminalRemoved { session: 7, terminal: 1, by: None };
    let connection = Connection {
        build: released("aaaaaaa"),
        files: None,
        forwards: Vec::new(),
        lacks: &[],
        sessions: vec![api()],
        then: vec![removed],
    };
    let played = play(vec![connection]);
    let mut options = yori_client::Options::new(&played.home);
    // Never a real daemon started in its place.
    options.start_again = false;
    let (woken, wakes) = std::sync::mpsc::channel();
    let mut bridge = Bridge::start(options, Default::default(), move || {
        let _ = woken.send(());
    })
    .unwrap();
    let gone = TerminalId::new(proto::id_address(1));
    let mut told = Told { bridge: &mut bridge, wakes, notices: Vec::new() };
    told.until("a list with it", |n| lists(n, &gone) == Some(true));
    // Removed once a list with it was told: the list without it comes
    // after the removal.
    played.tell.notify_one();
    told.until("a list without it", |n| lists(n, &gone) == Some(false));
    let list = told.notices.iter().position(|n| lists(n, &gone) == Some(false));
    let removal = told.notices.iter().position(|n| removes(n, &gone));
    assert!(removal.is_some_and(|r| Some(r) < list), "{:?}", told.notices);
}

#[test]
fn handover_privacy_is_unknown_on_a_peer_without_shared_capability() {
    for (lacks, expected) in [(&["shared"][..], false), (&["checked-agent-handover"][..], false), (&[][..], true)] {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _entered = runtime.enter();
        let connection = Connection {
            build: released("aaaaaaa"),
            files: None,
            forwards: Vec::new(),
            lacks,
            sessions: vec![api()],
            then: Vec::new(),
        };
        let played = play(vec![connection]);
        let mut options = yori_client::Options::new(&played.home);
        options.start_again = false;
        let (woken, wakes) = std::sync::mpsc::channel();
        let mut bridge = Bridge::start(options, Default::default(), move || {
            let _ = woken.send(());
        })
        .unwrap();
        let mut told = Told { bridge: &mut bridge, wakes, notices: Vec::new() };
        told.until("privacy capability", |notice| {
            matches!(notice,
            Notice::SessionPrivacyKnown { known, .. } if *known == expected)
        });
    }
}

/// What the bridge told, in order.
struct Told<'a> {
    bridge: &'a mut Bridge,
    wakes: std::sync::mpsc::Receiver<()>,
    notices: Vec<Notice>,
}

impl Told<'_> {
    /// Take the bridge's notices until one is `wanted`.
    fn until(&mut self, what: &str, wanted: impl Fn(&Notice) -> bool) {
        let started = std::time::Instant::now();
        while !self.notices.iter().any(&wanted) {
            let left = std::time::Duration::from_secs(10).saturating_sub(started.elapsed());
            self.wakes.recv_timeout(left).unwrap_or_else(|_| panic!("{what} never told: {:?}", self.notices));
            self.notices.extend(self.bridge.notices());
        }
    }
}
