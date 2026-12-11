use super::super::AgentSounds;
use crate::model::layout::PaneId;
use crate::model::pane::Heard;
use crate::model::settings::{AgentRepeat, Notify};
use crate::model::workspace::notify::tests::{Bot, kai, lists, viewing, window, you};
use crate::model::workspace::tests::T;
use bytes::Bytes;
use yori_client::AgentState::{Blocked, Done, Working};
use yori_client::{AgentState, Event, TerminalId, TerminalState};

/// [`window`]: a window with a tab of its own, focused; the agent's
/// sounds on, repeating `repeat`; the agent `bot` listed with no pane.
fn heard_of(repeat: AgentRepeat, bot: &Bot) -> T {
    let mut w = window();
    w.agent_sounds = AgentSounds { needs_you: Some("Blow".into()), finished: Some("Glass".into()), repeat };
    lists(&mut w, bot);
    w
}

/// Its machine lists `bot` at `state` and `turn`; what sounded.
fn listed_as(w: &mut T, bot: &mut Bot, state: AgentState, turn: u64) -> Vec<String> {
    bot.state = state;
    bot.turn = turn;
    lists(w, bot);
    w.sounds.take()
}

/// A turn of `bot`'s ends into done, as two listings say it; what sounded.
fn finishes(w: &mut T, bot: &mut Bot) -> Vec<String> {
    let turn = bot.turn + 1;
    listed_as(w, bot, Working, bot.turn);
    listed_as(w, bot, Done, turn)
}

/// Time passes: `"every"`'s 2 s since the last sound is up.
fn later(w: &mut T) {
    w.sounds.agent_last.clear();
}

/// The pane `bot` is shown in.
fn pane_of_bot(w: &T) -> PaneId {
    let bot = TerminalId::new("bot");
    *w.panes.iter().find(|(_, p)| p.terminal.as_ref() == Some(&bot)).expect("a pane of bot").0
}

/// The agent's session opened in a tab here, viewed, its pane attached.
fn live_pane(w: &mut T) -> PaneId {
    viewing(w);
    let pane = pane_of_bot(w);
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    w.take_effects();
    pane
}

/// `pane`'s attachment tells `bot` is `state` at `turn`, as a change
/// (`live`) or as it is on attaching; what sounded.
fn pane_hears(w: &mut T, pane: PaneId, state: AgentState, turn: u64, live: bool) -> Vec<String> {
    let status = yori_client::AgentStatus { state: Some(state), needs: None, app: Some("bot".into()), turn, live };
    w.on_pane_event(pane, Event::Agent(status));
    w.take_effects();
    w.sounds.take()
}

#[test]
fn an_agent_with_no_pane_sounds_as_its_listing_says_it_needs_you_or_finished() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"]);
    // Until that turn is seen, silent; seen on another device, armed again.
    assert!(listed_as(&mut w, &mut bot, Blocked, 1).is_empty());
    bot.seen = 1;
    assert!(listed_as(&mut w, &mut bot, Working, 1).is_empty());
    // Leaving `working` ends a turn: it asks at turn 2.
    assert_eq!(listed_as(&mut w, &mut bot, Blocked, 2), ["Blow"]);
    // A turn that ends already seen there sounds nothing (as no
    // notification shows for it).
    bot.seen = 3;
    listed_as(&mut w, &mut bot, Working, 2);
    assert!(listed_as(&mut w, &mut bot, Done, 3).is_empty());
}

#[test]
fn an_ask_mid_turn_is_armed_again_once_the_turn_it_ended_is_seen() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    listed_as(&mut w, &mut bot, Working, 0);
    assert_eq!(listed_as(&mut w, &mut bot, Blocked, 1), ["Blow"]);
    // Answered on another device: turn 1, which ended into the ask, seen.
    bot.seen = 1;
    listed_as(&mut w, &mut bot, Working, 1);
    assert_eq!(listed_as(&mut w, &mut bot, Done, 2), ["Glass"]);
}

#[test]
fn a_machines_first_listing_sounds_nothing_whatever_its_agents_say() {
    let mut bot = Bot { state: Blocked, turn: 4, ..Bot::mine() };
    let mut w = window();
    w.agent_sounds =
        AgentSounds { needs_you: Some("Blow".into()), finished: Some("Glass".into()), repeat: AgentRepeat::Every };
    // As the app just started, or reached the machine: never listed it.
    w.sounds.listened.clear();
    lists(&mut w, &bot);
    assert!(w.sounds.take().is_empty(), "already asking when first heard");
    // Its next change sounds.
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"]);
}

#[test]
fn an_ask_in_a_first_turn_is_armed_again_once_that_turn_is_seen_with_no_pane() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    assert_eq!(listed_as(&mut w, &mut bot, Blocked, 0), ["Blow"]);
    // Answered: the turn it asked in ends, silent until it is seen.
    listed_as(&mut w, &mut bot, Working, 0);
    assert!(listed_as(&mut w, &mut bot, Done, 1).is_empty());
    bot.seen = 1;
    lists(&mut w, &bot);
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"], "turn 1, the one it asked in, was seen");
}

#[test]
fn mine_is_yours_and_those_you_drive_all_is_every_one_and_off_none() {
    let mut bot = Bot { by: kai(), ..Bot::mine() };
    let mut w = heard_of(AgentRepeat::Every, &bot);
    assert!(finishes(&mut w, &mut bot).is_empty(), "kai's, nobody driving");
    bot.driver = Some(you());
    assert_eq!(listed_as(&mut w, &mut bot, Blocked, 1), ["Blow"], "kai's, which you drive");
    bot.driver = Some(kai());
    listed_as(&mut w, &mut bot, Working, 1);
    assert!(listed_as(&mut w, &mut bot, Blocked, 2).is_empty(), "kai's, which kai drives");
    later(&mut w);
    w.set_notify(Notify::All);
    listed_as(&mut w, &mut bot, Working, 2);
    assert_eq!(listed_as(&mut w, &mut bot, Blocked, 3), ["Blow"]);
    w.set_notify(Notify::Off);
    let mut mine = Bot::mine();
    lists(&mut w, &mine);
    assert!(finishes(&mut w, &mut mine).is_empty());
}

#[test]
fn a_helpers_finish_is_silent_while_its_parent_runs_and_its_ask_sounds() {
    let mut bot = Bot { helper: true, ..Bot::mine() };
    let mut w = heard_of(AgentRepeat::Every, &bot);
    assert!(finishes(&mut w, &mut bot).is_empty(), "its parent waits on it");
    assert_eq!(listed_as(&mut w, &mut bot, Blocked, 1), ["Blow"]);
    // Driven by you, its finish is yours.
    later(&mut w);
    bot.driver = Some(you());
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"]);
    // An `--outlive` helper whose parent ended: nothing waits on it.
    bot.driver = None;
    later(&mut w);
    bot.lead = Some(TerminalState::Exited { code: Some(0), ended_by: None });
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"]);
    // "all": a helper sounds as any agent.
    bot.lead = Some(TerminalState::Running);
    later(&mut w);
    w.set_notify(Notify::All);
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"]);
}

#[test]
fn a_helper_with_a_pane_here_sounds_when_it_finishes() {
    // Opened in a pane (a session opened leaves its helpers out, so it
    // is listed as one only once its pane is there), its parent running.
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::Every, &bot);
    let pane = live_pane(&mut w);
    bot.helper = true;
    lists(&mut w, &bot);
    pane_hears(&mut w, pane, Working, 0, true);
    assert_eq!(pane_hears(&mut w, pane, Done, 1, true), ["Glass"]);
    bot.turn = 1;
    bot.state = Done;
    lists(&mut w, &bot);
    assert!(w.sounds.take().is_empty(), "the pane heard it");
}

#[test]
fn off_silences_a_panes_agent_too() {
    let bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::Every, &bot);
    let pane = live_pane(&mut w);
    w.set_notify(Notify::Off);
    pane_hears(&mut w, pane, Working, 0, true);
    assert!(pane_hears(&mut w, pane, Done, 1, true).is_empty());
    assert!(pane_hears(&mut w, pane, Blocked, 1, true).is_empty());
}

#[test]
fn a_change_a_pane_heard_sounds_once_whichever_way_it_arrives_first() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    let pane = live_pane(&mut w);
    // The listing first: the live pane speaks for its terminal.
    listed_as(&mut w, &mut bot, Working, 0);
    assert!(listed_as(&mut w, &mut bot, Done, 1).is_empty());
    pane_hears(&mut w, pane, Working, 0, true);
    assert_eq!(pane_hears(&mut w, pane, Done, 1, true), ["Glass"]);
    // The pane first; its listing while the pane is live says nothing;
    // closed (its mute gone, as viewing its tab takes it), the listings
    // after it (closing one lists its session again) say nothing either.
    pane_hears(&mut w, pane, Working, 1, true);
    assert_eq!(pane_hears(&mut w, pane, Blocked, 2, true), ["Blow"]);
    assert!(listed_as(&mut w, &mut bot, Blocked, 2).is_empty());
    w.run(crate::model::commands::Command::ClosePane, &[]).unwrap();
    crate::model::workspace::tests::end_answered(&mut w);
    w.sounds.agent_muted.clear();
    assert!(w.sounds.take().is_empty() && listed_as(&mut w, &mut bot, Blocked, 2).is_empty(), "the pane heard it");
    // With no pane now, the listing speaks.
    listed_as(&mut w, &mut bot, Working, 2);
    assert_eq!(listed_as(&mut w, &mut bot, Done, 3), ["Glass"]);
}

#[test]
fn a_pane_not_attached_leaves_its_terminal_to_the_listing() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    viewing(&mut w);
    let pane = pane_of_bot(&w);
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"], "attaching: the listing speaks");
    // Attached: the status told on attaching, already heard, says nothing.
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    w.take_effects();
    assert!(pane_hears(&mut w, pane, Done, 1, false).is_empty());
    // A listing older than what the pane heard never takes it back.
    pane_hears(&mut w, pane, Working, 1, true);
    assert_eq!(pane_hears(&mut w, pane, Done, 2, true), ["Glass"]);
    w.run(crate::model::commands::Command::ClosePane, &[]).unwrap();
    crate::model::workspace::tests::end_answered(&mut w);
    w.sounds.agent_muted.clear();
    listed_as(&mut w, &mut bot, Working, 1);
    assert!(listed_as(&mut w, &mut bot, Done, 2).is_empty(), "turn 2 was the pane's");
}

#[test]
fn what_sounds_keep_of_a_terminal_goes_with_its_listing_and_its_machine() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    assert_eq!(finishes(&mut w, &mut bot), ["Glass"]);
    assert!(!w.sounds.agent_muted.is_empty() && !w.sounds.agent_heard.is_empty());
    // Removed from the listing: what was kept of it goes.
    let sessions: Vec<_> = crate::model::workspace::tests::listed_again(w.local_sessions())
        .into_iter()
        .filter(|s| s.id.as_str() != "api")
        .collect();
    crate::model::workspace::Workspace::on_sessions(&mut w, sessions);
    assert!(w.sounds.agent_muted.is_empty() && w.sounds.agent_heard.is_empty());
    // A machine let go takes what was kept of it.
    let local = w.machines.local_id().clone();
    w.sounds.agent_muted.insert((local.clone(), TerminalId::new("x")), 1);
    w.sounds.forget_machine(&local);
    assert!(w.sounds.agent_muted.is_empty() && !w.sounds.listened.contains(&local));
}

#[test]
fn a_change_made_while_a_pane_was_away_sounds_once_as_it_catches_up() {
    let mut bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    let pane = live_pane(&mut w);
    pane_hears(&mut w, pane, Working, 0, true);
    // Its link drops; the turn ends meanwhile; reattached, the pane is
    // told it as it catches up, before the listing says it.
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    w.take_effects();
    assert_eq!(pane_hears(&mut w, pane, Done, 1, false), ["Glass"]);
    w.sounds.agent_muted.clear();
    assert!(listed_as(&mut w, &mut bot, Done, 1).is_empty(), "heard already");
}

#[test]
fn a_pane_live_before_its_machines_first_listing_takes_what_it_is_told() {
    let mut bot = Bot { state: Blocked, ..Bot::mine() };
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    let pane = live_pane(&mut w);
    w.sounds.take();
    // As a pane restored at launch: live before its machine is listed.
    w.sounds.agent_heard.clear();
    w.sounds.listened.clear();
    assert!(pane_hears(&mut w, pane, Blocked, 0, false).is_empty(), "as it was: nothing");
    lists(&mut w, &bot);
    w.run(crate::model::commands::Command::ClosePane, &[]).unwrap();
    w.take_effects();
    assert!(w.sounds.take().is_empty() && listed_as(&mut w, &mut bot, Blocked, 0).is_empty(), "no old ask");
}

#[test]
fn a_change_another_pane_of_it_sounded_doesnt_sound_again() {
    let bot = Bot::mine();
    let mut w = heard_of(AgentRepeat::UntilSeen, &bot);
    let pane = live_pane(&mut w);
    pane_hears(&mut w, pane, Working, 0, true);
    assert_eq!(pane_hears(&mut w, pane, Done, 1, true), ["Glass"]);
    // The same change heard by a second pane of it, its mute gone as
    // viewing takes it.
    w.sounds.agent_muted.clear();
    w.on_agent(pane, Heard::Finished, std::time::Instant::now());
    assert!(w.sounds.take().is_empty());
}
