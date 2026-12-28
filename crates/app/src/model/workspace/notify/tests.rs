use super::super::tests::{T, connected, started};
use super::notifications::PROGRAM_NOTE_EVERY;
use super::*;
use crate::model::commands::Command;
use std::time::{Duration, Instant};
use yori_client::{Agent, AgentNeeds, Fingerprint, Member, MemberId, Person, Role, Session, SessionId, Size, Terminal};

pub(in crate::model::workspace) fn you() -> Person {
    Person { name: "me".into(), fingerprint: None, is_you: true, is_this_device: false }
}

pub(in crate::model::workspace) fn kai() -> Person {
    Person {
        name: "kai".into(),
        fingerprint: Fingerprint::parse("c000c000c000c001"),
        is_you: false,
        is_this_device: false,
    }
}

fn member(person: &Person) -> Member {
    Member {
        id: MemberId::for_tests(7),
        name: person.name.clone(),
        fingerprint: person.fingerprint,
        role: Role::Editor,
        is_you: person.is_you,
        counted_as: None,
        this_connection: false,
    }
}

/// What a test's machine lists of its agent `bot`, in session `api`.
#[derive(Clone)]
pub(in crate::model::workspace) struct Bot {
    pub(in crate::model::workspace) state: AgentState,
    pub(in crate::model::workspace) turn: u64,
    pub(in crate::model::workspace) seen: u64,
    pub(in crate::model::workspace) by: Person,
    pub(in crate::model::workspace) driver: Option<Person>,
    pub(in crate::model::workspace) running: TerminalState,
    /// It is a helper of `api/lead`, listed beside it.
    pub(in crate::model::workspace) helper: bool,
    /// Its parent's terminal's state, as its machine lists it; `None`:
    /// no longer listed (removed).
    pub(in crate::model::workspace) lead: Option<TerminalState>,
}

impl Bot {
    pub(in crate::model::workspace) fn mine() -> Bot {
        Bot {
            state: AgentState::Idle,
            turn: 0,
            seen: 0,
            by: you(),
            driver: None,
            running: TerminalState::Running,
            helper: false,
            lead: Some(TerminalState::Running),
        }
    }

    fn session(&self) -> Session {
        let agent = Agent {
            state: self.state,
            needs: (self.state == AgentState::Blocked).then_some(AgentNeeds::Permission),
            app: Some("bot".into()),
            title: Some("Refactor auth".into()),
            msg: Some("Asks to run the migration".into()),
            progress: None,
            turn: self.turn,
            held_when_heard: Duration::ZERO,
            heard: Instant::now(),
            seen: self.seen,
            asked_at: None,
            moved_since_asked: false,
        };
        let bot = Terminal {
            id: TerminalId::new("bot"),
            session: SessionId::new("api"),
            name: "1".into(),
            folder: None,
            command: "bot".into(),
            title: None,
            size: Size::new(80, 24),
            state: self.running.clone(),
            watchers: self.driver.iter().map(member).collect(),
            driver: self.driver.as_ref().map(member),
            keep: false,
            program: None,
            started_by: Some(self.by.clone()),
            agent: Some(agent),
            parent: self.helper.then(|| TerminalId::new("lead")),
            conversation: None,
            ports: Vec::new(),
            mic_ready: false,
        };
        let mut terminals = vec![bot.clone()];
        if let Some(lead) = self.lead.clone().filter(|_| self.helper) {
            // Its parent: a shell of the same starter's, no agent.
            terminals.push(Terminal {
                id: TerminalId::new("lead"),
                name: "lead".into(),
                command: "sh".into(),
                state: lead,
                watchers: Vec::new(),
                driver: None,
                agent: None,
                parent: None,
                ..bot
            });
        }
        Session {
            id: SessionId::new("api"),
            name: "api".into(),
            terminals,
            structure: Default::default(),
            role: Role::Owner,
            shared: true,
        }
    }
}

/// The machine lists `bot`, with the session the test's own tab is in;
/// what the window is asked to do then.
pub(in crate::model::workspace) fn lists(w: &mut T, bot: &Bot) -> Vec<Op> {
    let mut sessions: Vec<Session> = crate::model::workspace::tests::listed_again(w.local_sessions())
        .into_iter()
        .filter(|s| s.id.as_str() != "api")
        .collect();
    let mut api = bot.session();
    // Its tabs as its machine keeps them, once a tab here has it.
    if let Some(old) = w.local_sessions().iter().find(|s| s.id == api.id) {
        api.structure = old.structure.clone();
    }
    sessions.push(api);
    Workspace::on_sessions(w, sessions);
    w.take_effects();
    w.notifications.take()
}

/// A window with one tab of its own (not the agent's), focused.
pub(in crate::model::workspace) fn window() -> T {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.win_mut().window_focused = true;
    w.take_effects();
    w
}

fn shows(ops: &[Op]) -> Vec<(Kind, String, String, Option<u64>)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Show { note, replaces } => Some((note.kind, note.title.clone(), note.body.clone(), *replaces)),
            Op::Withdraw { .. } => None,
        })
        .collect()
}

fn withdrawn(ops: &[Op]) -> usize {
    ops.iter().filter(|o| matches!(o, Op::Withdraw { .. })).count()
}

#[test]
fn an_agent_needing_you_or_finishing_unseen_notifies_once_its_listing_says_so() {
    // A machine's first listing (the app launching or reaching it):
    // nothing, whatever its agents' states (as sounds on attaching).
    let mut bot = Bot::mine();
    bot.state = AgentState::Blocked;
    let mut w = connected(None, vec![bot.session()]);
    w.win_mut().window_focused = true;
    w.take_effects();
    assert_eq!(w.notifications.take(), []);
    bot.state = AgentState::Working;
    assert_eq!(lists(&mut w, &bot), []);
    // It asks: needs you, its message over where it runs.
    bot.state = AgentState::Blocked;
    bot.turn = 1;
    let ops = lists(&mut w, &bot);
    assert_eq!(
        shows(&ops),
        [(Kind::NeedsYou, "api/1 needs you".into(), "Asks to run the migration\non box".into(), None)]
    );
    // Blocked to failed: still needing you, nothing new (as the sounds).
    bot.state = AgentState::Error;
    assert_eq!(lists(&mut w, &bot), []);
    assert_eq!(w.notifications.showing().count(), 1);
    // Answered and working: it moved on, withdrawn.
    bot.state = AgentState::Working;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
    // A turn ends into done (or idle) unseen: finished, its title.
    bot.state = AgentState::Done;
    bot.turn = 2;
    let ops = lists(&mut w, &bot);
    assert_eq!(shows(&ops), [(Kind::Finished, "api/1 finished".into(), "Refactor auth\non box".into(), None)]);
    assert_eq!((w.notifications.shown, w.notifications.withdrawn), (2, 1));
    assert_eq!(w.notifications.last.as_ref().map(|n| n.kind), Some(Kind::Finished));
    // Done to idle with no turn ended: nothing.
    bot.state = AgentState::Idle;
    assert_eq!(shows(&lists(&mut w, &bot)), []);
    // Seen on another device: Idle, withdrawn.
    bot.seen = 2;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
    // A turn that ends already seen never notifies.
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Done;
    bot.turn = 3;
    bot.seen = 3;
    assert_eq!(lists(&mut w, &bot), []);
}

#[test]
fn a_newer_one_replaces_the_one_shown_and_seen_withdraws_it() {
    let mut w = window();
    let mut bot = Bot::mine();
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    let first = lists(&mut w, &bot);
    let Some(Op::Show { note, .. }) = first.first() else { panic!("{first:?}") };
    let id = note.id;
    // Answered and finished within one listing: finished replaces it.
    bot.state = AgentState::Done;
    bot.turn = 1;
    let ops = lists(&mut w, &bot);
    assert_eq!(withdrawn(&ops), 0, "replaced, not withdrawn: {ops:?}");
    assert!(matches!(shows(&ops).as_slice(), [(Kind::Finished, _, _, Some(r))] if *r == id), "{ops:?}");
    // One shown for a terminal at a time; the next replaces it (done
    // to blocked, no turn ended).
    let id = w.notifications.showing().next().unwrap().id;
    bot.state = AgentState::Blocked;
    let ops = lists(&mut w, &bot);
    assert!(matches!(shows(&ops).as_slice(), [(Kind::NeedsYou, _, _, Some(r))] if *r == id), "{ops:?}");
    assert_eq!((w.notifications.showing().count(), w.notifications.withdrawn), (1, 0));
    // The turn it ended into (1) seen elsewhere: withdrawn though it
    // still needs you.
    bot.seen = 1;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
}

#[test]
fn several_changes_in_one_listing_and_a_new_agent_in_a_later_one_still_notify() {
    let mut w = window();
    let mut bot = Bot::mine();
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    bot.turn = 1;
    let ops = lists(&mut w, &bot);
    let Some(Op::Show { note, .. }) = ops.first() else { panic!("{ops:?}") };
    let first = note.id;
    // Answered, working, blocked again, all within a tenth: one
    // listing, a turn more. A new ask, in place of the first.
    bot.turn = 2;
    let ops = lists(&mut w, &bot);
    assert!(matches!(shows(&ops).as_slice(), [(Kind::NeedsYou, _, _, Some(r))] if *r == first), "{ops:?}");
    // Blocked to failed, no turn: nothing new.
    bot.state = AgentState::Error;
    assert_eq!(lists(&mut w, &bot), []);
    // A new agent in a later listing of a machine heard before (its
    // first report already asking): compared with idle, so it asks.
    let mut other = bot.session();
    other.id = SessionId::new("web");
    other.name = "web".into();
    other.terminals[0].id = TerminalId::new("web-bot");
    other.terminals[0].session = other.id.clone();
    let mut sessions: Vec<Session> = crate::model::workspace::tests::listed_again(w.local_sessions());
    sessions.push(other);
    Workspace::on_sessions(&mut w, sessions);
    w.take_effects();
    let ops = w.notifications.take();
    assert!(matches!(shows(&ops).as_slice(), [(Kind::NeedsYou, title, _, _)] if title == "web/1 needs you"), "{ops:?}");
}

#[test]
fn someone_else_taking_the_drive_of_anothers_agent_withdraws_it_for_mine() {
    let mut w = window();
    let mut bot = Bot { by: kai(), driver: Some(you()), ..Bot::mine() };
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    bot.driver = Some(kai());
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
}

#[test]
fn an_ask_with_no_turn_ended_since_it_was_seen_stays_until_it_moves_on_or_is_viewed() {
    let mut w = window();
    let mut bot = Bot::mine();
    bot.state = AgentState::Done;
    bot.turn = 1;
    bot.seen = 1;
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    bot.seen = 1;
    assert_eq!(lists(&mut w, &bot), [], "seen 1 says nothing of this ask");
    bot.state = AgentState::Idle;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
}

#[test]
fn mine_is_yours_and_those_you_drive_all_is_every_one_and_off_none() {
    let mut w = window();
    // Kai's, nobody driving: not for "mine".
    let mut bot = Bot { by: kai(), ..Bot::mine() };
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(lists(&mut w, &bot), []);
    // Kai's, which you drive: yours to answer.
    bot.state = AgentState::Working;
    bot.driver = Some(you());
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    // Kai's, which kai drives: not yours, unless "all".
    bot.state = AgentState::Working;
    bot.driver = Some(kai());
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
    bot.state = AgentState::Blocked;
    assert_eq!(lists(&mut w, &bot), []);
    w.set_notify(Notify::All);
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    // Back to "mine": what isn't for it now goes; "off" shows nothing.
    w.set_notify(Notify::Mine);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    w.set_notify(Notify::Off);
    let mut mine = Bot::mine();
    mine.state = AgentState::Working;
    lists(&mut w, &mine);
    mine.state = AgentState::Blocked;
    assert_eq!(lists(&mut w, &mine), []);
}

#[test]
fn a_helper_of_yours_notifies_when_it_needs_you_never_when_it_finishes() {
    // Its parent waits on it.
    let mut w = window();
    let mut bot = Bot { helper: true, ..Bot::mine() };
    lists(&mut w, &bot);
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Done;
    bot.turn = 1;
    assert_eq!(lists(&mut w, &bot), [], "a helper's Finished is its parent's to wait on");
    bot.state = AgentState::Blocked;
    let ops = lists(&mut w, &bot);
    assert_eq!(shows(&ops).len(), 1, "{ops:?}");
    // Answered, then finished: the ask goes, and nothing replaces it.
    bot.state = AgentState::Done;
    bot.turn = 2;
    let ops = lists(&mut w, &bot);
    assert_eq!((shows(&ops).len(), withdrawn(&ops)), (0, 1), "{ops:?}");
    // A helper you drive is yours to answer and to see finish.
    bot.driver = Some(you());
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Done;
    bot.turn = 3;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    // Letting go of its drive: that Finished is its parent's again, so
    // it goes.
    bot.driver = None;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
    // "all": every agent's every change, a helper's Finished too.
    w.set_notify(Notify::All);
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Done;
    bot.turn = 4;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    // Back to "mine": a helper's Finished shown under "all" goes.
    w.set_notify(Notify::Mine);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
}

#[test]
fn a_helpers_finished_stays_quiet_only_while_its_parent_runs() {
    // B: once its parent has ended, an
    // `--outlive` helper's Finished is yours, as any agent's of yours.
    let mut w = window();
    let mut bot = Bot { helper: true, ..Bot::mine() };
    lists(&mut w, &bot);
    let finishes = |w: &mut T, bot: &mut Bot| {
        bot.state = AgentState::Working;
        lists(w, bot);
        bot.state = AgentState::Done;
        bot.turn += 1;
        lists(w, bot)
    };
    // Its parent runs: its Finished is its parent's to wait on.
    assert_eq!(finishes(&mut w, &mut bot), [], "its parent runs");
    // Its parent's holder isn't answering: it still runs, so still quiet.
    bot.lead = Some(TerminalState::Unreachable);
    assert_eq!(finishes(&mut w, &mut bot), [], "its parent still runs, unreachable");
    // Its parent ended, and it was started to outlive it: notifies.
    bot.lead = Some(TerminalState::Exited { code: Some(0), ended_by: None });
    let ops = finishes(&mut w, &mut bot);
    assert_eq!(shows(&ops), [(Kind::Finished, "api/1 finished".into(), "Refactor auth\non box".into(), None)]);
    // Its parent lost, or removed: nothing waits on it either.
    bot.lead = Some(TerminalState::Lost);
    assert_eq!(shows(&finishes(&mut w, &mut bot)).len(), 1);
    bot.lead = None;
    assert_eq!(shows(&finishes(&mut w, &mut bot)).len(), 1);
    // Still a helper: "mine" by its starter, its Needs you notifies.
    bot.state = AgentState::Blocked;
    assert!(matches!(shows(&lists(&mut w, &bot)).as_slice(), [(Kind::NeedsYou, ..)]));

    // A helper not started to outlive it ends with its parent: the
    // daemon ends it as `yori kill` does once its parent's program has
    // ended, so it has no turn left to finish, and its ask goes with it.
    let mut w = window();
    let mut bot = Bot { helper: true, ..Bot::mine() };
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    bot.lead = Some(TerminalState::Exited { code: Some(0), ended_by: None });
    bot.running = TerminalState::Exited { code: None, ended_by: None };
    let ops = lists(&mut w, &bot);
    assert_eq!((shows(&ops).len(), withdrawn(&ops)), (0, 1), "{ops:?}");
}

/// The agent's session opened in a tab here; the window focused on it.
pub(in crate::model::workspace) fn viewing(w: &mut T) {
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    w.take_effects();
    assert!(w.viewed_terminals().contains(&(w.machines.local_id().clone(), TerminalId::new("bot"))));
}

#[test]
fn its_tab_viewed_shows_none_and_viewing_it_withdraws_it() {
    let mut w = window();
    let mut bot = Bot::mine();
    lists(&mut w, &bot);
    viewing(&mut w);
    // Viewed: a turn ending, or an ask, shows none.
    bot.state = AgentState::Blocked;
    assert_eq!(lists(&mut w, &bot), []);
    // Its tab still selected, the window unfocused: not viewed.
    w.win_mut().window_focused = false;
    w.take_effects();
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Done;
    bot.turn = 1;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    // Focused again: viewed, withdrawn without a listing.
    w.win_mut().window_focused = true;
    w.take_effects();
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    // Minimised: not viewed either.
    w.win_mut().window_shown = false;
    w.take_effects();
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
}

#[test]
fn a_terminal_ended_removed_or_unreachable_withdraws_it_and_coming_back_says_nothing_new() {
    let mut w = window();
    let mut bot = Bot::mine();
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    lists(&mut w, &bot);
    // Unreachable: kept (its machine knows nothing moved on); reachable
    // again, still blocked: nothing new, still shown.
    bot.running = TerminalState::Unreachable;
    assert_eq!(lists(&mut w, &bot), []);
    bot.running = TerminalState::Running;
    assert_eq!(lists(&mut w, &bot), []);
    assert_eq!(w.notifications.showing().count(), 1);
    // Exited: withdrawn.
    bot.running = TerminalState::Exited { code: Some(0), ended_by: None };
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
    bot.running = TerminalState::Running;
    lists(&mut w, &bot);
    // Removed: withdrawn.
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    assert_eq!(shows(&lists(&mut w, &bot)).len(), 1);
    let sessions: Vec<Session> = crate::model::workspace::tests::listed_again(w.local_sessions())
        .into_iter()
        .filter(|s| s.id.as_str() != "api")
        .collect();
    w.on_sessions(sessions);
    w.take_effects();
    assert_eq!(withdrawn(&w.notifications.take()), 1);
}

#[test]
fn another_machines_agent_notifies_on_its_name_and_goes_when_that_machine_is_let_go() {
    let mut w = window();
    let fp = crate::model::machines::tests_support::fingerprint(3);
    let build = MachineId::of(&fp);
    let machine = || yori_client::Machine {
        name: "build".into(),
        fingerprint: fp,
        addresses: vec!["10.0.0.3:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
    };
    w.on_machines(vec![machine()]);
    w.take_effects();
    let mut bot = Bot::mine();
    w.on_machine_sessions(&build, vec![bot.session()]);
    bot.state = AgentState::Blocked;
    w.on_machine_sessions(&build, vec![bot.session()]);
    w.take_effects();
    let ops = w.notifications.take();
    assert_eq!(
        shows(&ops),
        [(Kind::NeedsYou, "api/1 needs you".into(), "Asks to run the migration\non build".into(), None)]
    );
    w.on_machines(vec![]);
    w.take_effects();
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    assert_eq!(w.notifications.showing().count(), 0);
}

#[test]
fn a_click_goes_to_its_pane_and_one_no_longer_listed_opens_the_agents_view() {
    let mut w = window();
    let mut bot = Bot::mine();
    lists(&mut w, &bot);
    w.win_mut().window_focused = false;
    w.take_effects();
    bot.state = AgentState::Blocked;
    let ops = lists(&mut w, &bot);
    let Some(Op::Show { note, .. }) = ops.first() else { panic!("{ops:?}") };
    w.notification_clicked(note.id).unwrap();
    let focused = w.layout.stored_focus().and_then(|p| w.panes.get(&p)).and_then(|p| p.terminal.clone());
    assert_eq!(focused, Some(TerminalId::new("bot")));
    assert_eq!((w.notifications.clicked, w.notifications.withdrawn), (1, 0));
    assert!(w.notification_clicked(note.id).is_err(), "it's gone");
    // One whose agent is no longer listed (a race with its removal).
    w.run(Command::SelectTab(1), &[]).unwrap();
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    let ops = lists(&mut w, &bot);
    let Some(Op::Show { note, .. }) = ops.first() else { panic!("{ops:?}") };
    let id = note.id;
    let key = (w.machines.local_id().clone(), TerminalId::new("bot"));
    w.notifications.heard.remove(&key);
    let sessions = w.local_sessions().iter().filter(|s| s.id.as_str() != "api").cloned().collect();
    w.machines.get_mut(&key.0).unwrap().sessions = sessions;
    w.notification_clicked(id).unwrap();
    assert!(w.agents_view_shown());
    // Withdrawn as the person clicked it: the click still goes.
    w.run(Command::SelectTab(1), &[]).unwrap();
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    let ops = lists(&mut w, &bot);
    let Some(Op::Show { note, .. }) = ops.first() else { panic!("{ops:?}") };
    let id = note.id;
    bot.state = AgentState::Working;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 1);
    w.notification_clicked(id).unwrap();
    let focused = w.layout.stored_focus().and_then(|p| w.panes.get(&p)).and_then(|p| p.terminal.clone());
    assert_eq!(focused, Some(TerminalId::new("bot")));
    assert!(w.notification_clicked(id).is_err(), "once");
    // Gone by the person's hand: nothing to withdraw.
    bot.state = AgentState::Working;
    lists(&mut w, &bot);
    bot.state = AgentState::Blocked;
    let ops = lists(&mut w, &bot);
    let Some(Op::Show { note, .. }) = ops.first() else { panic!("{ops:?}") };
    w.notification_gone(note.id);
    bot.state = AgentState::Working;
    assert_eq!(withdrawn(&lists(&mut w, &bot)), 0);
}

// ---- A title-read agent's bell, and programs' own notifications ----

use super::super::bell::tests::{claude, out, show, two_tabs};

/// Each shown: its kind, title and body.
fn notes(ops: &[Op]) -> Vec<(Kind, String, String)> {
    shows(ops).into_iter().map(|(k, t, b, _)| (k, t, b)).collect()
}

#[test]
fn a_title_read_agent_needing_you_by_its_bell_out_of_view_notifies_until_viewed() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", true);
    w.notifications.take();
    out(&mut w, a, b"\x07");
    let address = w.panes[&a].address.clone().unwrap();
    assert_eq!(
        notes(&w.notifications.take()),
        [(Kind::BellNeedsYou, format!("Claude Code in {address} needs you"), "Fix the flaky test\non box".into())]
    );
    assert_eq!(w.notifications.last.as_ref().map(|n| n.kind.as_str()), Some("bell_needs_you"));
    // Ringing again while it still needs you: nothing new.
    out(&mut w, a, b"\x07");
    assert_eq!(w.notifications.take(), []);
    // A listing in between doesn't take it away (it has no record).
    let sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    w.on_sessions(sessions);
    w.take_effects();
    assert_eq!(withdrawn(&w.notifications.take()), 0);
    // Viewed: withdrawn.
    show(&mut w, 1);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    assert_eq!(w.notifications.showing().count(), 0);
}

#[test]
fn a_title_read_agent_working_again_withdraws_its_bells_notification() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", true);
    out(&mut w, a, b"\x07");
    assert_eq!(w.notifications.showing().count(), 1);
    w.notifications.take();
    claude(&mut w, a, "⠋ Fix the flaky test", true);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    // While working, a bell notifies nothing.
    out(&mut w, a, b"\x07");
    assert_eq!(w.notifications.take(), []);
}

#[test]
fn a_title_read_agents_bell_notifies_by_the_setting_and_never_in_view() {
    // In view: none.
    let (mut w, _a, b) = two_tabs();
    claude(&mut w, b, "✳ Fix the flaky test", true);
    out(&mut w, b, b"\x07");
    assert_eq!(w.notifications.shown, 0);
    // Another person's agent, which you don't drive: not for "mine".
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", false);
    out(&mut w, a, b"\x07");
    assert_eq!(w.notifications.shown, 0);
    // "all": shown.
    w.set_notify(Notify::All);
    show(&mut w, 1);
    show(&mut w, 2);
    out(&mut w, a, b"\x07");
    assert_eq!(w.notifications.shown, 1);
    // "off": none, and the one shown goes.
    w.set_notify(Notify::Off);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    show(&mut w, 1);
    show(&mut w, 2);
    out(&mut w, a, b"\x07");
    assert_eq!(w.notifications.shown, 1);
}

#[test]
fn osc_9_and_osc_777_notify_with_their_text_and_viewing_withdraws_them() {
    let (mut w, a, b) = two_tabs();
    w.notifications.take();
    let address = w.panes[&a].address.clone().unwrap();
    // Your own terminal (started by you): OSC 9, its text.
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals) {
        t.started_by = Some(you());
    }
    w.on_sessions(sessions);
    w.take_effects();
    out(&mut w, a, b"\x1b]9;Build finished in 4m 12s\x07");
    assert_eq!(
        notes(&w.notifications.take()),
        [(Kind::Program, address.clone(), "Build finished in 4m 12s\non box".into())]
    );
    assert_eq!(w.notifications.last.as_ref().map(|n| n.kind.as_str()), Some("program"));
    // No sound for it (only the bell sounds).
    assert!(w.sounds.take().is_empty());
    // OSC 777, a while later: its title and body, in its place.
    let later = Instant::now() + PROGRAM_NOTE_EVERY;
    w.on_program_note(a, "Tests".into(), "All 812 passed".into(), later);
    let ops = w.notifications.take();
    assert_eq!(notes(&ops), [(Kind::Program, "Tests".into(), format!("All 812 passed\n{address} on box"))]);
    assert!(matches!(ops.as_slice(), [Op::Show { replaces: Some(_), .. }]), "{ops:?}");
    // Viewed: withdrawn.
    show(&mut w, 1);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    // A progress report (OSC 9;4) never notifies; in view, none either.
    show(&mut w, 2);
    out(&mut w, a, b"\x1b]9;4;1;50\x1b\\\x1b]9;4\x1b\\");
    out(&mut w, b, b"\x1b]777;notify;Seen;here\x1b\\");
    assert_eq!(w.notifications.take(), []);
}

#[test]
fn a_programs_text_is_cleaned_bounded_and_rate_bound_and_mine_or_all_or_off_applies() {
    let (mut w, a, _b) = two_tabs();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals) {
        t.started_by = Some(kai());
    }
    w.on_sessions(sessions);
    w.take_effects();
    let now = Instant::now();
    // Kai's terminal, which you don't drive: not for "mine".
    w.on_program_note(a, String::new(), "hello".into(), now);
    assert_eq!(w.notifications.take(), []);
    w.set_notify(Notify::All);
    // Control characters dropped, the text bounded as a report's.
    let long = "x".repeat(400);
    w.on_program_note(a, "Bad\x1b[31m title\u{7}".into(), format!("line\u{0}{long}"), now);
    let ops = w.notifications.take();
    let [Op::Show { note, .. }] = ops.as_slice() else { panic!("{ops:?}") };
    assert_eq!(note.title, "Bad[31m title");
    let first = note.body.lines().next().unwrap();
    assert_eq!(first.chars().count(), yori_client::MAX_AGENT_MSG);
    assert!(first.starts_with("linexxx") && first.ends_with('…'), "{first}");
    // Another within 2 s of it: dropped (a program printing them in a
    // loop starts no flood of notifications).
    w.on_program_note(a, String::new(), "again".into(), now + Duration::from_secs(1));
    assert_eq!(w.notifications.take(), []);
    // Nothing left once cleaned: nothing shown.
    w.on_program_note(a, "\u{7}".into(), " \u{1b} ".into(), now + PROGRAM_NOTE_EVERY);
    assert_eq!(w.notifications.take(), []);
    // Off: none.
    w.set_notify(Notify::Off);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
    w.on_program_note(a, String::new(), "hello".into(), now + Duration::from_secs(9));
    assert_eq!(w.notifications.take(), []);
}

#[test]
fn a_click_on_a_programs_own_from_a_plain_shell_goes_to_its_pane() {
    let (mut w, a, _b) = two_tabs();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| &mut s.terminals) {
        t.started_by = Some(you());
    }
    w.on_sessions(sessions);
    w.take_effects();
    out(&mut w, a, b"\x1b]9;Build finished\x07");
    let ops = w.notifications.take();
    let [Op::Show { note, .. }] = ops.as_slice() else { panic!("{ops:?}") };
    w.notification_clicked(note.id).unwrap();
    assert_eq!(w.layout.stored_focus(), Some(a), "its pane, focused");
    assert_eq!(w.viewed_tab(), Some(super::super::bell::tests::tab_of(&w, a)));
}

#[test]
fn a_programs_own_never_displaces_an_agents_notification() {
    let (mut w, a, _b) = two_tabs();
    claude(&mut w, a, "✳ Fix the flaky test", true);
    out(&mut w, a, b"\x07");
    assert_eq!(notes(&w.notifications.take()).len(), 1);
    // The agent prints its own notification too: the needs-you stays.
    out(&mut w, a, b"\x1b]9;Waiting for your answer\x07");
    assert_eq!(w.notifications.take(), []);
    assert_eq!(w.notifications.showing().map(|n| n.kind).collect::<Vec<_>>(), [Kind::BellNeedsYou]);
    // Working again withdraws it, as ever.
    claude(&mut w, a, "⠋ Fix the flaky test", true);
    assert_eq!(withdrawn(&w.notifications.take()), 1);
}
