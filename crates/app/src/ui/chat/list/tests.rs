//! The chat's list as the window draws it.

use crate::model::chat::ChatNotice;
use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::{MachineId, tests_support::fingerprint};
use crate::model::person_card::Place;
use crate::model::theme::Theme;
use crate::model::workspace::{Effect, Workspace};
use crate::ui::scene::{Look, Scene, Target, build, geometry};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
use yori_client::session_chat::{ChatEvent, ChatStatus, DeviceNames, Entry, Happened, MessageNumber, Placed, Standing};
use yori_client::{Event, Role, Session, SessionId, Size, Started, Terminal, TerminalId, TerminalState};

const ME: [u8; 32] = [1; 32];
const KAI: [u8; 32] = [2; 32];
const SAM: [u8; 32] = [5; 32];

/// This machine's first tab live in `api`, its chat open beside it, kai
/// and sam taking turns to say forty things of several lines.
fn chatting() -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.win_mut().window = (1400.0, 700.0);
    w.win_mut().window_focused = true;
    w.set_geometry(geometry(&w, &Theme::dark(), (8.0, 20.0)));
    w.on_this_machine(MachineId::of(&fingerprint(1)), "box".into());
    w.on_connected();
    w.on_sessions(Vec::new());
    let Some(Effect::Start { pane, .. }) = w.take_effects().into_iter().find(|e| matches!(e, Effect::Start { .. }))
    else {
        panic!("the first tab starts")
    };
    w.on_sessions(vec![api()]);
    w.on_started(pane, Ok(Started { session: SessionId::new("api"), terminal: TerminalId::new("t") }));
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    w.run(Command::Chat, &[]).unwrap();
    let chat = w.chat_key_here().unwrap();
    let names = DeviceNames::for_tests(ME, &[(KAI, "kai"), (SAM, "sam")]);
    w.on_chat(ChatNotice::Names { key: chat.clone(), names });
    let status = ChatStatus {
        standing: Standing::Inside,
        devices: vec![ME, KAI, SAM],
        waiting: vec![],
        held_back: vec![],
        restarted: None,
        roles: vec![(ME, Role::Owner), (KAI, Role::Editor), (SAM, Role::Editor)],
        unread: 0,
        adding: vec![],
    };
    w.on_chat(ChatNotice::Event { key: chat.clone(), event: ChatEvent::Status(status) });
    for order in 1..=40 {
        let sender = if order % 2 == 0 { KAI } else { SAM };
        let number = MessageNumber { chat: vec![1], sender, counter: order };
        let text = "a line\n".repeat(1 + order as usize % 3);
        let what = Happened::Message { number, sent_at: 5, text, terminal: None };
        let event = ChatEvent::Kept(Entry { placed: Placed::Ordered { order, at: 5 }, what });
        w.on_chat(ChatNotice::Event { key: chat.clone(), event });
    }
    w.on_chat(ChatNotice::Event { key: chat, event: ChatEvent::UpToDate });
    w.take_effects();
    w
}

fn api() -> Session {
    Session {
        id: SessionId::new("api"),
        name: "api".into(),
        terminals: vec![Terminal {
            id: TerminalId::new("t"),
            session: SessionId::new("api"),
            name: "t".into(),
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

#[test]
fn a_senders_avatar_takes_clicks_only_where_it_shows_in_the_list() {
    let mut w = chatting();
    let mut cut = 0;
    // Scrolled a step at a time through the list: a group partly scrolled
    // out has its avatar cut at the list's edge, or not drawn at all.
    for _ in 0..60 {
        let s = drawn(&mut w);
        let list = s.hits.iter().find(|h| h.target == Target::Chat(crate::model::chat::panel::Hit::List)).unwrap().rect;
        for h in s.hits.iter().filter(|h| matches!(h.target, Target::Person(Place::ChatSender { .. }))) {
            let inside = h.rect.y >= list.y && h.rect.bottom() <= list.bottom();
            assert!(inside, "{:?} outside the list {list:?}", h.rect);
            cut += usize::from(h.rect.h < 26.0);
        }
        let (most, _) = s.chat_most.unwrap();
        w.chat_scroll(13.0, most);
    }
    assert!(cut > 0, "some avatar was cut at the list's edge");
}
