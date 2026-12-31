use super::*;
use crate::model::share::ANSWER_AFTER;
use crate::model::workspace::tests::{T, dialed, with_machines};
use std::time::Duration;
use yori_client::setup::{Item, Problem, Reason};

/// Two machines of yours: this one, and `build`, reached. Their daemons have
/// told nothing yet.
pub(super) fn two_machines() -> (T, MachineId, MachineId) {
    let (mut w, build, _) = with_machines();
    w.quick_start_pending = false;
    let local = w.machines.local_id().clone();
    reach(&mut w, &build, true);
    w.take_effects();
    (w, local, build)
}

/// This machine, `build` having told there is nothing to set up on it.
pub(super) fn one_to_set_up() -> (T, MachineId) {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &build, Vec::new());
    (w, local)
}

fn reach(w: &mut Workspace, machine: &MachineId, connected: bool) {
    w.machines.get_mut(machine).unwrap().reach = if connected {
        Reach::NotAnswering
    } else {
        Reach::Offline { why: "off".into(), silent: true, last_seen: None }
    };
}

pub(super) fn step(id: &str, revision: u32, standing: Standing) -> Step {
    Step {
        id: id.into(),
        revision,
        title: format!("{id}'s own title"),
        line: "Its own line.".into(),
        asks: true,
        standing,
        items: vec![Item { id: "codex".into(), name: "Codex".into(), problems: Vec::new() }],
        untold: Vec::new(),
    }
}

pub(super) fn tells(w: &mut Workspace, machine: &MachineId, steps: Vec<Step>) {
    tells_at(w, machine, steps, Instant::now());
}

fn tells_at(w: &mut Workspace, machine: &MachineId, steps: Vec<Step>, now: Instant) {
    w.on_setup(SetupNotice::Told { machine: machine.clone(), told: Told::Steps(steps.into()) }, now);
}

pub(super) fn needs(id: &str) -> Vec<Step> {
    vec![step(id, 1, Standing::NeedsSetup)]
}

/// What was asked of the machines' daemons since last looked, as
/// `machine: answer`.
pub(super) fn asked(w: &mut Workspace) -> Vec<(MachineId, Vec<Answer>)> {
    let of = |effect| match effect {
        Effect::Setup(SetupEffect::Answer { machine, answers }) => {
            Some((machine, answers.into_iter().map(|answer| answer.answer).collect()))
        }
        _ => None,
    };
    w.take_effects().into_iter().filter_map(of).collect()
}

pub(super) fn states(w: &Workspace) -> Vec<RowState> {
    w.setup_rows().into_iter().map(|row| row.state).collect()
}

const TICKED: RowState = RowState::Choose { ticked: true };
const UNTICKED: RowState = RowState::Choose { ticked: false };

#[test]
fn it_opens_by_itself_once_for_a_step_and_not_for_a_machine_that_comes_later() {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &local, needs("agents"));
    assert!(w.win().setup.is_some());
    assert!(w.layout_changed, "that it was shown is kept");
    w.close_setup();
    assert!(asked(&mut w).is_empty(), "closing it answers nothing");
    tells(&mut w, &build, needs("agents"));
    assert!(w.win().setup.is_none(), "a machine that comes later is only marked");
    assert!(w.is_marked_for_setup(&build) && w.is_marked_for_setup(&local));

    tells(&mut w, &local, needs("a-later-feature"));
    assert!(!w.win().setup.as_ref().unwrap().first, "and a new step opens it again");
}

#[test]
fn it_never_opens_over_what_a_person_does_but_on_a_first_launch() {
    let (mut w, local) = one_to_set_up();
    w.machine_settings.setup.acted = true;
    tells(&mut w, &local, needs("agents"));
    assert!(w.win().setup.is_none() && w.is_marked_for_setup(&local));
    assert!(w.machine_settings.setup.shown.is_empty(), "so the next start opens it");

    w.quick_start_pending = true;
    tells(&mut w, &local, needs("agents"));
    assert!(w.win().setup.is_some());
}

#[test]
fn a_machine_that_comes_back_never_opens_it_over_the_guide_of_a_first_launch() {
    let (mut w, local, build) = two_machines();
    w.quick_start_pending = true;
    w.machine_settings.setup.acted = true;
    tells(&mut w, &local, Vec::new());
    tells(&mut w, &build, needs("agents"));
    assert!(w.win().setup.is_none() && w.is_marked_for_setup(&build));
}

#[test]
fn without_this_machine_it_opens_for_the_first_one_paired_and_for_none_that_comes_back() {
    let (mut w, _, build) = two_machines();
    w.on_connected_mode(true);
    w.machine_settings.setup.acted = true;
    tells(&mut w, &build, needs("agents"));
    assert!(w.win().setup.is_none() && w.is_marked_for_setup(&build), "it was paired before");

    w.on_machines(Vec::new());
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner)]);
    reach(&mut w, &build, true);
    tells(&mut w, &build, needs("agents"));
    assert!(w.win().setup.is_some(), "the person waits for the one they have just paired");
}

#[test]
fn nothing_to_set_up_shows_nothing() {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &local, Vec::new());
    let quiet = Step { asks: false, ..step("only-offered", 1, Standing::NotNow) };
    tells(&mut w, &build, vec![quiet, step("agents", 1, Standing::SetUp { more: false })]);
    assert!(w.win().setup.is_none() && !w.is_marked_for_setup(&build));
    assert!(w.open_setup().is_err());
}

#[test]
fn set_up_answers_for_the_ticked_not_now_for_those_taken_out_and_nothing_for_the_rest() {
    let (mut w, local, build) = two_machines();
    reach(&mut w, &build, false);
    tells(&mut w, &build, needs("agents"));
    assert!(w.win().setup.is_none(), "nobody is there to be set up");
    tells(&mut w, &local, needs("agents"));
    assert_eq!(states(&w)[0], TICKED);
    assert!(matches!(&states(&w)[1], RowState::Unavailable(why) if why.in_english().starts_with("Offline")));
    w.tick_setup(&build);

    // It comes back while the screen is open: it can be ticked, but isn't.
    reach(&mut w, &build, true);
    assert_eq!(states(&w), [TICKED, UNTICKED]);
    w.begin_setup();
    assert_eq!(asked(&mut w), [(local.clone(), vec![Answer::SetUp])]);
    assert!(w.is_marked_for_setup(&build), "it was never asked about");

    w.close_setup();
    w.open_setup().unwrap();
    w.tick_setup(&build);
    w.begin_setup();
    assert!(asked(&mut w).contains(&(build, vec![Answer::NotNow])), "taken out by hand");
}

#[test]
fn not_now_leaves_a_machine_that_wasnt_there_marked() {
    let (mut w, local, build) = two_machines();
    reach(&mut w, &build, false);
    tells(&mut w, &build, needs("agents"));
    tells(&mut w, &local, needs("agents"));
    reach(&mut w, &build, true);
    w.decline_setup();
    assert_eq!(asked(&mut w), [(local, vec![Answer::NotNow])]);
    assert!(w.win().setup.is_none());
}

#[test]
fn every_step_of_a_machine_goes_in_one_answer() {
    let (mut w, local) = one_to_set_up();
    let steps = [needs("agents"), needs("another")].concat();
    tells(&mut w, &local, steps);
    w.begin_setup();
    assert_eq!(asked(&mut w), [(local, vec![Answer::SetUp, Answer::SetUp])]);
}

#[test]
fn a_row_follows_its_daemon_from_sent_to_done_or_failed_and_retried() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    assert_eq!(w.setup_phase(), Phase::Choosing);
    w.begin_setup();
    assert_eq!((states(&w), w.setup_phase()), (vec![RowState::Working], Phase::Working), "before it has told");
    tells(&mut w, &local, needs("agents"));
    assert_eq!(states(&w), [RowState::Working], "an older word of it changes nothing");
    tells(&mut w, &local, vec![step("agents", 1, Standing::Working)]);
    assert_eq!(states(&w), [RowState::Working]);

    let mut failed = step("agents", 1, Standing::Failed);
    let problem = |file: &str, reason| Problem { part: "tools".into(), file: file.into(), reason };
    failed.items[0].problems =
        vec![problem("/a", Reason::HasComments), problem("/home/kai/.agent.toml", Reason::Unreadable)];
    tells(&mut w, &local, vec![failed]);
    let [RowState::Failed(why)] = &states(&w)[..] else { panic!("{:?}", states(&w)) };
    assert_eq!(why.in_english(), "/home/kai/.agent.toml can't be read, or is damaged");
    assert_eq!(w.setup_phase(), Phase::Finished);
    asked(&mut w);
    w.retry_setup(&local);
    assert_eq!(asked(&mut w), [(local.clone(), vec![Answer::Retry])]);
    tells(&mut w, &local, vec![step("agents", 1, Standing::SetUp { more: false })]);
    assert_eq!((states(&w), w.setup_phase()), (vec![RowState::Done], Phase::Finished));
}

#[test]
fn what_a_daemon_refuses_is_said_on_its_row() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.begin_setup();
    let why = Said::from(setup::step_changed());
    w.on_setup(SetupNotice::Refused { machine: local, why: why.clone() }, Instant::now());
    assert_eq!(states(&w), [RowState::Failed(why)]);
}

#[test]
fn a_machine_that_took_the_answer_before_it_was_cut_off_is_not_said_to_have_failed() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.begin_setup();
    let cut_off = || SetupNotice::Refused { machine: local.clone(), why: "went away".into() };
    w.on_setup(cut_off(), Instant::now());
    tells(&mut w, &local, needs("agents"));
    assert_eq!(states(&w), [RowState::Failed("went away".into())], "it never got it");
    tells(&mut w, &local, vec![step("agents", 1, Standing::Working)]);
    assert_eq!(states(&w), [RowState::Working]);

    w.on_setup(cut_off(), Instant::now());
    tells(&mut w, &local, vec![step("agents", 1, Standing::SetUp { more: false })]);
    assert_eq!((states(&w), w.setup_phase()), (vec![RowState::Done], Phase::Finished));
}

#[test]
fn a_step_at_two_revisions_is_two_things_to_agree_to() {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &local, needs("agents"));
    w.close_setup();
    tells(&mut w, &build, vec![step("agents", 2, Standing::NeedsSetup)]);
    let screen = w.win().setup.clone().unwrap();
    assert_eq!(screen.steps.len(), 1, "it opened for the newer alone");
    assert_eq!(w.setup_rows().len(), 1);
    let known = step_said(&step("agents", 1, Standing::NeedsSetup)).0.in_english();
    assert_eq!(known, "Connect your agents");
    let newer = step_said(&step("agents", 2, Standing::NeedsSetup)).0.in_english();
    assert_eq!(newer, "agents's own title", "never this release's words for what it doesn't know");
}

#[test]
fn an_older_machine_is_listed_only_beside_one_that_needs_setup() {
    let (mut w, local, build) = two_machines();
    w.on_setup(SetupNotice::Told { machine: build.clone(), told: Told::Older }, Instant::now());
    assert!(w.win().setup.is_none() && !w.is_marked_for_setup(&build));
    tells(&mut w, &local, needs("agents"));
    assert!(matches!(&states(&w)[1], RowState::Unavailable(why) if why.in_english().starts_with("Update Yori")));
    w.begin_setup();
    assert_eq!(asked(&mut w).len(), 1);
}

#[test]
fn a_machine_that_hasnt_told_yet_is_never_said_to_be_older() {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &local, needs("agents"));
    let detail = w.setup_rows()[1].detail.as_ref().unwrap().in_english();
    assert_eq!(detail, "Checking what it needs…");
    w.tick_setup(&build);
    w.begin_setup();
    assert_eq!(asked(&mut w), [(local, vec![Answer::SetUp])]);
    tells(&mut w, &build, needs("agents"));
    assert!(w.is_marked_for_setup(&build));
}

#[test]
fn a_machine_that_comes_back_with_nothing_to_set_up_isnt_listed() {
    let (mut w, local, build) = two_machines();
    reach(&mut w, &build, false);
    tells(&mut w, &local, needs("agents"));
    assert_eq!(w.setup_rows().len(), 2);
    reach(&mut w, &build, true);
    tells(&mut w, &build, Vec::new());
    assert_eq!(states(&w), [TICKED]);
}

#[test]
fn an_item_set_up_by_itself_is_said_once() {
    let (mut w, local) = one_to_set_up();
    let mut told = step("agents", 1, Standing::SetUp { more: false });
    told.untold = vec!["codex".into()];
    tells(&mut w, &local, vec![told]);
    assert!(w.win().message.as_ref().unwrap().in_english().starts_with("Set up Codex on "));
    assert_eq!(asked(&mut w), [(local, vec![Answer::Told(vec!["codex".into()])])]);
}

#[test]
fn a_screen_that_opened_by_itself_takes_no_answer_at_once() {
    let (mut w, local) = one_to_set_up();
    let now = Instant::now();
    tells_at(&mut w, &local, needs("agents"), now);
    let screen = w.win().setup.clone().unwrap();
    assert!(!screen.answerable(now + ANSWER_AFTER - Duration::from_millis(1)));
    assert!(screen.answerable(now + ANSWER_AFTER));
    w.close_setup();
    w.open_setup_of(&local);
    assert!(w.win().setup.as_ref().unwrap().answerable(now), "one the person opened does");
}

#[test]
fn a_step_it_isnt_about_doesnt_keep_a_row_working() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.close_setup();
    tells(&mut w, &local, [needs("agents"), needs("a-later-feature")].concat());
    w.begin_setup();
    let done = step("a-later-feature", 1, Standing::SetUp { more: false });
    tells(&mut w, &local, [needs("agents"), vec![done]].concat());
    assert_eq!(states(&w), [RowState::Done]);
}

#[test]
fn trying_again_sends_what_was_refused_again() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.begin_setup();
    asked(&mut w);
    let why = Said::from("not connected");
    w.on_setup(SetupNotice::Refused { machine: local.clone(), why }, Instant::now());
    w.retry_setup(&local);
    assert_eq!(asked(&mut w), [(local, vec![Answer::SetUp])]);
    assert_eq!(states(&w), [RowState::Working]);
}

#[test]
fn a_step_that_changed_is_asked_about_anew() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.begin_setup();
    asked(&mut w);
    tells(&mut w, &local, vec![step("agents", 2, Standing::NeedsSetup)]);
    assert_eq!(states(&w), [RowState::Failed(setup::step_changed().into())]);
    w.retry_setup(&local);
    assert!(asked(&mut w).is_empty(), "nobody agreed to the new words yet");
    assert_eq!(w.win().setup.as_ref().unwrap().steps, [StepId { step: "agents".into(), revision: 2 }]);
    assert_eq!(states(&w), [TICKED]);
}

#[test]
fn a_machine_is_never_said_to_be_set_up_when_it_isnt() {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &build, needs("agents"));
    w.close_setup();
    tells(&mut w, &local, needs("agents"));
    w.open_setup().unwrap();
    reach(&mut w, &build, false);
    w.begin_setup();
    assert_eq!(asked(&mut w).len(), 1);
    reach(&mut w, &build, true);
    assert_eq!(states(&w)[1], RowState::Declined, "it was gone when the answers were sent");
    assert!(w.setup_rows()[1].detail.as_ref().unwrap().in_english().ends_with(" needs setup"));

    tells(&mut w, &local, vec![step("agents", 1, Standing::NotNow)]);
    assert_eq!(states(&w)[0], RowState::Declined, "another device answered after this one");
}

#[test]
fn a_machine_set_up_from_another_device_says_so() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    tells(&mut w, &local, vec![step("agents", 1, Standing::Working)]);
    assert_eq!((states(&w), w.setup_phase()), (vec![RowState::Working], Phase::Working));
    tells(&mut w, &local, vec![step("agents", 1, Standing::SetUp { more: false })]);
    assert_eq!((states(&w), w.setup_phase()), (vec![RowState::Done], Phase::Finished));
}

#[test]
fn with_nothing_ticked_set_up_answers_nothing() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.tick_setup(&local);
    w.begin_setup();
    assert!(asked(&mut w).is_empty());
    assert_eq!(w.setup_phase(), Phase::Choosing);
}
