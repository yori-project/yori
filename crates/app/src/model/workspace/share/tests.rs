//! "They join from" in the Share dialog: the place
//! chosen, a code for anywhere asked for and shown, and a code taken away
//! when the other place is chosen. [`people`]: the dialog's members.

mod people;

use super::super::super::share::join_from::tests::ADDRESS;
use super::super::super::share::{Copied, ShareEffect, ShareNotice};
use super::super::tests::{T, shares, sharing_far};
use crate::language::InEnglish as _;
use crate::model::commands::Command;
use crate::model::layout::WindowId;
use crate::model::machines::{MachineId, tests_support};
use yori_client::{InviteEvent, JoinFrom, Role, SessionId};

/// Build's `far` with its Share dialog open, its effects taken.
fn dialog() -> (T, MachineId) {
    let (mut w, build) = sharing_far();
    w.run(Command::Share, &[]).unwrap();
    w.take_effects();
    (w, build)
}

/// "Make key code" clicked: the ask it was made with, and the place.
fn make(w: &mut T) -> (u64, JoinFrom) {
    w.share_make().unwrap();
    let asked = shares(w.take_effects());
    let invites: Vec<(u64, JoinFrom)> = asked
        .iter()
        .filter_map(|e| match e {
            ShareEffect::Invite { ask, from, .. } => Some((*ask, *from)),
            _ => None,
        })
        .collect();
    match invites.as_slice() {
        [made] => *made,
        _ => panic!("{asked:?}"),
    }
}

/// Build's answer to `ask`: the invite, for anywhere where it carries
/// `anywhere`'s `y1:` address.
fn made(ask: u64, anywhere: Option<&str>) -> ShareNotice {
    let invite = yori_client::Invite {
        id: yori_client::InviteId::for_tests(9),
        session: SessionId::new("far"),
        session_name: Some("far".into()),
        role: Role::Viewer,
        expires: std::time::SystemTime::now() + std::time::Duration::from_secs(600),
        uses: 1,
        waiting: true,
        anywhere: anywhere.map(str::to_string),
    };
    let result = Ok((invite, "otter-lamp-49-river".into()));
    ShareNotice::Invited { ask, by: WindowId::FIRST, machine: MachineId::of(&tests_support::fingerprint(3)), result }
}

#[test]
fn they_join_from_the_machines_networks_until_anywhere_is_chosen_which_reads_its_relay() {
    let (mut w, build) = dialog();
    assert_eq!(w.win().share.as_ref().unwrap().from, JoinFrom::Networks, "the default");
    assert_eq!(
        w.share_where_line().in_english().as_deref(),
        Some("For someone on a network build is on: their machine finds it there, or dials it by name.")
    );
    let (_, from) = make(&mut w);
    assert_eq!(from, JoinFrom::Networks);

    let (mut w, _) = dialog();
    w.share_choose_from(JoinFrom::Anywhere);
    assert_eq!(shares(w.take_effects()), [ShareEffect::ReadRelay { machine: build.clone() }]);
    // Until its client says, the relay isn't named.
    let line = w.share_where_line().in_english().unwrap();
    assert!(line.starts_with("For someone on any network. build waits at its relay while the invite lives."), "{line}");
    w.on_share(ShareNotice::Relay { machine: build, address: Some(Ok(ADDRESS.into())) });
    let line = w.share_where_line().in_english().unwrap();
    assert!(line.contains("build waits at its relay, relay.example.org, while the invite lives."), "{line}");
    // Choosing it again changes nothing.
    w.share_choose_from(JoinFrom::Anywhere);
    assert!(shares(w.take_effects()).is_empty());
    let (_, from) = make(&mut w);
    assert_eq!(from, JoinFrom::Anywhere, "the code is asked for anywhere");
}

#[test]
fn a_code_for_anywhere_is_joined_at_its_y1_address_and_copy_address_copies_it_alone() {
    let (mut w, _) = dialog();
    w.share_choose_from(JoinFrom::Anywhere);
    let (ask, _) = make(&mut w);
    w.on_share(made(ask, Some(ADDRESS)));
    let line = format!("yori join otter-lamp-49-river --at {ADDRESS}");
    assert_eq!(w.share_line(), Some(line.clone()));
    assert_eq!(w.share_anywhere().as_deref(), Some(ADDRESS));
    assert_eq!(w.share_copy_text(Copied::Line), Some(line));
    assert_eq!(w.share_copy_text(Copied::Address).as_deref(), Some(ADDRESS));
    // Its own address names the relay it waits at.
    assert!(w.share_where_line().in_english().unwrap().contains("its relay, relay.example.org,"));
    w.share_copied(Copied::Address);
    assert_eq!(w.win().share.as_ref().unwrap().copied, Some(Copied::Address), "Copy says Copy still");
    w.share_copied(Copied::Line);
    assert_eq!(w.win().share.as_ref().unwrap().copied, Some(Copied::Line));

    // A code for its networks has no address to copy.
    let (mut w, _) = dialog();
    let (ask, _) = make(&mut w);
    w.on_share(made(ask, None));
    assert_eq!(w.share_line().as_deref(), Some("yori join otter-lamp-49-river --at 10.0.0.3:4710"));
    assert_eq!(w.share_copy_text(Copied::Address), None);
}

#[test]
fn choosing_the_other_place_while_a_code_is_live_takes_it_away_and_reopening_shows_its_place() {
    let (mut w, build) = dialog();
    w.share_choose_from(JoinFrom::Anywhere);
    let (ask, _) = make(&mut w);
    w.on_share(made(ask, Some(ADDRESS)));
    w.take_effects();
    // Closed and opened again: the code is shown with the place it was made for.
    w.share_close();
    w.run(Command::Share, &[]).unwrap();
    assert_eq!(w.win().share.as_ref().unwrap().from, JoinFrom::Anywhere);
    assert!(shares(w.take_effects()).contains(&ShareEffect::ReadRelay { machine: build }));

    w.share_choose_from(JoinFrom::Networks);
    let gone = shares(w.take_effects());
    assert!(gone.contains(&ShareEffect::StopWaiting { ask }), "{gone:?}");
    assert!(gone.iter().any(|e| matches!(e, ShareEffect::Revoke { .. })), "{gone:?}");
    let d = w.win().share.as_ref().unwrap();
    assert_eq!((d.from, d.code, d.copied), (JoinFrom::Networks, None, None), "Make key code is offered again");
    assert!(w.invitations.is_empty());
    let (_, from) = make(&mut w);
    assert_eq!(from, JoinFrom::Networks, "asked with the place chosen");
}

#[test]
fn a_machine_that_uses_no_relay_refuses_a_code_for_anywhere_in_its_words() {
    let (mut w, _) = dialog();
    w.share_choose_from(JoinFrom::Anywhere);
    let (ask, _) = make(&mut w);
    let machine = MachineId::of(&tests_support::fingerprint(3));
    let why = "build uses no relay (network.relay is \"off\" there)".to_string();
    w.on_share(ShareNotice::Invited { ask, by: WindowId::FIRST, machine, result: Err(why.as_str().into()) });
    let d = w.win().share.as_ref().unwrap();
    assert_eq!((d.making, d.code, d.said.clone().in_english().as_deref()), (None, None, Some(why.as_str())));
    assert_eq!(d.from, JoinFrom::Anywhere, "the choice stands");
}

#[test]
fn a_machine_with_no_relay_yet_makes_no_code_for_anywhere_and_says_why() {
    // Its daemon told it has none.
    let (mut w, build) = dialog();
    w.share_choose_from(JoinFrom::Anywhere);
    w.take_effects();
    w.on_share(ShareNotice::Relay { machine: build, address: Some(Err(yori_client::NoRelay::Unnamed)) });
    let line = w.share_where_line().in_english().unwrap();
    assert!(line.starts_with("build has no relay yet: Yori's hosted relay has no name yet"), "{line}");
    assert!(line.ends_with("no code for anywhere can be made."), "{line}");
    let refused = w.share_make().unwrap_err();
    assert_eq!(refused.in_english(), line);
    assert!(shares(w.take_effects()).is_empty(), "nothing asked");
    // Its networks still make one.
    w.share_choose_from(JoinFrom::Networks);
    let (_, from) = make(&mut w);
    assert_eq!(from, JoinFrom::Networks);
}

#[test]
fn a_notice_of_joins_is_shown_made_safe_and_never_hides_how_one_ended() {
    let (mut w, _) = dialog();
    let (ask, _) = make(&mut w);
    w.on_share(made(ask, None));
    let happened = |w: &mut T, event| w.on_share(ShareNotice::Invitation { ask, event });
    let join = yori_client::JoinId::for_tests(5);
    happened(&mut w, InviteEvent::NotLetIn { join, why: "the codes didn't match".into() });
    happened(&mut w, InviteEvent::Notice("a join ended \u{202e}before".into()));
    let share = w.win().share.as_ref().unwrap();
    assert!(
        share.said.clone().in_english().is_some_and(|said| said.contains("the codes didn't match")),
        "{:?}",
        share.said
    );
    let notice = w.share_notice(share).expect("the notice isn't shown").in_english();
    assert!(notice.starts_with("a join ended ") && !notice.contains('\u{202e}'), "{notice:?}");
    happened(&mut w, InviteEvent::Ended(yori_client::InviteEnd::Failed));
    assert_eq!(w.share_notice(w.win().share.as_ref().unwrap()), None, "it goes with the invitation");
}

#[test]
fn a_code_lands_in_the_dialog_that_asked_and_one_not_wanted_is_revoked_for_that_window() {
    let (mut w, _) = dialog();
    let first = w.layout.current();
    let (ask, _) = make(&mut w);
    // Another window in front when the code comes: it goes to the first's
    // dialog, which keeps the window on its invitation.
    let second = w.new_window().unwrap();
    w.enter(second);
    w.on_share(made(ask, None));
    assert!(w.win().share.is_none());
    assert_eq!(w.windows[&first].share.as_ref().unwrap().code, Some(ask));
    assert_eq!(w.invitations[&ask].window, first);
    // A code made after its dialog closed is revoked for the window that
    // asked, wherever the person is now.
    w.enter(first);
    w.share_take_code_away();
    let (ask, _) = make(&mut w);
    w.share_close();
    w.enter(second);
    w.on_share(made(ask, None));
    let revoked: Vec<_> = shares(w.take_effects())
        .into_iter()
        .filter_map(|e| match e {
            ShareEffect::Revoke { by, .. } => Some(by),
            _ => None,
        })
        .collect();
    assert_eq!(revoked, vec![first]);
}
