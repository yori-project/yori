//! A card's Remove, asked first with a preview a daemon the test plays
//! gives: confirmed only while the machine can be asked.

use super::*;
use crate::model::machines::MachineId;
use crate::model::share::tests_support::previewed;

/// Kai's card on build's `far`, who has access read, asking whether to
/// remove him: the window and build.
async fn asking_on_build() -> (T, MachineId) {
    let (mut w, build) = sharing_far();
    let far = w.layout.focused().unwrap();
    w.on_pane_event(
        far,
        Event::Watchers(vec![member(1, "box", Role::Owner, true), member(2, "kai", Role::Editor, false)]),
    );
    w.open_person(Place::PaneBar { pane: far, key: key(2) });
    w.share_turn(Instant::now());
    w.take_effects();
    let session = session_of(&w, far);
    w.on_share(ShareNotice::Read { machine: build.clone(), read: 1, result: Ok(access(&session)) });
    w.person_card_ask_remove();
    let by = asked_by(shares(w.take_effects()));
    let result = Ok(previewed("kai", key(2), &session).await);
    w.on_share(ShareNotice::Previewed { machine: build.clone(), who: key(2), by, result });
    assert!(matches!(stage(&w), Stage::Asking(_)), "{:?}", stage(&w));
    (w, build)
}

#[tokio::test]
async fn remove_is_confirmed_only_while_the_machine_can_be_asked() {
    let (mut w, build) = asking_on_build().await;
    w.on_machine_reach(&build, Reach::NotAnswering);
    let Some(Controls::Member { dimmed: Some(why), .. }) = w.person_card_shown().map(|(_, s)| s.controls) else {
        panic!("dimmed");
    };
    assert_eq!(why, "build isn't answering");
    w.person_card_remove();
    assert!(shares(w.take_effects()).is_empty(), "nothing asked of a machine that can't be asked");
    assert!(matches!(stage(&w), Stage::Asking(_)), "still asked");
    // Answering again: the same question confirmed removes exactly him.
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.person_card_remove();
    let removed = shares(w.take_effects());
    let [ShareEffect::Remove { machine, preview, .. }] = removed.as_slice() else { panic!("{removed:?}") };
    assert_eq!((machine, preview.name.as_str(), preview.fingerprint), (&build, "kai", key(2)));
}

#[tokio::test]
async fn removing_a_member_asks_first_and_once_done_closes_the_card_and_says_so_in_the_footer() {
    let (mut w, pane) = kais_card();
    let local = w.machines.local_id().clone();
    w.person_card_ask_remove();
    let by = asked_by(shares(w.take_effects()));
    let Asker::Card { ask, .. } = by else { panic!("{by:?}") };
    assert_eq!(stage(&w), Stage::Previewing { ask });
    // The preview refused: said, and shown again.
    w.on_share(ShareNotice::Previewed { machine: local.clone(), who: key(2), by, result: Err("try again".into()) });
    assert_eq!(stage(&w), Stage::Shown);
    // Asked again, answered, confirmed: removed, and the card closes.
    w.person_card_ask_remove();
    let by = asked_by(shares(w.take_effects()));
    let result = Ok(previewed("kai", key(2), &session_of(&w, pane)).await);
    w.on_share(ShareNotice::Previewed { machine: local.clone(), who: key(2), by, result });
    w.person_card_remove();
    let by = asked_by(shares(w.take_effects()));
    let what = Changed::Removed { name: "kai".into(), who: key(2), sessions: vec!["term1".into()] };
    w.on_share(ShareNotice::Changed { machine: local, what, by, result: Ok(()) });
    assert_eq!(w.win().person_card, None);
    assert_eq!(w.footer().map(|said| said.in_english()).as_deref(), Some("kai was removed from term1"));
}
