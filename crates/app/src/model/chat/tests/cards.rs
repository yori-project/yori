//! Where this home stands in a chat, and what waits for the person in it:
//! every standing, offers in both wordings, waiting devices, a stuck chat
//! either side of the hour, and an answer said on its card.

use super::*;

#[test]
fn each_standing_has_its_banner_and_hint_and_only_inside_writes() {
    for standing in [
        Standing::Waiting,
        Standing::Unopened,
        Standing::Behind,
        Standing::Joining,
        Standing::NeedsUpdate,
        Standing::MachineWaits { why: WhyWaits::NewerBuild, waited: 0 },
    ] {
        let mut c = chat(standing);
        assert!(words::banner(standing, "api", "studio").is_some(), "{standing:?}");
        assert!(!c.can_write(), "{standing:?}");
        c.composer.type_text("hello");
        assert!(c.send().is_err(), "{standing:?}");
        assert_ne!(english(words::hint(&c, "api", "studio")), "Message api…");
    }
    let c = chat(Standing::Inside);
    assert!(c.can_write());
    assert_eq!(words::banner(Standing::Inside, "api", "studio"), None);
    assert_eq!(english(words::hint(&c, "api", "studio")), "Message api…");
    let offered = Standing::Offered { by: KAI, the_machine: false };
    assert_eq!(words::banner(offered, "api", "studio"), None, "the offer is a card");
}

#[test]
fn an_offer_is_said_whole_and_the_machines_own_apart_for_owner_and_not() {
    let by = names().of_device(&KAI);
    let device = words::offer(&by, false, false, "studio").said.in_english();
    assert_eq!(device, format!("kai {} wants to let you into this chat.", by.fingerprint.short()));
    let owner = words::offer(&by, true, true, "studio").said.in_english();
    assert_eq!(
        owner,
        "studio is your machine and relays this chat. If studio lets you in, studio can read this chat from now on: \
         accept only if you chat from studio or trust it with this chat."
    );
    let member = words::offer(&by, true, false, "studio").said.in_english();
    assert_eq!(
        member,
        "studio, the machine that relays this chat, wants to let you in. Accepting lets studio read this chat."
    );
}

#[test]
fn the_drop_is_offered_only_once_a_stuck_chat_has_waited_an_hour() {
    let hour = words::DROP_AFTER_MS;
    let offered = |why, waited| words::drop_offer(why, waited, "studio").map(english);
    assert_eq!(offered(WhyWaits::Unreadable, hour - 1), None);
    let offer = offered(WhyWaits::Unreadable, 80 * 60_000).expect("an hour on");
    assert_eq!(
        offer,
        "studio can't have this chat back now (its disk can't read the chat's files): chat waits. It has waited 1h 20m. \
         Dropping it starts a new chat at once; what each home kept stays."
    );
    assert!(offered(WhyWaits::RelayKeys, 3 * 24 * hour).is_some_and(|offer| offer.contains("waited 3 days.")));
    assert_eq!(offered(WhyWaits::NewerBuild, 10 * hour), None, "not stuck");
}

#[test]
fn waiting_devices_are_carded_unless_the_home_adds_them_itself_or_the_person_said_not_now() {
    let mut c = chat(Standing::Inside);
    assert_eq!(c.waiting_cards(), [BOX]);
    assert!(c.may_add(true));
    assert!(!c.may_add(false), "not an owner");
    c.not_now(BOX);
    assert!(c.waiting_cards().is_empty());
    let mut gone = status(Standing::Inside);
    gone.waiting.clear();
    c.heard(ChatEvent::Status(gone));
    c.settle_dismissed();
    let mut again = status(Standing::Inside);
    again.adding = vec![];
    c.heard(ChatEvent::Status(again));
    assert_eq!(c.waiting_cards(), [BOX], "it waits again: carded again");
    let mut adding = status(Standing::Inside);
    adding.adding = vec![BOX];
    c.heard(ChatEvent::Status(adding));
    assert!(c.waiting_cards().is_empty(), "this home lets it in by itself");
}

#[test]
fn what_was_asked_is_answered_on_its_card() {
    let mut c = chat(Standing::Inside);
    c.asking = Some(Asking::Add(BOX));
    c.answered(Err(words::refused(&Refusal::OwnersOnly).into()));
    assert_eq!(c.asking, None);
    assert_eq!(c.card_said.clone().in_english().as_deref(), Some("Only an owner of this session's machine does that"));
    c.answered(Ok(()));
    assert_eq!(c.card_said, None);
}
