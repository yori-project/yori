use super::super::tests::{T, connected_one, started};
use super::*;
use crate::model::commands::Command;
use bytes::Bytes;
use yori_client::Event;

/// Two tabs, each one terminal, the second shown, in a focused window.
pub(in crate::model::workspace) fn two_tabs() -> (T, PaneId, PaneId) {
    let (mut w, a) = connected_one();
    w.run(Command::NewTab, &[]).unwrap();
    let b = started(&mut w);
    w.bell_sound = Some("Glass".into());
    w.win_mut().window_focused = true;
    w.take_effects();
    (w, a, b)
}

pub(in crate::model::workspace) fn tab_of(w: &T, pane: PaneId) -> TabId {
    w.layout.tabs().iter().find(|t| t.root.contains(pane)).unwrap().id
}

/// `pane`'s program rings the bell; the turn ends.
fn ring(w: &mut T, pane: PaneId) {
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x07")));
    w.take_effects();
}

/// Show tab `n` (1 is the first); the turn ends.
pub(in crate::model::workspace) fn show(w: &mut T, n: u8) {
    w.run(Command::SelectTab(n), &[]).unwrap();
    w.take_effects();
}

/// The daemon says `pane`'s agent is `state` at `turn`, as a change
/// (`live`) or as it was on attaching; the turn ends.
fn agent(w: &mut T, pane: PaneId, state: Option<yori_client::AgentState>, turn: u64, live: bool) {
    let status = yori_client::AgentStatus { state, needs: None, app: Some("cargo".into()), turn, live };
    w.on_pane_event(pane, Event::Agent(status));
    w.take_effects();
}

/// [`two_tabs`], with the agent's sounds on, repeating `repeat`, and both
/// terminals listed as this person's, as a daemon lists them: so `"mine"`
/// (the default) covers them.
fn agent_tabs(repeat: AgentRepeat) -> (T, PaneId, PaneId) {
    let (mut w, a, b) = two_tabs();
    w.agent_sounds = AgentSounds { needs_you: Some("Blow".into()), finished: Some("Glass".into()), repeat };
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals) {
        t.started_by =
            Some(yori_client::Person { name: "me".into(), fingerprint: None, is_you: true, is_this_device: false });
    }
    w.on_sessions(sessions);
    w.take_effects();
    (w, a, b)
}

use yori_client::AgentState::{Blocked, Done, Error, Idle, Working};

#[test]
fn an_agent_needing_you_or_finishing_sounds_and_marks_its_tab() {
    let (mut w, a, b) = agent_tabs(AgentRepeat::Every);
    // How it was on attaching never sounds.
    agent(&mut w, a, Some(Blocked), 3, false);
    assert!(w.sounds.take().is_empty());
    agent(&mut w, a, Some(Working), 3, true);
    assert!(w.sounds.take().is_empty(), "working calls for nothing");
    // A turn ends into done: finished, and its tab marked.
    agent(&mut w, a, Some(Done), 4, true);
    assert_eq!(w.sounds.take(), ["Glass"]);
    assert!(w.tab_bell(tab_of(&w, a)) && !w.tab_bell(tab_of(&w, b)));
    // In front of them too, but unmarked.
    agent(&mut w, b, Some(Working), 0, true);
    agent(&mut w, b, Some(Blocked), 1, true);
    assert_eq!(w.sounds.take(), ["Blow"], "a turn ending blocked plays needs you only");
    assert!(!w.tab_bell(tab_of(&w, b)));
}

#[test]
fn only_entering_needs_you_sounds_and_only_a_turn_ending_finishes() {
    assert_eq!(Heard::of(None, &status(Some(Blocked), 0, true)), Some(Heard::NeedsYou));
    assert_eq!(Heard::of(Some(&status(Some(Blocked), 0, true)), &status(Some(Error), 0, true)), None);
    assert_eq!(Heard::of(Some(&status(Some(Error), 0, true)), &status(Some(Blocked), 0, true)), None);
    assert_eq!(Heard::of(Some(&status(Some(Working), 1, true)), &status(Some(Idle), 2, true)), Some(Heard::Finished));
    assert_eq!(Heard::of(Some(&status(Some(Idle), 2, true)), &status(Some(Done), 2, true)), None, "no turn ended");
    assert_eq!(Heard::of(None, &status(Some(Done), 5, true)), None, "nothing to compare with");
    assert_eq!(Heard::of(Some(&status(Some(Working), 1, true)), &status(None, 2, true)), None, "cleared");
    assert_eq!(Heard::of(Some(&status(Some(Working), 1, true)), &status(Some(Done), 2, false)), None);
}

fn status(state: Option<yori_client::AgentState>, turn: u64, live: bool) -> yori_client::AgentStatus {
    yori_client::AgentStatus { state, needs: None, app: None, turn, live }
}

#[test]
fn until_seen_an_agent_sounds_once_until_its_tab_is_viewed() {
    let (mut w, a, _b) = agent_tabs(AgentRepeat::UntilSeen);
    agent(&mut w, a, Some(Working), 0, true);
    agent(&mut w, a, Some(Done), 1, true);
    agent(&mut w, a, Some(Working), 1, true);
    agent(&mut w, a, Some(Blocked), 2, true);
    assert_eq!(w.sounds.take(), ["Glass"], "silent until seen");
    // Its own: a bell from a plain terminal still sounds.
    assert!(!w.sounds.muted().any(|_| true));
    show(&mut w, 1);
    show(&mut w, 2);
    agent(&mut w, a, Some(Working), 2, true);
    agent(&mut w, a, Some(Done), 3, true);
    assert_eq!(w.sounds.take(), ["Glass"]);
}

#[test]
fn every_time_an_agent_sounds_each_change_but_not_twice_in_two_seconds() {
    let (mut w, a, _b) = agent_tabs(AgentRepeat::Every);
    let start = Instant::now();
    w.on_agent(a, Heard::Finished, start);
    w.on_agent(a, Heard::NeedsYou, start + Duration::from_secs(1));
    w.on_agent(a, Heard::NeedsYou, start + AGENT_EVERY);
    assert_eq!(w.sounds.take(), ["Glass", "Blow"]);
}

#[test]
fn a_sound_thats_off_marks_without_sounding() {
    let (mut w, a, _b) = agent_tabs(AgentRepeat::Every);
    w.agent_sounds.finished = None;
    agent(&mut w, a, Some(Working), 0, true);
    agent(&mut w, a, Some(Done), 1, true);
    assert!(w.sounds.take().is_empty());
    assert!(w.tab_bell(tab_of(&w, a)));
}

#[test]
fn a_reporting_programs_bells_mark_but_dont_sound() {
    let (mut w, a, _b) = agent_tabs(AgentRepeat::Every);
    agent(&mut w, a, Some(Idle), 0, false);
    ring(&mut w, a);
    assert!(w.sounds.take().is_empty(), "it reports: its bells are silent");
    assert!(w.tab_bell(tab_of(&w, a)));
    // Once it has no record, they sound again.
    agent(&mut w, a, None, 0, true);
    show(&mut w, 2);
    ring(&mut w, a);
    assert_eq!(w.sounds.take(), ["Glass"]);
}

#[test]
fn a_redraw_forgets_the_status_until_the_daemon_says_it_again() {
    let (mut w, a, _b) = agent_tabs(AgentRepeat::Every);
    agent(&mut w, a, Some(Working), 0, false);
    w.on_pane_event(a, Event::Redraw(Bytes::new()));
    assert!(w.panes[&a].agent.is_none());
    // Told again as it was: nothing; a turn ending after that: finished.
    agent(&mut w, a, Some(Working), 0, false);
    agent(&mut w, a, Some(Done), 1, true);
    assert_eq!(w.sounds.take(), ["Glass"]);
}

/// `pane`'s machine lists its agent at `turn`, this person having seen
/// `seen` of them (on any of their devices); the turn ends.
fn listed(w: &mut T, pane: PaneId, turn: u64, seen: u64) {
    let id = w.panes[&pane].terminal.clone().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals).filter(|t| t.id == id) {
        t.agent = Some(yori_client::Agent {
            state: Done,
            needs: None,
            app: Some("cargo".into()),
            title: None,
            msg: None,
            progress: None,
            turn,
            held_when_heard: Duration::ZERO,
            heard: Instant::now(),
            seen,
            asked_at: None,
            moved_since_asked: false,
        });
    }
    w.on_sessions(sessions);
    w.take_effects();
}

fn seen_told(effects: &[super::super::Effect]) -> Vec<(PaneId, u64)> {
    effects
        .iter()
        .filter_map(|e| match e {
            super::super::Effect::Seen { pane, turn } => Some((*pane, *turn)),
            _ => None,
        })
        .collect()
}

#[test]
fn viewing_a_tab_tells_its_agents_daemon_each_turn_seen_once() {
    let (mut w, a, b) = agent_tabs(AgentRepeat::UntilSeen);
    // Its turns end while another tab is viewed: nothing is told.
    agent(&mut w, a, Some(Working), 0, true);
    w.on_pane_event(a, Event::Agent(status(Some(Done), 1, true)));
    assert_eq!(seen_told(&w.take_effects()), []);
    // Viewed: told once, and not again while nothing more ends.
    w.run(Command::SelectTab(1), &[]).unwrap();
    assert_eq!(seen_told(&w.take_effects()), [(a, 1)]);
    assert_eq!(seen_told(&w.take_effects()), []);
    // Another turn ends in front of them: told at once.
    w.on_pane_event(a, Event::Agent(status(Some(Working), 1, true)));
    w.on_pane_event(a, Event::Agent(status(Some(Idle), 2, true)));
    assert_eq!(seen_told(&w.take_effects()), [(a, 2)]);
    // Its daemon already has it (seen on another device): nothing.
    w.win_mut().window_focused = false;
    w.take_effects();
    agent(&mut w, a, Some(Working), 2, true);
    w.on_pane_event(a, Event::Agent(status(Some(Done), 3, true)));
    listed(&mut w, a, 3, 3);
    w.win_mut().window_focused = true;
    assert_eq!(seen_told(&w.take_effects()), []);
    // The window unfocused never sees, a pane with no agent never tells.
    assert_eq!(
        seen_told(&{
            w.run(Command::SelectTab(2), &[]).unwrap();
            w.take_effects()
        }),
        []
    );
    let _ = b;
}

#[test]
fn a_mark_an_agent_set_goes_and_its_sound_is_armed_again_once_its_turn_is_seen_anywhere() {
    let (mut w, a, b) = agent_tabs(AgentRepeat::UntilSeen);
    agent(&mut w, a, Some(Working), 0, true);
    agent(&mut w, a, Some(Done), 1, true);
    assert_eq!(w.sounds.take(), ["Glass"]);
    assert!(w.tab_bell(tab_of(&w, a)));
    // A bell rings there too: the bell's mark is its own.
    ring(&mut w, b);
    w.sounds.take();
    // Seen on the person's other device: the agent's mark goes here,
    // without viewing it, and its next turn sounds again.
    listed(&mut w, a, 1, 0);
    assert!(w.tab_bell(tab_of(&w, a)), "not seen yet");
    listed(&mut w, a, 1, 1);
    assert!(!w.tab_bell(tab_of(&w, a)));
    agent(&mut w, a, Some(Working), 1, true);
    agent(&mut w, a, Some(Done), 2, true);
    assert_eq!(w.sounds.take(), ["Glass"]);
    assert!(w.tab_bell(tab_of(&w, a)));
    // A bell's mark goes only by viewing its tab here.
    ring(&mut w, a);
    listed(&mut w, a, 2, 2);
    assert!(w.panes[&a].agent_mark.is_none() && w.tab_bell(tab_of(&w, a)));
}

#[test]
fn asking_again_with_no_turn_ended_since_it_was_seen_keeps_its_mark_until_viewed_here() {
    let (mut w, a, _b) = agent_tabs(AgentRepeat::UntilSeen);
    agent(&mut w, a, Some(Working), 0, true);
    agent(&mut w, a, Some(Done), 1, true);
    listed(&mut w, a, 1, 1);
    assert!(!w.tab_bell(tab_of(&w, a)));
    w.sounds.take();
    // Done then blocked: no turn ends, and turn 1 was seen already.
    agent(&mut w, a, Some(Blocked), 1, true);
    assert_eq!(w.sounds.take(), ["Blow"]);
    listed(&mut w, a, 1, 1);
    assert!(w.tab_bell(tab_of(&w, a)), "seen turn 1 says nothing of this ask");
    agent(&mut w, a, Some(Error), 1, true);
    agent(&mut w, a, Some(Blocked), 1, true);
    assert!(w.sounds.take().is_empty(), "still muted until seen");
    show(&mut w, 1);
    assert!(!w.tab_bell(tab_of(&w, a)));
}

/// `pane`'s terminal runs a catalog agent that doesn't
/// report, titled `title` on its screen and in its listing, started by
/// this person or another; the turn ends.
pub(in crate::model::workspace) fn claude(w: &mut T, pane: PaneId, title: &str, by_you: bool) {
    let id = w.panes[&pane].terminal.clone().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals).filter(|t| t.id == id) {
        t.program = Some(yori_client::Program { name: "claude".into(), script: None });
        t.title = Some(title.into());
        t.started_by =
            Some(yori_client::Person { name: "me".into(), fingerprint: None, is_you: by_you, is_this_device: false });
    }
    w.on_sessions(sessions);
    out(w, pane, format!("\x1b]2;{title}\x1b\\").as_bytes());
}

/// `pane`'s program writes `bytes` (live output); the turn ends.
pub(in crate::model::workspace) fn out(w: &mut T, pane: PaneId, bytes: &[u8]) {
    w.on_pane_event(pane, Event::Output(Bytes::copy_from_slice(bytes)));
    w.take_effects();
}

/// The state `pane`'s terminal is shown in (the agents section, the
/// Agents view, the pane bar's dot).
pub(in crate::model::workspace) fn shown_as(w: &T, pane: PaneId) -> Option<yori_client::agents::State> {
    let p = &w.panes[&pane];
    crate::model::agent_list::state_of(w, &p.machine, p.terminal.as_ref().unwrap())
}

use yori_client::agents::State as Shown;

#[test]
fn a_title_read_agent_ringing_while_not_working_needs_you_until_its_tab_is_viewed() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", true);
    assert_eq!(shown_as(&w, a), Some(Shown::Idle));
    // It asks, ringing the bell (its title has no spinner).
    out(&mut w, a, b"\x07");
    assert_eq!(shown_as(&w, a), Some(Shown::NeedsYou));
    // The bell still sounds once and marks its tab.
    assert_eq!(w.sounds.take(), ["Glass"], "one sound, not two");
    assert!(w.tab_bell(tab_of(&w, a)));
    out(&mut w, a, b"\x07");
    assert_eq!((shown_as(&w, a), w.sounds.take().len()), (Some(Shown::NeedsYou), 0));
    // Another tab, or the window losing focus, isn't viewing it.
    w.win_mut().window_focused = false;
    w.take_effects();
    assert_eq!(shown_as(&w, a), Some(Shown::NeedsYou));
    w.win_mut().window_focused = true;
    w.take_effects();
    // Viewed: Idle again, by its title.
    show(&mut w, 1);
    assert_eq!(shown_as(&w, a), Some(Shown::Idle));
    assert!(w.bell_asks.is_empty());
}

#[test]
fn a_title_read_agent_that_needs_you_works_again_once_its_title_shows_a_spinner() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", true);
    out(&mut w, a, b"\x07");
    assert_eq!(shown_as(&w, a), Some(Shown::NeedsYou));
    // The daemon's listing lags (a spinner listed before the bell is
    // read): only the pane's own screen, in order with the bell, counts.
    let id = w.panes[&a].terminal.clone().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals).filter(|t| t.id == id) {
        t.title = Some("⠋ Fix the flaky test".into());
    }
    w.on_sessions(sessions);
    w.take_effects();
    assert_eq!(shown_as(&w, a), Some(Shown::NeedsYou), "a listed title never clears it");
    // Answered: its screen's title shows a spinner. Working.
    claude(&mut w, a, "⠙ Fix the flaky test", true);
    assert_eq!(shown_as(&w, a), Some(Shown::Working));
    assert!(w.bell_asks.is_empty());
    // Idle again without a bell: Idle, never Needs you.
    claude(&mut w, a, "✳ Fix the flaky test", true);
    assert_eq!(shown_as(&w, a), Some(Shown::Idle));
}

#[test]
fn a_turn_ending_spinner_then_waiting_then_a_bell_in_one_piece_of_output_needs_you() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", true);
    // Its last spinner frame, its waiting title and its bell, coalesced.
    out(&mut w, a, "\x1b]2;⠋ Fix\x1b\\\x1b]2;✳ Fix\x1b\\\x07".as_bytes());
    assert_eq!(shown_as(&w, a), Some(Shown::NeedsYou));
    // Asking again in the same way while it already needs you keeps it.
    out(&mut w, a, "\x1b]2;⠋ Fix\x1b\\\x1b]2;✳ Fix\x1b\\\x07".as_bytes());
    assert_eq!(shown_as(&w, a), Some(Shown::NeedsYou));
    // A bell then a spinner in one piece: it started again, so it no
    // longer needs you (Working once its listing has the spinner too).
    out(&mut w, a, "\x07\x1b]2;⠙ Fix\x1b\\".as_bytes());
    assert!(w.bell_asks.is_empty());
    assert_ne!(shown_as(&w, a), Some(Shown::NeedsYou));
}

#[test]
fn a_title_read_agent_ringing_while_working_stays_working() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "⠋ Fix the flaky test", true);
    out(&mut w, a, b"\x07");
    assert_eq!(shown_as(&w, a), Some(Shown::Working));
    assert!(w.bell_asks.is_empty());
    assert_eq!(w.sounds.take(), ["Glass"], "the bell sounds as ever");
    // A spinner and a bell in one piece of output: the bell came while
    // working. Then idle and a bell in one piece: needs you.
    out(&mut w, a, "\x1b]2;⠙ Still going\x1b\\\x07".as_bytes());
    assert!(w.bell_asks.is_empty());
    out(&mut w, a, "\x1b]2;✳ Waiting\x1b\\\x07".as_bytes());
    assert!(!w.bell_asks.is_empty());
}

#[test]
fn a_reporter_or_a_plain_terminal_is_unchanged_by_its_bell() {
    let (mut w, a, b) = agent_tabs(AgentRepeat::UntilSeen);
    // A catalog agent that reports: its record decides, its bells silent.
    claude(&mut w, a, "✳ Fix the flaky test", true);
    listed(&mut w, a, 1, 1);
    agent(&mut w, a, Some(Idle), 1, false);
    ring(&mut w, a);
    assert!(w.bell_asks.is_empty());
    assert!(w.sounds.take().is_empty(), "a reporter's bells stay silent");
    assert_eq!(shown_as(&w, a), Some(Shown::Idle));
    // A plain shell (no agent): only the bell's sound and mark.
    w.take_effects();
    show(&mut w, 1);
    out(&mut w, b, b"\x07");
    assert!(w.bell_asks.is_empty());
    assert_eq!(shown_as(&w, b), None);
}

#[test]
fn a_title_read_agent_ringing_in_the_tab_viewed_is_seen_at_once() {
    let (mut w, _a, b) = two_tabs();
    claude(&mut w, b, "✳ Fix the flaky test", true);
    out(&mut w, b, b"\x07");
    assert_eq!(shown_as(&w, b), Some(Shown::Idle));
    assert_eq!(w.sounds.take(), ["Glass"]);
}

#[test]
fn clicking_a_sound_choice_plays_it_once_the_chosen_one_too_and_off_plays_nothing() {
    let (mut w, _a, _b) = two_tabs();
    assert!(w.preview_choice("bell_sound", "Glass"));
    assert_eq!(w.sounds.take(), ["Glass"]);
    // Clicked again (already chosen): again.
    assert!(w.preview_choice("bell_sound", "Glass"));
    assert!(w.preview_choice("needs_you_sound", "Blow"));
    assert!(w.preview_choice("finished_sound", "complete"));
    assert_eq!(w.sounds.take(), ["Glass", "Blow", "complete"]);
    assert_eq!((w.sounds.played, w.sounds.last.as_deref()), (4, Some("complete")));
    // Off, and other settings' words, play nothing.
    assert!(!w.preview_choice("bell_sound", "off"));
    assert!(!w.preview_choice("needs_you_sound", "off"));
    assert!(!w.preview_choice("theme", "dark"));
    assert!(w.sounds.take().is_empty());
}

#[test]
fn a_bell_elsewhere_sounds_once_and_marks_its_tab_until_viewed() {
    let (mut w, a, b) = two_tabs();
    ring(&mut w, a);
    assert_eq!(w.sounds.take(), vec!["Glass".to_string()]);
    assert_eq!((w.sounds.played, w.sounds.last.as_deref()), (1, Some("Glass")));
    assert!(w.tab_bell(tab_of(&w, a)) && !w.tab_bell(tab_of(&w, b)));
    // Again: still marked, silent until seen.
    ring(&mut w, a);
    ring(&mut w, a);
    assert_eq!(w.sounds.played, 1);
    assert!(w.sounds.take().is_empty());
    assert_eq!(w.sounds.muted().count(), 1);
    // Viewed: the mark goes, and it may sound again.
    show(&mut w, 1);
    assert!(!w.tab_bell(tab_of(&w, a)));
    assert_eq!(w.sounds.muted().count(), 0);
    ring(&mut w, a);
    assert_eq!(w.sounds.played, 2);
    assert!(!w.tab_bell(tab_of(&w, a)), "a bell in the tab viewed adds no mark");
}

#[test]
fn in_front_it_sounds_once_then_again_only_after_looking_away_and_back() {
    let (mut w, _a, b) = two_tabs();
    ring(&mut w, b);
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 1, "once, in front of them");
    // Away to another tab and back.
    show(&mut w, 1);
    show(&mut w, 2);
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 2);
    // Away to another app and back.
    w.win_mut().window_focused = false;
    w.take_effects();
    w.win_mut().window_focused = true;
    w.take_effects();
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 3);
    // Minimised and back counts too.
    w.win_mut().window_shown = false;
    w.take_effects();
    w.win_mut().window_shown = true;
    w.take_effects();
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 4);
    // Merely staying in front never re-arms it: no timer.
    for _ in 0..5 {
        w.take_effects();
        ring(&mut w, b);
    }
    assert_eq!(w.sounds.played, 4);
}

#[test]
fn in_another_app_the_tab_shown_is_marked_and_coming_back_clears_it() {
    let (mut w, _a, b) = two_tabs();
    w.win_mut().window_focused = false;
    w.take_effects();
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 1, "sounds whether or not they look");
    assert!(w.tab_bell(tab_of(&w, b)), "the tab shown isn't viewed without the focus");
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 1);
    w.win_mut().window_focused = true;
    w.take_effects();
    assert!(!w.tab_bell(tab_of(&w, b)));
    ring(&mut w, b);
    assert_eq!(w.sounds.played, 2, "seen after the sound: armed again");
}

#[test]
fn with_the_sound_off_a_bell_marks_its_tab_and_plays_nothing() {
    let (mut w, a, _b) = two_tabs();
    w.bell_sound = None;
    ring(&mut w, a);
    assert_eq!(w.sounds.played, 0);
    assert!(w.sounds.take().is_empty());
    assert!(w.tab_bell(tab_of(&w, a)));
    // Turned back on, the first bell sounds: off muted nothing.
    w.bell_sound = Some("Blow".into());
    ring(&mut w, a);
    assert_eq!((w.sounds.played, w.sounds.last.as_deref()), (1, Some("Blow")));
}

#[test]
fn a_bell_replayed_by_a_redraw_never_sounds() {
    let (mut w, a, _b) = two_tabs();
    // A reattach's redraw replays the screen: it isn't rung again.
    w.on_pane_event(a, Event::Redraw(Bytes::from_static(b"\x07")));
    w.take_effects();
    assert_eq!(w.panes[&a].bells, 1);
    assert_eq!(w.sounds.played, 0);
    assert!(!w.tab_bell(tab_of(&w, a)));
}

/// The right half of the panes is under a list.
const RIGHT_COVERED: &str = r#"{ "format": 1, "root": { "type": "panes", "floats": [
    { "type": "machines", "at": "right", "width": { "share": 0.5 }, "height": { "share": 1 } }
] } }"#;

#[test]
fn an_agent_under_a_float_marks_its_tab_until_it_can_be_seen() {
    let (mut w, a, b) = agent_tabs(AgentRepeat::UntilSeen);
    w.run(Command::SplitRight, &[]).unwrap();
    let right = started(&mut w);
    crate::model::workspace::layouts::tests::show(&mut w, RIGHT_COVERED);
    assert_eq!(w.viewed_panes(), [b], "{a:?} is in the tab behind, {right:?} under the list");
    ring(&mut w, b);
    assert!(!w.tab_bell(tab_of(&w, b)));
    ring(&mut w, right);
    agent(&mut w, right, Some(Working), 1, true);
    agent(&mut w, right, Some(Done), 2, true);
    assert!(w.tab_bell(tab_of(&w, right)));
    let terminal = (w.machines.local_id().clone(), w.panes[&right].terminal.clone().unwrap());
    assert!(!w.viewed_terminals().contains(&terminal), "so it notifies");
    crate::model::workspace::layouts::tests::show(&mut w, r#"{ "format": 1, "root": { "type": "panes" } }"#);
    w.note_viewed();
    assert!(!w.tab_bell(tab_of(&w, right)) && w.viewed_terminals().contains(&terminal));
}
