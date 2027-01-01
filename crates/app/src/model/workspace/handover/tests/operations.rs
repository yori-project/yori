use super::*;
use crate::model::handover::protocol::{Call, Destination, Failure, Phase};
use crate::model::machines::Place;
use crate::model::workspace::Effect;

fn answer(workspace: &mut T, outcome: Outcome) {
    let key =
        Key { window: workspace.layout.current(), generation: workspace.win().handover.as_ref().unwrap().generation };
    workspace.on_handover(Answer { key, outcome });
}

pub(super) fn ready() -> (T, crate::model::layout::PaneId) {
    let (mut workspace, pane) = source();
    let entry = workspace.catalog.agents().next().unwrap();
    let installed = crate::model::catalog::Installed {
        shell: Some("/bin/sh".into()),
        paths: [(entry.detect.clone().unwrap(), "/opt/fixtures/agent".into())].into(),
    };
    let machine = workspace.panes[&pane].machine.clone();
    workspace.on_looked(&machine, Ok(installed));
    open(&mut workspace, pane);
    workspace.choose_handover_agent().unwrap();
    (workspace, pane)
}

pub(super) fn destination(workspace: &T, pane: crate::model::layout::PaneId) -> Destination {
    let shown = &workspace.panes[&pane];
    Destination {
        pane,
        place: Place::new(shown.machine.clone(), shown.session.clone().unwrap()),
        terminal: shown.terminal.clone().unwrap(),
    }
}

#[test]
fn context_and_start_require_the_daemons_source_observation() {
    let (mut workspace, pane) = source();
    Workspace::open_handover(&mut workspace, pane).unwrap();
    workspace.take_effects();
    assert!(workspace.include_handover(Context::Recent).is_err());
    assert!(workspace.start_handover().is_err());
    answer(&mut workspace, Outcome::Observed(Err(Failure::Refused("Unsupported".into()))));
    assert!(workspace.include_handover(Context::Recent).is_err());
    assert!(workspace.start_handover().is_err());
    assert!(workspace.handover_copy().is_ok(), "user brief remains copyable even when source check fails");
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn launch_is_explicit_single_dispatch_and_never_contains_the_brief() {
    let (mut workspace, source) = ready();
    workspace.win_mut().handover.as_mut().unwrap().insert("private-brief-marker");
    workspace.start_handover().unwrap();
    assert!(workspace.start_handover().is_err());
    let effects = workspace.take_effects();
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect,
        Effect::Handover(call) if matches!(call.request, Request::Start { .. })))
            .count(),
        1
    );
    assert!(!format!("{effects:?}").contains("private-brief-marker"));
    assert!(!effects.iter().any(|effect| matches!(effect, Effect::Start { .. } | Effect::Input { .. })));
    assert!(workspace.panes.contains_key(&source));
    workspace.close_handover();
    assert!(workspace.win().handover.is_some());
}

#[test]
fn uncertain_start_does_not_create_a_retry_and_keeps_source_and_review() {
    let (mut workspace, source) = ready();
    let reviewed = workspace.handover_copy().unwrap();
    workspace.start_handover().unwrap();
    let Phase::Starting(target) = workspace.win().handover.as_ref().unwrap().phase else {
        panic!("no pending destination")
    };
    workspace.take_effects();
    answer(&mut workspace, Outcome::Started(Err(Failure::Uncertain)));
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Uncertain);
    assert_eq!(workspace.handover_copy().unwrap(), reviewed);
    assert_eq!(workspace.win().handover.as_ref().unwrap().editor.text(), reviewed);
    assert!(workspace.panes.contains_key(&source));
    assert!(!workspace.panes.contains_key(&target), "an unknown launch is not a failed terminal");
    assert!(workspace.win().handover.as_ref().unwrap().notice.as_ref().unwrap().contains("may have started"));
    assert!(workspace.start_handover().is_err());
    assert!(workspace.inspect_handover().is_err());
    assert!(!workspace.take_effects().iter().any(|effect| matches!(effect, Effect::Handover(_))));
}

#[test]
fn connection_invalidation_during_start_withdraws_only_the_placeholder() {
    let (mut workspace, source) = ready();
    workspace.start_handover().unwrap();
    let Phase::Starting(target) = workspace.win().handover.as_ref().unwrap().phase else {
        panic!("no pending destination")
    };
    workspace.take_effects();
    answer(&mut workspace, Outcome::Invalidated);
    assert!(!workspace.panes.contains_key(&target));
    assert!(workspace.panes.contains_key(&source));
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Uncertain);
    assert!(!workspace.take_effects().iter().any(|effect| matches!(
        effect,
        Effect::Start { .. } | Effect::EndChecked { .. } | Effect::Input { .. } | Effect::Handover(_)
    )));
}

#[test]
fn paste_success_or_uncertainty_cannot_retry_and_never_submits() {
    for outcome in [Ok(12), Err(Failure::Uncertain)] {
        let (mut workspace, source) = ready();
        let target = destination(&workspace, source);
        let draft = workspace.win_mut().handover.as_mut().unwrap();
        draft.phase = Phase::Destination(target);
        draft.editor.select_all();
        draft.insert("reviewed-brief");
        workspace.paste_handover().unwrap();
        assert!(workspace.paste_handover().is_err());
        let effects = workspace.take_effects();
        assert_eq!(effects.len(), 1);
        let Effect::Handover(call) = &effects[0] else { panic!("not a checked operation") };
        let Request::Paste(brief) = &call.request else { panic!("not an explicit paste") };
        assert_eq!(brief.0, "reviewed-brief");
        assert!(!format!("{effects:?}").contains("reviewed-brief"));
        answer(&mut workspace, Outcome::Pasted(outcome));
        assert!(workspace.paste_handover().is_err());
        assert!(workspace.take_effects().is_empty());
    }
}

#[test]
fn reinspection_preserves_edits_and_invalidates_late_answers() {
    let (mut workspace, _) = ready();
    workspace.win_mut().handover.as_mut().unwrap().insert("preserved edits");
    let before = workspace.handover_copy().unwrap();
    let stale =
        Key { window: workspace.layout.current(), generation: workspace.win().handover.as_ref().unwrap().generation };
    answer(&mut workspace, Outcome::Invalidated);
    workspace.inspect_handover().unwrap();
    workspace.on_handover(Answer { key: stale, outcome: Outcome::Observed(Ok(())) });
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Inspecting);
    assert_eq!(workspace.win().handover.as_ref().unwrap().editor.text(), before);
    answer(&mut workspace, Outcome::Observed(Ok(())));
    assert_eq!(workspace.handover_copy().unwrap(), before);
}

#[test]
fn definitive_paste_refusal_allows_only_another_explicit_action() {
    let (mut workspace, source) = ready();
    let target = destination(&workspace, source);
    workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Destination(target.clone());
    workspace.paste_handover().unwrap();
    workspace.take_effects();
    workspace.close_handover();
    assert!(workspace.win().handover.is_some());
    answer(&mut workspace, Outcome::Pasted(Err(Failure::Refused("InputUnavailable".into()))));
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Destination(target));
    assert!(workspace.take_effects().is_empty());
    workspace.paste_handover().unwrap();
    assert_eq!(workspace.take_effects().len(), 1);
}

#[test]
fn missing_destination_is_not_replaced_by_the_focused_pane() {
    let (mut workspace, source) = ready();
    let mut target = destination(&workspace, source);
    target.pane = crate::model::layout::PaneId(u64::MAX);
    workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Destination(target);
    assert_eq!(workspace.layout.stored_focus(), Some(source));
    assert!(workspace.paste_handover().unwrap_err().contains("destination"));
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn dispatch_receipt_stays_bound_to_its_original_window() {
    let (mut workspace, source) = ready();
    let original = workspace.layout.current();
    workspace.start_handover().unwrap();
    let draft = workspace.win().handover.as_ref().unwrap();
    let key = Key { window: original, generation: draft.generation };
    let Phase::Starting(target) = draft.phase else { panic!("no pending destination") };
    workspace.take_effects();
    let other = workspace.new_window().unwrap();
    workspace.enter(other);
    workspace.on_handover(Answer {
        key,
        outcome: Outcome::Started(Ok(yori_client::Started {
            session: yori_client::SessionId::new("new-private-session"),
            terminal: yori_client::TerminalId::new("new-agent-terminal"),
        })),
    });
    assert_eq!(workspace.layout.current(), other);
    assert!(workspace.win().handover.is_none());
    workspace.enter(original);
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Destination(destination(&workspace, target)));
    assert_eq!(workspace.panes[&target].terminal.as_ref().unwrap().as_str(), "new-agent-terminal");
    assert!(workspace.panes.contains_key(&source));
    assert!(workspace.take_effects().iter().any(|effect| matches!(effect,
        Effect::Attach { pane, terminal, .. } if *pane == target && terminal.as_str() == "new-agent-terminal")));
}

#[test]
fn rebound_destination_cannot_confirm_a_different_visible_prompt() {
    for replace_session in [false, true] {
        let (mut workspace, source) = ready();
        let target = destination(&workspace, source);
        workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Destination(target);
        let pane = workspace.panes.get_mut(&source).unwrap();
        if replace_session {
            pane.session = Some(yori_client::SessionId::new("replacement-session"));
        } else {
            pane.terminal = Some(yori_client::TerminalId::new("replacement-terminal"));
        }
        assert_eq!(pane.status, crate::model::pane::Status::Live);
        assert!(workspace.show_handover_destination().unwrap_err().contains("exact destination"));
        assert!(workspace.win().handover.as_ref().unwrap().shown);
        assert!(workspace.paste_handover().unwrap_err().contains("exact destination"));
        assert!(workspace.take_effects().is_empty());
    }
}

#[test]
fn unchanged_destination_can_be_shown_then_explicitly_pasted() {
    let (mut workspace, source) = ready();
    let target = destination(&workspace, source);
    workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Destination(target.clone());
    workspace.show_handover_destination().unwrap();
    assert!(!workspace.win().handover.as_ref().unwrap().shown);
    workspace.win_mut().handover.as_mut().unwrap().shown = true;
    workspace.paste_handover().unwrap();
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Sending(target));
    assert!(matches!(&workspace.take_effects()[..], [Effect::Handover(Call { request: Request::Paste(_), .. })]));
}

#[test]
fn confirmed_destination_survives_rebuild_old_listing_and_eventual_listing() {
    let (mut workspace, source) = ready();
    let old_listing = listed_again(workspace.local_sessions());
    workspace.start_handover().unwrap();
    let Phase::Starting(target) = workspace.win().handover.as_ref().unwrap().phase else {
        panic!("no provisional destination")
    };
    let tab = workspace.layout.active().unwrap().id;
    workspace.take_effects();
    let started = yori_client::Started {
        session: yori_client::SessionId::new("confirmed-session"),
        terminal: yori_client::TerminalId::new("confirmed-terminal"),
    };
    answer(&mut workspace, Outcome::Started(Ok(started.clone())));
    let exact = destination(&workspace, target);
    workspace.take_effects();
    for _ in 0..2 {
        workspace.rebuild();
        assert!(workspace.panes.contains_key(&target), "confirmed destination lost on rebuild");
        assert_eq!(workspace.layout.active().unwrap().id, tab);
        assert_eq!(destination(&workspace, target), exact);
        assert!(
            !workspace.take_effects().iter().any(|effect| matches!(effect, Effect::Detach { pane } if *pane == target))
        );
    }
    Workspace::on_sessions(&mut workspace, old_listing.clone());
    assert!(workspace.panes.contains_key(&target), "older listing cannot erase a confirmed start");
    assert_eq!(destination(&workspace, target), exact);
    let mut child = crate::model::workspace::tests::terminal("confirmed-session", yori_client::TerminalState::Running);
    child.shared = false;
    child.terminals[0].id = started.terminal;
    child.terminals[0].folder = Some("/work/sample".into());
    let mut eventual = old_listing;
    eventual.push(child);
    Workspace::on_sessions(&mut workspace, eventual);
    workspace.rebuild();
    assert_eq!(destination(&workspace, target), exact);
    assert_eq!(workspace.layout.active().unwrap().id, tab);
    assert!(workspace.panes.contains_key(&source));
    assert_eq!(workspace.win().handover.as_ref().unwrap().phase, Phase::Destination(exact));
    assert!(!workspace.take_effects().iter().any(|effect| matches!(effect,
        Effect::Detach { pane } if *pane == target)));
    workspace.panes.get_mut(&target).unwrap().status = crate::model::pane::Status::Live;
    workspace.show_handover_destination().unwrap();
    workspace.win_mut().handover.as_mut().unwrap().shown = true;
    workspace.paste_handover().unwrap();
    assert!(matches!(&workspace.take_effects()[..], [Effect::Handover(Call { request: Request::Paste(_), .. })]));
}

#[test]
fn closing_confirmed_destination_keeps_it_closed_and_refuses_delivery() {
    let (mut workspace, source) = ready();
    workspace.start_handover().unwrap();
    let Phase::Starting(target) = workspace.win().handover.as_ref().unwrap().phase else {
        panic!("no provisional destination")
    };
    answer(
        &mut workspace,
        Outcome::Started(Ok(yori_client::Started {
            session: yori_client::SessionId::new("confirmed-session"),
            terminal: yori_client::TerminalId::new("confirmed-terminal"),
        })),
    );
    workspace.take_effects();
    workspace.panes.get_mut(&target).unwrap().status = crate::model::pane::Status::Live;
    workspace.close_pane(target).unwrap();
    let effects = workspace.take_effects();
    let ending = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::EndChecked { ending, .. } => Some(*ending),
            _ => None,
        })
        .expect("normal close is a separate explicit checked end");
    workspace.rebuild();
    assert!(workspace.panes.contains_key(&target), "the closing pane remains until its end is answered");
    assert!(workspace.layout.tab_of(target).is_none());
    assert!(workspace.show_handover_destination().is_err());
    assert!(workspace.paste_handover().is_err());
    assert!(!workspace.take_effects().iter().any(|effect| matches!(effect, Effect::Handover(_))));
    workspace.on_end_checked(ending, crate::model::workspace::EndOutcome::Ended);
    workspace.rebuild();
    assert!(!workspace.panes.contains_key(&target));
    assert!(workspace.panes.contains_key(&source));
    assert_eq!(workspace.layout.tabs().len(), 1);
}
