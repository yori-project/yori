//! The person card as the window draws it.

use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::{MachineId, Reach, tests_support::fingerprint};
use crate::model::person_card::{Hit, Place};
use crate::model::share::tests_support::previewed;
use crate::model::share::{Access, ShareNotice};
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Look, Scene, Target, build, geometry};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
use std::time::{Duration, Instant};
use yori_client::{
    Event, GivenSession, Member, MemberId, Role, Session, SessionId, Size, Terminal, TerminalId, TerminalState,
    Trusted, TrustedMember,
};

/// A laptop owning build, its `far` open, kai (an editor there) watching
/// it, who has access read, and kai's card open.
pub(in crate::ui) fn role_card() -> (Workspace, MachineId) {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "laptop".into(), Some("/home/me".into()));
    w.win_mut().window = (1400.0, 800.0);
    w.set_geometry(geometry(&w, &Theme::dark(), (8.0, 20.0)));
    w.on_this_machine(MachineId::of(&fingerprint(1)), "laptop".into());
    w.on_connected();
    w.on_sessions(Vec::new());
    w.on_machines(vec![yori_client::Machine {
        name: "build".into(),
        fingerprint: fingerprint(3),
        addresses: vec!["10.0.0.3:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }]);
    let build = MachineId::of(&fingerprint(3));
    w.on_machine_reach(&build, Reach::online(Duration::from_millis(3)));
    w.on_machine_sessions(&build, vec![far()]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    w.on_pane_event(
        pane,
        Event::Watchers(vec![member(1, "laptop", Role::Owner, true), member(2, "kai", Role::Editor, false)]),
    );
    w.open_person(Place::PaneBar { pane, key: fingerprint(2) });
    w.share_turn(Instant::now());
    w.on_share(ShareNotice::Read { machine: build.clone(), read: 1, result: Ok(kai_edits_far()) });
    w.take_effects();
    (w, build)
}

async fn asking_on_build() -> (Workspace, MachineId) {
    let (mut w, build) = role_card();
    w.person_card_ask_remove();
    let by = w
        .take_effects()
        .into_iter()
        .find_map(|e| match e {
            crate::model::workspace::Effect::Share(crate::model::share::ShareEffect::Preview { by, .. }) => Some(by),
            _ => None,
        })
        .expect("a preview asked");
    let result = Ok(previewed("kai", fingerprint(2), &SessionId::new("far")).await);
    w.on_share(ShareNotice::Previewed { machine: build.clone(), who: fingerprint(2), by, result });
    (w, build)
}

fn member(id: u64, name: &str, role: Role, you: bool) -> Member {
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint: Some(fingerprint(id as u8)),
        role,
        is_you: you,
        counted_as: None,
        this_connection: false,
    }
}

fn kai_edits_far() -> Access {
    let given = GivenSession { session: SessionId::new("far"), name: None, role: Role::Editor };
    let kai = TrustedMember {
        name: "kai".into(),
        fingerprint: fingerprint(2),
        since: std::time::SystemTime::UNIX_EPOCH,
        sessions: vec![given],
    };
    Access { trusted: Trusted { devices: vec![], members: vec![kai] }, invites: vec![] }
}

fn far() -> Session {
    Session {
        id: SessionId::new("far"),
        name: "far".into(),
        terminals: vec![Terminal {
            id: TerminalId::new("far"),
            session: SessionId::new("far"),
            name: "far".into(),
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
        }],
        structure: Default::default(),
        role: Role::Owner,
        shared: true,
    }
}

fn drawn(w: &mut Workspace) -> Scene {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    w.set_geometry(geometry(w, &theme, (8.0, 20.0)));
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    build(w, &look, &mut Fonts::bundled())
}

/// Whether the scene takes a click on Remove's question.
fn answerable(s: &Scene) -> (bool, bool) {
    let has = |hit: Hit| s.hits.iter().any(|h| h.target == Target::PersonCard(hit.clone()));
    (has(Hit::ConfirmRemove), has(Hit::Keep))
}

/// Whether the card draws `words`.
fn says(s: &Scene, words: &str) -> bool {
    let card = s.hits.iter().find(|h| h.target == Target::PersonCard(Hit::Card)).expect("the card drawn").rect;
    s.items.iter().any(|i| {
        matches!(i, crate::ui::scene::Item::Text { x, baseline, text, .. }
            if text.text().contains(words) && card.contains(*x, *baseline))
    })
}

#[tokio::test]
async fn removes_question_waits_and_says_why_while_the_machine_cant_be_asked() {
    let (mut w, build) = asking_on_build().await;
    let s = drawn(&mut w);
    assert!(!s.person_card_lost, "kai's card drawn");
    assert_eq!(answerable(&s), (true, true), "Remove kai from api and Keep take clicks");
    assert!(!says(&s, "build isn't answering"));
    w.on_machine_reach(&build, Reach::NotAnswering);
    let s = drawn(&mut w);
    assert_eq!(answerable(&s), (false, false), "both wait");
    assert!(says(&s, "Remove kai from far"), "still drawn, waiting");
    assert!(says(&s, "build isn't answering"));
}
