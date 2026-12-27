//! What a card says and offers for each kind of person and viewer, from
//! listings, who has access and the chat's roles.

use super::*;
use crate::model::machines::SessionView;
use crate::model::machines::Source;
use crate::model::share::Access;
use std::time::SystemTime;
use yori_client::{
    GivenSession, Member, MemberId, Size, Terminal, TerminalId, TerminalState, Trusted, TrustedDevice, TrustedMember,
};

fn fp(n: u8) -> Fingerprint {
    Fingerprint::parse(&format!("{n:02x}").repeat(8)).unwrap()
}

/// Studio: its machine id is its key.
fn studio() -> MachineId {
    MachineId::of(&fp(0x50))
}

fn api() -> SessionId {
    SessionId::new("#0000000000000007")
}

fn member(id: u64, name: &str, key: Option<u8>, role: Role) -> Member {
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint: key.map(fp),
        role,
        is_you: false,
        counted_as: None,
        this_connection: false,
    }
}

/// `api` on studio with one terminal, `1`: `watchers` on it, `driver` driving.
fn listing(watchers: Vec<Member>, driver: Option<Member>) -> SessionView {
    let terminal = Terminal {
        id: TerminalId::new("t1"),
        session: api(),
        name: "1".into(),
        folder: None,
        command: "sh".into(),
        title: None,
        size: Size::new(80, 24),
        state: TerminalState::Running,
        driver,
        watchers,
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
        mic_ready: false,
    };
    SessionView {
        id: api(),
        name: "api".into(),
        terminals: vec![terminal],
        structure: Default::default(),
        shared: true,
        source: Source::Listed { role: Role::Owner },
    }
}

/// Who has access: laptop (an owner's device), kai (an editor of api).
fn access() -> Access {
    let given = GivenSession { session: api(), name: None, role: Role::Editor };
    Access {
        trusted: Trusted {
            devices: vec![TrustedDevice {
                name: "laptop".into(),
                fingerprint: fp(0x1a),
                paired: true,
                since: SystemTime::UNIX_EPOCH,
                last_seen: None,
            }],
            members: vec![TrustedMember {
                name: "kai".into(),
                fingerprint: fp(0x4f),
                since: SystemTime::UNIX_EPOCH,
                sessions: vec![given],
            }],
        },
        invites: vec![],
    }
}

fn drawn(key: u8, name: &str) -> Drawn {
    Drawn {
        machine: studio(),
        session: api(),
        key: fp(key),
        name: name.into(),
        initials: name[..1].to_uppercase(),
        colour: 3,
        you: false,
        owners: false,
        looking_in: None,
    }
}

fn facts<'a>(listing: Option<&'a SessionView>, access: Option<&'a Access>, owns: bool) -> Facts<'a> {
    Facts {
        machine_name: "studio",
        session_name: "api",
        viewer_owns: owns,
        listing,
        access,
        chat_roles: Vec::new(),
        looking: &[],
        unreachable: None,
    }
}

#[test]
fn an_owner_sees_a_member_here_with_the_role_choice_once_access_is_read() {
    let kai = member(2, "kai", Some(0x4f), Role::Editor);
    let api = listing(vec![kai.clone()], None);
    let access = access();
    let card = shown(&drawn(0x4f, "kai"), &facts(Some(&api), Some(&access), true));
    assert_eq!(card.name.in_english(), "kai");
    assert_eq!(card.line.in_english(), "editor · here · watching");
    assert_eq!(card.key.in_english(), format!("key {}", fp(0x4f).short()));
    assert_eq!((card.initials.as_str(), card.colour), ("K", 3), "as the avatar clicked draws them");
    assert_eq!(card.controls, Controls::Member { role: Role::Editor, dimmed: None });
    // Before the read: the listing's role, and no buttons yet.
    let unread = shown(&drawn(0x4f, "kai"), &facts(Some(&api), None, true));
    assert_eq!(unread.line.in_english(), "editor · here · watching");
    assert_eq!(unread.controls, Controls::None);
    // The machine can't be asked: dimmed, with its words.
    let waits = Said::from("studio isn't answering");
    let far = Facts { unreachable: Some(waits.clone()), ..facts(Some(&api), Some(&access), true) };
    let card = shown(&drawn(0x4f, "kai"), &far);
    assert_eq!(card.controls, Controls::Member { role: Role::Editor, dimmed: Some(waits.clone()) });
}

#[test]
fn here_is_the_share_dialogs_and_looking_at_it_only_from_the_pane_bar() {
    let kai = member(2, "kai", Some(0x4f), Role::Editor);
    let driving = listing(vec![kai.clone()], Some(kai.clone()));
    let access = access();
    let looking = [kai.clone()];
    let owner = |l| Facts { looking: &looking, ..facts(Some(l), Some(&access), true) };
    assert_eq!(shown(&drawn(0x4f, "kai"), &owner(&driving)).line.in_english(), "editor · here · driving api/1");
    let pane_bar = Drawn { looking_in: Some(crate::model::layout::PaneId(5)), ..drawn(0x4f, "kai") };
    assert_eq!(shown(&pane_bar, &owner(&driving)).line.in_english(), "editor · here · driving api/1 · looking at it");
    let away = listing(vec![], None);
    assert_eq!(shown(&pane_bar, &facts(Some(&away), Some(&access), true)).line.in_english(), "editor · not here");
    assert_eq!(shown(&drawn(0x4f, "kai"), &facts(None, Some(&access), true)).line.in_english(), "editor · not here");
}

#[test]
fn an_owners_device_the_machines_own_key_and_the_owners_as_one_are_owners_with_no_buttons() {
    let laptop = member(1, "laptop", Some(0x1a), Role::Owner);
    let bob = member(3, "bob", None, Role::Owner);
    let api = listing(vec![laptop.clone(), bob.clone()], Some(laptop.clone()));
    let access = access();
    // A paired device, drawn as itself: by who has access, and to a member
    // by the listing.
    let device = shown(&drawn(0x1a, "laptop"), &facts(Some(&api), Some(&access), true));
    assert_eq!(
        (device.name.in_english().as_str(), device.line.in_english().as_str()),
        ("laptop", "studio · owner · here · driving api/1")
    );
    assert_eq!(device.controls, Controls::None);
    let to_kai = shown(&drawn(0x1a, "laptop"), &facts(Some(&api), None, false));
    assert_eq!(to_kai.line.in_english(), "studio · owner · here · driving api/1");
    // The machine's own key (its own socket) is an owner though no trusted
    // device has it, before and after the read.
    for read in [None, Some(&access)] {
        let socket = shown(&drawn(0x50, "bob"), &facts(Some(&api), read, true));
        assert_eq!(socket.line.in_english(), "studio · owner · here · watching", "{read:?}");
        assert_eq!(socket.controls, Controls::None);
    }
    // The owners drawn as one person: the machine, here from any owner.
    let owners = Drawn { owners: true, ..drawn(0x50, "studio") };
    let card = shown(&owners, &facts(Some(&api), None, false));
    assert_eq!(
        (card.name.in_english().as_str(), card.line.in_english().as_str()),
        ("studio", "owner · here · driving api/1")
    );
    // Yours: "you", never buttons.
    let you = Drawn { you: true, ..owners };
    assert_eq!(shown(&you, &facts(Some(&api), Some(&access), true)).name.in_english(), "you");
    let you = Drawn { you: true, ..drawn(0x4f, "kai") };
    let card = shown(&you, &facts(Some(&api), Some(&access), true));
    assert_eq!((card.name.in_english().as_str(), card.controls), ("you", Controls::None));
}

#[test]
fn a_member_sees_roles_from_the_listing_then_the_chat_and_never_buttons() {
    let kai = member(2, "kai", Some(0x4f), Role::Editor);
    let api = listing(vec![kai], None);
    let card = shown(&drawn(0x4f, "kai"), &facts(Some(&api), None, false));
    assert_eq!((card.line.in_english().as_str(), card.controls), ("editor · here · watching", Controls::None));
    // Mia isn't here: the chat gives her a role.
    let chat = Facts { chat_roles: vec![(fp(0x33), Role::Viewer)], ..facts(Some(&api), None, false) };
    assert_eq!(shown(&drawn(0x33, "mia"), &chat).line.in_english(), "viewer · not here");
    // A past chat sender no fact gives a role.
    assert_eq!(shown(&drawn(0x77, "zoe"), &facts(Some(&api), None, false)).line.in_english(), "no role in api now");
    // An Owner's view of them before the read says no role word yet.
    assert_eq!(shown(&drawn(0x77, "zoe"), &facts(Some(&api), None, true)).line.in_english(), "not here");
}

#[test]
fn an_owner_sees_someone_without_a_role_here_has_no_access_and_no_buttons() {
    let kai = member(2, "kai", Some(0x4f), Role::Editor);
    let api = listing(vec![kai], None);
    let mut gone = access();
    gone.trusted.members[0].sessions.clear();
    let card = shown(&drawn(0x4f, "kai"), &facts(Some(&api), Some(&gone), true));
    assert_eq!((card.line.in_english().as_str(), card.controls), ("no access to api now", Controls::None));
}
