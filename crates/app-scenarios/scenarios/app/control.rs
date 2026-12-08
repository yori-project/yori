//! Control between two app actors: asking, handing over and back,
//! declining, an owner taking it, who moved it, and an owner's app started
//! again typing into what it drove; with the shared setup where Kai edits
//! `api`.

use crate::prelude::*;

/// Alice on her laptop with `api` on studio, Kai on kai-box an editor of
/// it from the first step (a protocol invite, joined at his command line,
/// whose window he closes), and both apps showing `api/1`, which Alice's
/// app drives (it attached it while nobody drove).
pub(crate) async fn kai_edits_api(w: &mut World) -> Result<(Machine, Terminal, Person, Person)> {
    let (studio, _laptop, api, alice, kai) = kai_edits_api_from_the_laptop(w).await?;
    Ok((studio, api, alice, kai))
}

/// [`kai_edits_api`], with Alice's laptop too.
async fn kai_edits_api_from_the_laptop(w: &mut World) -> Result<(Machine, Machine, Terminal, Person, Person)> {
    let studio = w.machine("studio").await?;
    let laptop = w.machine("laptop").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api = at_laptop.start(&studio, "api", Program::Shell).await?;
    let invite = at_laptop.invites(&api, Role::Editor).await?;
    let kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api).await?;
    kai_at_cli.drives(&api).await?;
    kai_at_cli.detach(&api).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    let kai = w.person("kai").on(&kai_box).app().await?;
    alice.opens_app().await?;
    kai.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api).await?;
    alice.drives(&api).await?;
    kai.opens_session(&api).await?;
    kai.is_watching(&api).await?;
    Ok((studio, laptop, api, alice, kai))
}

/// S-062: ask, hand over, hand back.
// Driving is between people (D26): Kai's keys
// into the pane Alice drives go nowhere, said in the needs-you colour,
// nothing sent; he clicks "ask"; Alice's pane shows the card; ⌘Y hands
// over; Kai's keys reach the program, Alice's go nowhere and her pane
// says so; Kai hands back: Alice drives again without ⌘J. Bob, at studio's
// own socket, watches everything `api` was ever sent: keys that went
// nowhere never reached the program.
#[scenario(id = "S-062", tags = ["app", "network"])]
async fn ask_hand_over_hand_back(w: &mut World) -> Result<()> {
    let (studio, api, alice, kai) = kai_edits_api(w).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    bob.attach(&api).await?;
    // Studio calls Alice's key "laptop" (her pairing's name for it).
    kai.sees_the_bar_say(&api, "laptop drives · ask").await?;
    // His keys go nowhere while she drives: said, in the needs-you colour,
    // and nothing reaches the program (D26).
    kai.types(&api, "echo from-kai-early-$((2+3))").await?;
    kai.sees_keys_go_nowhere(&api).await?;
    alice.types(&api, "echo from-alice-$((40+2))\r").await?;
    kai.sees(&api, "from-alice-42").await?;
    kai.never_sees_on_the_pane(&api, "from-kai-early").await?;
    alice.never_sees_on_the_pane(&api, "from-kai-early").await?;
    bob.sees(&api, "from-alice-42").await?;
    bob.never_saw(&api, "from-kai-early")?;

    // He clicks "ask": his bar says he asked, and her pane shows the card.
    kai.clicks_on_the_pane(&api, "Ask to drive").await?;
    kai.asks_in_the_pane(&api).await?;
    kai.sees_the_bar_say(&api, "asked laptop · cancel").await?;
    let card = alice.sees_the_card(&api, "kai").await?;
    anyhow::ensure!(card["fingerprint"].as_str().is_some_and(|f| f.contains('…')), "the card tells kai apart: {card}");
    // ⌘Y hands over: Kai drives, and is told.
    alice.presses("cmd-y").await?;
    kai.drives(&api).await?;
    kai.sees_announced(&api, "laptop handed you control").await?;
    alice.sees_no_card(&api).await?;
    alice.is_watching(&api).await?;
    alice.sees_the_bar_say(&api, "kai drives · take").await?;
    // His keys reach the program; hers go nowhere and her pane says so.
    kai.types(&api, "echo from-kai-$((6*7))\r").await?;
    alice.sees(&api, "from-kai-42").await?;
    alice.types(&api, "echo from-alice-late-$((1+1))").await?;
    alice.sees_keys_go_nowhere(&api).await?;
    kai.types(&api, "echo after-$((2+2))\r").await?;
    alice.sees(&api, "after-4").await?;
    kai.never_sees_on_the_pane(&api, "from-alice-late").await?;
    bob.sees(&api, "after-4").await?;
    bob.never_saw(&api, "from-alice-late")?;

    // Kai hands back (⌘J): to whoever drove before, Alice, who drives again
    // without ⌘J, and is told.
    kai.hands_back(&api).await?;
    alice.drives(&api).await?;
    alice.sees_announced(&api, "kai handed back: you drive").await?;
    kai.is_watching(&api).await?;
    alice.types(&api, "echo back-$((7*7))\r").await?;
    kai.sees(&api, "back-49").await?;
    Ok(())
}

/// S-063: not now, cancel, unanswered.
// Kai asks; Alice clicks "Not now": Kai's
// pane says so and his next ask within 10 s is refused saying when; he
// asks again later and cancels: Alice's card goes; he asks once more and
// nobody answers: after studio's wait, both sides say so. Both waits are
// the short timers' ("the daemon's clock shortened for the run";
// `yori_proto::timers`).
#[scenario(id = "S-063", tags = ["app", "network"])]
async fn not_now_cancel_unanswered(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = kai_edits_api(w).await?;
    let timers = yori_proto::timers::get();

    // Not now: he is told, and may not ask again for a while.
    kai.does("drive.take-or-hand-back", &[]).await?;
    alice.sees_the_card(&api, "kai").await?;
    alice.clicks_on_the_pane(&api, "Not now").await?;
    alice.sees_no_card(&api).await?;
    kai.sees_announced(&api, "laptop said not now").await?;
    // Studio's wait began before Kai was told (it told him): waited out
    // from here, it has always passed, however long the telling took.
    let turned_down = std::time::Instant::now();
    kai.does("drive.take-or-hand-back", &[]).await?;
    kai.sees_refused_on(&api, "laptop said not now: ask again in ").await?;
    alice.sees_no_card(&api).within(Duration::ZERO).await?;

    // Later he asks again, and cancels: her card goes.
    let not_now = timers.not_now_wait + Duration::from_millis(500);
    let wait = (turned_down + not_now).saturating_duration_since(std::time::Instant::now());
    tokio::time::sleep(wait).await;
    kai.clicks_on_the_pane(&api, "Ask to drive").await?;
    alice.sees_the_card(&api, "kai").await?;
    kai.clicks_on_the_pane(&api, "Cancel request").await?;
    alice.sees_no_card(&api).await?;
    kai.sees_the_bar_say(&api, "laptop drives · ask").await?;

    // Once more, and nobody answers: after studio's wait both sides say
    // so. The clock starts before he asks, so studio's wait (begun once it
    // hears him) has always run by the time he is told: never less, on a
    // busy machine too.
    let wait = timers.ask_wait;
    let asked = std::time::Instant::now();
    kai.clicks_on_the_pane(&api, "Ask to drive").await?;
    alice.sees_the_card(&api, "kai").await?;
    kai.sees_announced(&api, "laptop didn't answer").within(wait + CHECK_TIMEOUT).await?;
    anyhow::ensure!(asked.elapsed() >= wait, "ended before studio's wait: {:?}", asked.elapsed());
    alice.sees_announced(&api, "kai asked to drive: no answer").await?;
    alice.sees_no_card(&api).await?;
    alice.drives(&api).await?;
    Ok(())
}

/// S-064: an owner takes.
// Kai drives api/1 (Alice hands it over from
// Jump anywhere, `drive.hand-over kai`); Alice presses ⌘J: she drives
// at once, Kai's pane announces "laptop took control", and his keys after
// it are dropped by studio, his pane saying so: Bob, at studio's own
// socket, watches everything `api` was sent, and they never reach it.
#[scenario(id = "S-064", tags = ["app", "network"])]
async fn an_owner_takes(w: &mut World) -> Result<()> {
    let (studio, api, alice, kai) = kai_edits_api(w).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    bob.attach(&api).await?;
    alice.does("drive.hand-over", &["kai"]).await?;
    kai.drives(&api).await?;
    kai.types(&api, "echo kai-drives-$((3*3))\r").await?;
    alice.sees(&api, "kai-drives-9").await?;

    alice.presses("cmd-j").await?;
    alice.drives(&api).await?;
    kai.sees_announced(&api, "laptop took control").await?;
    kai.is_watching(&api).await?;
    kai.types(&api, "echo after-the-take-$((5*5))").await?;
    kai.sees_keys_go_nowhere(&api).await?;
    alice.types(&api, "echo hers-$((8*8))\r").await?;
    kai.sees(&api, "hers-64").await?;
    kai.never_sees_on_the_pane(&api, "after-the-take").await?;
    alice.never_sees_on_the_pane(&api, "after-the-take").await?;
    bob.sees(&api, "hers-64").await?;
    bob.never_saw(&api, "after-the-take")?;
    Ok(())
}

/// S-068: who moved control, as the daemon tells it.
// The daemon tells (D27): Kai asks from his app and
// Alice hands over from her `yori attach` window at the laptop (her app
// isn't the window that did it); her app quits and starts again; Kai
// hands back (⌘J). The daemon decides whom handing back gives control to
// (who drove before: Alice, the machine's owners, whichever of her
// windows watches) and tells every watcher how control moved: her pane
// says "kai handed back: you drive", and so does her `yori attach`
// window's title. Nothing of this is worked out by either client.
#[scenario(id = "S-068", tags = ["app", "cli", "network"])]
async fn who_moved_control_as_the_daemon_tells_it(w: &mut World) -> Result<()> {
    let (studio, laptop, api, alice, kai) = kai_edits_api_from_the_laptop(w).await?;
    // Her command line at the laptop, on api over the network: her
    // laptop's key, so the same person as her app (D26). (A person of the
    // run's own is named apart; studio knows only the key.)
    let alice_at_cli = w.person("alicecli").cli().owner_on(&laptop).await?;
    let window = api.from_another_machine();
    alice_at_cli.peeks_at(&studio, &window).await?;
    alice_at_cli.sees_title(&window, "you drive").await?;

    // Kai asks from his app; she hands over from her `yori attach` window.
    kai.clicks_on_the_pane(&api, "Ask to drive").await?;
    kai.asks_in_the_pane(&api).await?;
    alice_at_cli.sees_title(&window, "kai asks to drive").await?;
    alice_at_cli.hands_over(&window, &kai).await?;
    kai.drives(&api).await?;
    kai.sees_announced(&api, "laptop handed you control").await?;
    alice_at_cli.sees_title(&window, "kai drives").await?;

    // Her app quits and starts again: what it knew of who drove is gone.
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api).await?;
    alice.is_watching(&api).await?;

    // Kai hands back: the daemon gives control to who drove before, Alice,
    // and says so to everyone watching.
    kai.hands_back(&api).await?;
    alice.drives(&api).await?;
    alice.sees_announced(&api, "kai handed back: you drive").await?;
    alice_at_cli.sees_title(&window, "kai handed back: you drive").await?;
    kai.is_watching(&api).await?;
    alice.types(&api, "echo back-$((7*6))\r").await?;
    kai.sees(&api, "back-42").await?;
    Ok(())
}

/// S-067: the owner's app, started again, types into what its earlier run drove.
// Driving is between people (D26): Alice's app drives `api` on studio;
// it quits while driving (its connection drops), and nothing is held for
// it. Started again, it types into `api` at once, as do her command-line
// window there and Bob, at studio: all three are the machine's owners,
// one person.
#[scenario(id = "S-067", tags = ["app", "protocol", "network"])]
async fn the_owners_app_started_again_types_into_what_it_drove(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &studio).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    let api = bob.start(&studio, "api", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api).await?;
    alice.drives(&api).await?;
    alice.types(&api, "echo first-run-$((2*3))\r").await?;
    alice.sees(&api, "first-run-6").await?;

    // Her app quits while driving; nothing waits for it to come back.
    alice.quits_app().await?;
    let again = alice;
    again.opens_app().await?;
    again.sees_machine(&studio, MachineState::Direct).await?;
    again.sees_session_listed(&api).await?;
    again.opens_session(&api).await?;
    again.drives(&api).await?;
    again.types(&api, "echo started-again-$((6*7))\r").await?;
    again.sees(&api, "started-again-42").await?;

    // Bob, at studio (its own socket), types too: the same person.
    bob.attach(&api).await?;
    bob.drives(&api).await?;
    bob.types(&api, "echo from-studio-$((9*9))\r").await?;
    again.sees(&api, "from-studio-81").await?;
    again.drives(&api).await?;
    Ok(())
}
