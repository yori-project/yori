use super::tests::{asked, needs, one_to_set_up, states, step, tells, two_machines};
use super::*;

#[test]
fn see_changes_asks_every_ticked_machine_about_its_own_steps() {
    let (mut w, local, build) = two_machines();
    tells(&mut w, &local, needs("agents"));
    tells(&mut w, &build, needs("another"));
    w.close_setup();
    w.open_setup().unwrap();
    w.take_effects();
    w.turn_setup_changes();
    let plans: Vec<_> = w
        .take_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Setup(SetupEffect::Plan { machine, steps }) => Some((machine, steps)),
            _ => None,
        })
        .collect();
    assert_eq!(plans, [(local, vec!["agents".to_string()]), (build, vec!["another".to_string()])]);
}

#[test]
fn it_is_followed_in_its_own_window_while_another_is_in_front() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    w.begin_setup();
    let window = w.layout.current();
    let second = w.new_window().unwrap();
    w.enter(second);
    assert!(w.setup_spins());
    tells(&mut w, &local, needs("a-later-feature"));
    assert!(w.win().setup.is_none(), "one screen for the app");
    w.enter(window);
    tells(&mut w, &local, needs("agents"));
    w.enter(second);
    tells(&mut w, &local, vec![step("agents", 1, Standing::SetUp { more: false })]);
    assert!(!w.setup_spins());
    w.enter(window);
    assert_eq!(states(&w), [RowState::Done]);

    w.enter(second);
    tells(&mut w, &local, needs("agents"));
    w.open_setup().unwrap();
    assert_eq!(w.windows().filter(|(_, view)| view.setup.is_some()).count(), 1, "opened here, closed there");
}

#[test]
fn auto_added_agent_notice_can_be_undone_and_sends_undo_answer() {
    let (mut w, local) = one_to_set_up();
    let mut step = step("agents", 1, Standing::SetUp { more: false });
    step.untold = vec!["codex".into()];
    tells(&mut w, &local, vec![step]);
    assert!(w.shows_setup_undo(), "footer notice should offer Undo");
    w.take_effects();

    w.undo_added_setup();
    assert!(!w.shows_setup_undo());
    let answers = asked(&mut w);
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].1[0], Answer::Undo(vec!["codex".into()]));
}

#[test]
fn settings_step_actions_send_answers_or_open_changes() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, vec![step("agents", 2, Standing::SetUp { more: true })]);
    w.take_effects();

    w.setup_step_action(&local, "agents", crate::model::setup::StepAction::Remove);
    assert_eq!(asked(&mut w)[0].1[0], Answer::Remove);

    w.setup_step_action(&local, "agents", crate::model::setup::StepAction::SeeChanges);
    assert!(w.win().setup.as_ref().and_then(|s| s.changes.as_ref()).is_some());
}

#[test]
fn keyboard_focus_works_only_when_person_opened_setup() {
    let (mut w, local) = one_to_set_up();
    tells(&mut w, &local, needs("agents"));
    // Opened by itself: focus/toggle ignored so stray keys can't change anything.
    w.move_setup_focus(1);
    assert_eq!(w.win().setup.as_ref().unwrap().focused_row, None);

    w.close_setup();
    w.open_setup().unwrap();
    w.move_setup_focus(1);
    assert_eq!(w.win().setup.as_ref().unwrap().focused_row, Some(0));
    w.toggle_focused_setup();
    assert_eq!(states(&w), [RowState::Choose { ticked: false }]);
}
