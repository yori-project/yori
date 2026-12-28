use crate::model::handover::Context;
mod operations;
mod ownership;
use crate::model::handover::protocol::{Answer, Key, Outcome, Request};
use crate::model::workspace::Workspace;
use crate::model::workspace::tests::{T, connected_one, listed_again};
use yori_client::Role;

fn open(workspace: &mut T, pane: crate::model::layout::PaneId) {
    Workspace::open_handover(workspace, pane).unwrap();
    let key =
        Key { window: workspace.layout.current(), generation: workspace.win().handover.as_ref().unwrap().generation };
    let effects = workspace.take_effects();
    assert!(effects.iter().any(|effect| matches!(effect,
        crate::model::workspace::Effect::Handover(call) if matches!(call.request, Request::Observe(_)))));
    workspace.on_handover(Answer { key, outcome: Outcome::Observed(Ok(())) });
}

fn source() -> (T, crate::model::layout::PaneId) {
    let (mut workspace, pane) = connected_one();
    let mut sessions = listed_again(workspace.local_sessions());
    sessions[0].shared = false;
    sessions[0].terminals[0].folder = Some("/work/sample".into());
    Workspace::on_sessions(&mut workspace, sessions);
    let machine = workspace.panes[&pane].machine.clone();
    workspace.on_session_privacy_known(&machine, true);
    workspace.take_effects();
    (workspace, pane)
}

#[test]
fn preparation_copy_and_cancel_never_start_or_type_into_a_terminal() {
    let (mut workspace, pane) = source();
    let terminal = workspace.panes[&pane].terminal.clone();
    open(&mut workspace, pane);
    workspace.win_mut().handover.as_mut().unwrap().insert("reviewed private task");
    assert!(workspace.handover_copy().unwrap().contains("reviewed private task"));
    // First close asks for confirmation when unsaved edits exist; second closes.
    workspace.close_handover();
    assert!(workspace.win().handover.is_some());
    assert!(workspace.win().handover.as_ref().unwrap().notice.as_deref().unwrap().contains("unsaved brief edits"));
    workspace.close_handover();
    assert_eq!(workspace.panes[&pane].terminal, terminal);
    assert!(workspace.win().handover.is_none());
    assert!(matches!(
        &workspace.take_effects()[..],
        [crate::model::workspace::Effect::Handover(call)] if matches!(call.request, Request::Forget)
    ));
}

#[test]
fn unsaved_handover_brief_holds_app_quit_until_confirmed() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    // Unedited template does not block quit.
    assert!(workspace.may_quit());
    workspace.win_mut().handover.as_mut().unwrap().insert("important unsaved brief");
    assert!(!workspace.may_quit());
    assert!(workspace.win().prompt.is_some());
    // Cancelling keeps the brief open and declines quit.
    workspace.answer(false);
    assert_eq!(workspace.take_quit(), Some(false));
    assert!(workspace.win().handover.is_some());
    // Confirming discards the brief and allows quit.
    assert!(!workspace.may_quit());
    workspace.answer(true);
    assert_eq!(workspace.take_quit(), Some(true));
    assert!(workspace.win().handover.is_none());
}

#[test]
fn changed_sharing_or_role_refuses_context_while_allowing_brief_copy() {
    for (shared, role) in [(true, Role::Owner), (false, Role::Editor), (false, Role::Viewer)] {
        let (mut workspace, pane) = source();
        open(&mut workspace, pane);
        workspace.win_mut().handover.as_mut().unwrap().insert("keep this draft");
        let before = workspace.handover_copy().unwrap();
        let mut sessions = listed_again(workspace.local_sessions());
        sessions[0].shared = shared;
        sessions[0].role = role;
        Workspace::on_sessions(&mut workspace, sessions);
        workspace.take_effects();
        assert!(workspace.include_handover(Context::Recent).is_err());
        assert_eq!(workspace.handover_copy().unwrap(), before);
        assert_eq!(workspace.win().handover.as_ref().unwrap().editor.text(), before);
        assert!(workspace.take_effects().is_empty());
    }
}

#[test]
fn changed_folder_is_not_silently_used_for_the_reviewed_source() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    let before = workspace.handover_copy().unwrap();
    let mut sessions = listed_again(workspace.local_sessions());
    sessions[0].terminals[0].folder = Some("/work/different".into());
    Workspace::on_sessions(&mut workspace, sessions);
    assert!(workspace.include_handover(Context::Recent).unwrap_err().contains("folder changed"));
    assert_eq!(workspace.handover_copy().unwrap(), before);
}

#[test]
fn late_clipboard_result_does_not_reach_a_reopened_draft() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    let target = workspace.win().handover.as_ref().unwrap().clipboard_target();
    workspace.win_mut().handover = None;
    open(&mut workspace, pane);
    workspace.handover_pasted(target, Ok("late secret".into()));
    workspace.handover_pasted(target, Err("late failure".into()));
    assert!(!workspace.handover_copy().unwrap().contains("late secret"));
    assert!(!workspace.win().handover.as_ref().unwrap().notice.as_deref().unwrap_or_default().contains("late failure"));
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn disconnected_unknown_privacy_and_missing_source_are_refused() {
    let (mut workspace, pane) = source();
    let machine = workspace.panes[&pane].machine.clone();
    workspace.on_session_privacy_known(&machine, false);
    assert!(workspace.open_handover(pane).unwrap_err().contains("confirmed"));
    workspace.on_session_privacy_known(&machine, true);
    open(&mut workspace, pane);
    workspace.panes.get_mut(&pane).unwrap().status = crate::model::pane::Status::Reconnecting;
    assert!(workspace.include_handover(Context::Recent).unwrap_err().contains("connected"));
    assert!(workspace.handover_copy().is_ok());
    workspace.panes.remove(&pane);
    assert!(workspace.include_handover(Context::Recent).unwrap_err().contains("no longer open"));
    assert!(workspace.handover_copy().is_ok());
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn exited_source_cannot_supply_more_context_even_before_pane_exit_event() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    let original = workspace.handover_copy().unwrap();
    let machine = workspace.panes[&pane].machine.clone();
    workspace.machines.get_mut(&machine).unwrap().sessions[0].terminals[0].state =
        yori_client::TerminalState::Exited { code: Some(0), ended_by: None };
    assert_eq!(workspace.panes[&pane].status, crate::model::pane::Status::Live);
    assert!(workspace.include_handover(Context::Recent).unwrap_err().contains("no longer running"));
    assert_eq!(workspace.win().handover.as_ref().unwrap().editor.text(), original);
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn recent_context_stays_on_the_original_terminal_after_focus_moves() {
    let (mut workspace, pane) = source();
    workspace.panes.get_mut(&pane).unwrap().screen.feed(b"source-only text");
    open(&mut workspace, pane);
    let other = crate::model::layout::PaneId(u64::MAX);
    assert!(workspace.layout.split(pane, crate::model::layout::Axis::Right, other));
    assert!(workspace.layout.focus(other));
    assert_ne!(workspace.layout.stored_focus(), Some(pane));
    workspace.include_handover(Context::Recent).unwrap();
    assert!(workspace.handover_copy().unwrap().contains("source-only text"));
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn git_context_uses_only_observed_source_facts_and_preserves_review_on_failure() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    let before = workspace.handover_copy().unwrap();
    assert!(workspace.include_handover(Context::Git).is_err());
    assert_eq!(workspace.handover_copy().unwrap(), before);
    let machine = workspace.panes[&pane].machine.clone();
    let folder = std::path::Path::new("/work/sample");
    workspace.git.want(&machine, folder, crate::model::git::Why::Shown, std::time::Instant::now());
    workspace.on_git_checked(&machine, Ok(true));
    let status = yori_client::git::Status {
        root: folder.into(),
        branch: Some("topic".into()),
        head: Some("recorded-head".into()),
        added: 7,
        removed: 2,
        cut: true,
        ..Default::default()
    };
    workspace.on_git_read(&machine, folder, Ok(yori_client::GitRead::Repository(status)));
    workspace.take_effects();
    workspace.include_handover(Context::Git).unwrap();
    let brief = workspace.handover_copy().unwrap();
    assert!(brief.starts_with(&before));
    assert!(brief.contains("Folder: /work/sample\nBranch: topic\nHEAD: recorded-head"));
    assert!(brief.contains("+7 -2 lines (partial Git read)"));
    assert!(workspace.take_effects().is_empty(), "inclusion must not run a new command");
}

#[test]
fn selection_is_explicit_and_missing_selection_does_not_substitute_recent_text() {
    let (mut workspace, pane) = source();
    workspace.panes.get_mut(&pane).unwrap().screen.feed(b"selected source text");
    open(&mut workspace, pane);
    let before = workspace.handover_copy().unwrap();
    assert!(workspace.include_handover(Context::Selection).is_err());
    assert_eq!(workspace.handover_copy().unwrap(), before);
    workspace.run(crate::model::commands::Command::SelectAll, &[]).unwrap();
    workspace.take_effects();
    workspace.include_handover(Context::Selection).unwrap();
    assert!(workspace.handover_copy().unwrap().contains("Selected terminal text\nselected source text"));
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn delayed_clipboard_result_is_bound_to_its_original_window() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    let original = workspace.layout.current();
    let target = workspace.win().handover.as_ref().unwrap().clipboard_target();
    let second = workspace.new_window().unwrap();
    workspace.enter(second);
    open(&mut workspace, pane);
    workspace.handover_pasted(target, Ok("original window only".into()));
    assert!(!workspace.handover_copy().unwrap().contains("original window only"));
    workspace.enter(original);
    assert!(workspace.handover_copy().unwrap().contains("original window only"));
    let before = workspace.handover_copy().unwrap();
    workspace.handover_pasted(target, Err("clipboard unavailable".into()));
    assert_eq!(workspace.handover_copy().unwrap(), before);
    assert_eq!(workspace.win().handover.as_ref().unwrap().notice.as_deref(), Some("clipboard unavailable"));
}

#[test]
fn draft_content_never_enters_automation_or_saved_state() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    workspace.win_mut().handover.as_mut().unwrap().insert("confidential-brief-marker");
    let saved = serde_json::to_string(&workspace.saved()).unwrap();
    let state = crate::model::state::state(&workspace, &Default::default()).to_string();
    assert!(!saved.contains("confidential-brief-marker"));
    assert!(!state.contains("confidential-brief-marker"));
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn a_source_retained_for_a_pending_close_is_not_an_open_source() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    let before = workspace.handover_copy().unwrap();
    workspace.close_pane(pane).unwrap();
    workspace.take_effects();
    assert!(workspace.panes.contains_key(&pane), "pending close retains the attached pane");
    assert!(workspace.layout.tab_of(pane).is_none());
    assert!(workspace.include_handover(Context::Recent).unwrap_err().contains("no longer open"));
    assert_eq!(workspace.handover_copy().unwrap(), before);
    assert_eq!(workspace.win().handover.as_ref().unwrap().editor.text(), before);
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn changed_snippet_and_unsaved_handover_brief_both_ask_before_quitting() {
    use crate::model::snippets::Start;
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    workspace.win_mut().handover.as_mut().unwrap().insert("important unsaved brief");
    let window = workspace.layout.current();
    Workspace::start_draft(&mut workspace, Start::Empty);
    workspace.change_draft(|d| d.type_text("unsaved snippet")).unwrap();
    assert!(!workspace.may_quit());
    // Confirming the snippet discard must still ask about the unsaved handover brief.
    workspace.answer(true);
    assert_eq!(workspace.take_quit(), None);
    assert!(workspace.view_of(window).and_then(|w| w.handover.as_ref()).is_some_and(|d| d.has_unsaved_text()));
    assert!(workspace.view_of(window).is_some_and(|w| w.prompt.is_some()));
    // Confirming the handover discard finally permits quitting.
    workspace.answer(true);
    assert_eq!(workspace.take_quit(), Some(true));
    assert!(workspace.view_of(window).and_then(|w| w.handover.as_ref()).is_none());
}

#[test]
fn busy_handover_blocks_quit_even_if_started_after_prompt_or_in_second_window() {
    use crate::model::handover::protocol::Phase;
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    workspace.win_mut().handover.as_mut().unwrap().insert("important unsaved brief");
    assert!(!workspace.may_quit());
    // An operation starting while the quit prompt is open must block quitting on Yes.
    workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Starting(pane);
    workspace.answer(true);
    assert_eq!(workspace.take_quit(), Some(false));
    assert!(workspace.win().handover.is_some());

    // A busy draft in a second window must block quit before prompting for an earlier window.
    workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Editing;
    let second = workspace.new_window().unwrap();
    workspace.enter(second);
    open(&mut workspace, pane);
    workspace.win_mut().handover.as_mut().unwrap().phase =
        Phase::Sending(crate::model::handover::protocol::Destination {
            pane,
            place: workspace.win().handover.as_ref().unwrap().source.place.clone(),
            terminal: workspace.win().handover.as_ref().unwrap().source.terminal.clone(),
        });
    assert!(!workspace.may_quit());
    assert_eq!(workspace.take_quit(), Some(false));
}

#[test]
fn closing_source_window_or_moving_last_tab_preserves_unsaved_handover_brief() {
    let (mut workspace, pane) = source();
    open(&mut workspace, pane);
    workspace.win_mut().handover.as_mut().unwrap().insert("important unsaved brief");
    let first = workspace.layout.current();
    let second = Workspace::new_window(&mut workspace).unwrap();
    // Moving the last tab out of `first` must not silently destroy `first` and its brief.
    let only_tab = workspace.layout.tabs_in(first)[0].id;
    workspace.move_tab_to(only_tab, second).unwrap();
    assert!(workspace.view_of(first).and_then(|w| w.handover.as_ref()).is_some());
    // Closing `first` must ask about the unsaved handover brief before closing.
    Workspace::close_window(&mut workspace, Some(first)).unwrap();
    let prompt_text = workspace.view_of(first).and_then(|w| w.prompt.as_ref()).map(|p| p.text.in_english());
    assert!(prompt_text.as_deref().is_some_and(|t| t.contains("unsaved handover brief")));
    // Cancelling keeps the window and its brief.
    workspace.enter(first);
    workspace.answer(false);
    assert!(workspace.view_of(first).and_then(|w| w.handover.as_ref()).is_some());
    // Confirming discards the brief and closes the window.
    Workspace::close_window(&mut workspace, Some(first)).unwrap();
    workspace.answer(true);
    assert!(workspace.view_of(first).is_none());
}
