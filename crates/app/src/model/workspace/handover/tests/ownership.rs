use super::operations::{destination, ready};
use super::*;
use crate::model::handover::ownership::{ClipboardTarget, Operation, ReviewId};
use crate::model::handover::protocol::{Failure, Phase};
use crate::model::layout::{PaneId, WindowId};
use crate::model::workspace::Effect;

fn review(workspace: &T) -> ReviewId {
    workspace.win().handover.as_ref().unwrap().review_id()
}

fn key(workspace: &T) -> Key {
    Key { window: workspace.layout.current(), generation: workspace.win().handover.as_ref().unwrap().generation }
}

fn second_source(workspace: &mut T) -> (WindowId, PaneId) {
    let window = workspace.new_window().unwrap();
    let pane = workspace.layout.stored_focus().unwrap();
    workspace.take_effects();
    workspace.on_started(
        pane,
        Ok(yori_client::Started {
            session: yori_client::SessionId::new("other-session"),
            terminal: yori_client::TerminalId::new("other-session"),
        }),
    );
    let mut sessions = listed_again(workspace.local_sessions());
    let mut other = crate::model::workspace::tests::terminal("other-session", yori_client::TerminalState::Running);
    other.shared = false;
    other.terminals[0].folder = Some("/work/other".into());
    sessions.push(other);
    Workspace::on_sessions(workspace, sessions);
    workspace.take_effects();
    workspace.panes.get_mut(&pane).unwrap().status = crate::model::pane::Status::Live;
    open(workspace, pane);
    (window, pane)
}

#[derive(Debug, PartialEq, Eq)]
struct Foreground {
    window: WindowId,
    focus: Vec<(WindowId, bool)>,
    recent: Vec<WindowId>,
    pane: Option<PaneId>,
}

impl Foreground {
    fn capture(workspace: &T) -> Self {
        Self {
            window: workspace.layout.current(),
            focus: workspace.windows().map(|(window, view)| (window, view.window_focused)).collect(),
            recent: workspace.layout.recent().to_vec(),
            pane: workspace.layout.stored_focus(),
        }
    }

    fn assert_unchanged(&self, workspace: &mut T) {
        assert_eq!(&Self::capture(workspace), self);
        assert_eq!(workspace.layout.take_wanted(), None);
        assert_eq!(workspace.take_raise(), None);
    }
}

#[test]
fn reinspection_preserves_review_identity_source_and_edits_but_not_request_freshness() {
    let (mut workspace, _) = ready();
    let identity = review(&workspace);
    let old_key = key(&workspace);
    let draft = workspace.win_mut().handover.as_mut().unwrap();
    draft.insert("preserved 日本");
    let source = draft.source.clone();
    let text = draft.editor.text();
    let clipboard = draft.clipboard_target();
    workspace.inspect_handover().unwrap();
    assert_eq!(review(&workspace), identity);
    assert_ne!(key(&workspace), old_key);
    workspace.handover_pasted(clipboard, Ok("stale clipboard".into()));
    workspace.on_handover(Answer { key: old_key, outcome: Outcome::Observed(Ok(())) });
    let draft = workspace.win().handover.as_ref().unwrap();
    assert_eq!(draft.phase, Phase::Inspecting);
    assert_eq!(draft.source, source);
    assert_eq!(draft.editor.text(), text);
    let fresh_key = key(&workspace);
    workspace.on_handover(Answer { key: fresh_key, outcome: Outcome::Observed(Ok(())) });
    assert_eq!(workspace.handover_copy().unwrap(), text);

    // In-flight clipboard paste arriving while IME composition is active must be dropped.
    let active_clipboard = workspace.win().handover.as_ref().unwrap().clipboard_target();
    workspace.win_mut().handover.as_mut().unwrap().editor.marked = Some("にほ".into());
    workspace.handover_pasted(active_clipboard, Ok("interleaved paste".into()));
    assert_eq!(workspace.handover_copy().unwrap(), text);
}

#[test]
fn replacement_review_rejects_old_identity_even_with_current_request_generation() {
    let (mut workspace, source) = ready();
    let old_review = review(&workspace);
    let old_key = key(&workspace);
    let clipboard = workspace.win().handover.as_ref().unwrap().clipboard_target();
    workspace.close_handover();
    open(&mut workspace, source);
    assert_ne!(review(&workspace), old_review);
    let before = workspace.handover_copy().unwrap();
    workspace.handover_pasted(clipboard, Ok("old bytes".into()));
    let stale = ClipboardTarget { review: old_review, generation: key(&workspace).generation };
    workspace.handover_pasted(stale, Err("old failure".into()));
    workspace.on_handover(Answer { key: old_key, outcome: Outcome::Invalidated });
    assert_eq!(workspace.handover_copy().unwrap(), before);
    assert!(!workspace.win().handover.as_ref().unwrap().notice.as_ref().unwrap().contains("old failure"));
    for operation in [Operation::Include(Context::Recent), Operation::Start, Operation::Paste] {
        assert!(workspace.perform_handover(old_review, operation).unwrap_err().contains("no longer open"));
    }
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn foreground_switch_does_not_redirect_source_context_or_start() {
    let (mut workspace, source) = ready();
    let original = workspace.layout.current();
    let identity = review(&workspace);
    let pinned = workspace.win().handover.as_ref().unwrap().source.clone();
    workspace.panes.get_mut(&source).unwrap().screen.feed(b"first-source-only");
    let (other, other_pane) = second_source(&mut workspace);
    workspace.panes.get_mut(&other_pane).unwrap().screen.feed(b"second-source-only");
    let other_text = workspace.handover_copy().unwrap();
    workspace.change_view(original, |view| view.window_focused = false);
    workspace.change_view(other, |view| view.window_focused = true);
    assert_eq!(workspace.take_raise(), Some(other));
    assert_eq!(workspace.take_raise(), None);
    let foreground = Foreground::capture(&workspace);
    workspace.perform_handover(identity, Operation::Include(Context::Recent)).unwrap();
    foreground.assert_unchanged(&mut workspace);
    assert_eq!(workspace.layout.active_in(original).unwrap().stored_focus(), source);
    assert_eq!(workspace.layout.current(), other);
    assert_eq!(workspace.handover_copy().unwrap(), other_text);
    let draft = workspace.view_of(original).unwrap().handover.as_ref().unwrap();
    assert_eq!(draft.source, pinned);
    assert!(draft.editor.text().contains("first-source-only"));
    assert!(!draft.editor.text().contains("second-source-only"));
    workspace.perform_handover(identity, Operation::Start).unwrap();
    foreground.assert_unchanged(&mut workspace);
    assert!(workspace.perform_handover(identity, Operation::Start).is_err());
    foreground.assert_unchanged(&mut workspace);
    assert_eq!(workspace.layout.current(), other);
    let draft = workspace.view_of(original).unwrap().handover.as_ref().unwrap();
    let Phase::Starting(target) = draft.phase else { panic!("no pinned destination") };
    assert_eq!(workspace.layout.active_in(original).unwrap().stored_focus(), target);
    let tab = workspace.layout.tab_of(target).unwrap();
    assert!(workspace.layout.tabs_in(original).iter().any(|candidate| candidate.id == tab.id));
    let effects = workspace.take_effects();
    let calls: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Handover(call) if matches!(call.request, Request::Start { .. }) => Some(call),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].key.window, original);
    let Request::Start { executable, arguments, .. } = &calls[0].request else { unreachable!() };
    assert_eq!(executable, std::path::Path::new("/opt/fixtures/agent"));
    let captured = arguments.clone();
    workspace.change_view(original, |view| view.handover.as_mut().unwrap().agent = None);
    assert_eq!(*arguments, captured);
    assert_eq!(workspace.view_of(original).unwrap().handover.as_ref().unwrap().source, pinned);
}

#[test]
fn pinned_paste_snapshot_and_receipt_ignore_later_edits_and_foreground() {
    for outcome in [Ok("reviewed 日本".len() as u32), Err(Failure::Uncertain)] {
        let (mut workspace, source) = ready();
        let original = workspace.layout.current();
        let identity = review(&workspace);
        let request_key = key(&workspace);
        let target = destination(&workspace, source);
        let draft = workspace.win_mut().handover.as_mut().unwrap();
        draft.editor.select_all();
        draft.insert("reviewed 日本");
        draft.phase = Phase::Destination(target.clone());
        let (other, _) = second_source(&mut workspace);
        let other_text = workspace.handover_copy().unwrap();
        workspace.change_view(original, |view| view.window_focused = false);
        workspace.change_view(other, |view| view.window_focused = true);
        assert_eq!(workspace.take_raise(), Some(other));
        assert_eq!(workspace.take_raise(), None);
        let foreground = Foreground::capture(&workspace);
        workspace.perform_handover(identity, Operation::Paste).unwrap();
        foreground.assert_unchanged(&mut workspace);
        assert!(workspace.perform_handover(identity, Operation::Paste).is_err());
        foreground.assert_unchanged(&mut workspace);
        let effects = workspace.take_effects();
        assert_eq!(effects.len(), 1);
        let Effect::Handover(call) = &effects[0] else { panic!("not checked delivery") };
        assert_eq!(call.key, request_key);
        let Request::Paste(brief) = &call.request else { panic!("not paste") };
        workspace.change_view(original, |view| {
            let draft = view.handover.as_mut().unwrap();
            assert_eq!(draft.phase, Phase::Sending(target.clone()));
            draft.editor.select_all();
            draft.insert("later edits B");
        });
        assert_eq!(brief.0, "reviewed 日本");
        assert!(!format!("{effects:?}").contains("reviewed 日本"));
        workspace.on_handover(Answer { key: request_key, outcome: Outcome::Pasted(outcome.clone()) });
        foreground.assert_unchanged(&mut workspace);
        assert_eq!(workspace.layout.current(), other);
        assert_eq!(workspace.handover_copy().unwrap(), other_text);
        let draft = workspace.view_of(original).unwrap().handover.as_ref().unwrap();
        assert_eq!(draft.editor.text(), "later edits B");
        match outcome {
            Ok(bytes) => {
                assert_eq!(draft.phase, Phase::Sent(target));
                assert!(draft.notice.as_ref().unwrap().starts_with(&format!("{bytes} bytes sent")));
            }
            Err(_) => assert_eq!(draft.phase, Phase::Uncertain),
        }
        assert!(workspace.perform_handover(identity, Operation::Paste).is_err());
        assert!(workspace.take_effects().is_empty());
    }
}

#[test]
fn removing_source_window_does_not_recreate_it_or_use_the_foreground_review() {
    let (mut workspace, _) = ready();
    let original = workspace.layout.current();
    let identity = review(&workspace);
    let request_key = key(&workspace);
    let clipboard = workspace.win().handover.as_ref().unwrap().clipboard_target();
    let (other, _) = second_source(&mut workspace);
    workspace.close_window_now(original).unwrap();
    workspace.take_effects();
    let before = workspace.handover_copy().unwrap();
    workspace.handover_pasted(clipboard, Ok("closed review bytes".into()));
    workspace.on_handover(Answer { key: request_key, outcome: Outcome::Observed(Ok(())) });
    for operation in [Operation::Include(Context::Recent), Operation::Start, Operation::Paste] {
        assert!(workspace.perform_handover(identity, operation).is_err());
    }
    assert!(workspace.view_of(original).is_none());
    assert_eq!(workspace.layout.current(), other);
    assert_eq!(workspace.handover_copy().unwrap(), before);
    assert!(workspace.take_effects().is_empty());
}

#[test]
fn pinned_operations_still_refuse_source_authority_changes_and_rebound_destination() {
    for rebound in [false, true] {
        let (mut workspace, source) = ready();
        let original = workspace.layout.current();
        let identity = review(&workspace);
        let target = destination(&workspace, source);
        workspace.win_mut().handover.as_mut().unwrap().phase = Phase::Destination(target);
        let (other, _) = second_source(&mut workspace);
        if rebound {
            workspace.panes.get_mut(&source).unwrap().terminal = Some(yori_client::TerminalId::new("replacement"));
        } else {
            let mut sessions = listed_again(workspace.local_sessions());
            let session = workspace.view_of(original).unwrap().handover.as_ref().unwrap().source.place.session.clone();
            sessions.iter_mut().find(|listed| listed.id == session).unwrap().shared = true;
            Workspace::on_sessions(&mut workspace, sessions);
        }
        workspace.take_effects();
        assert!(workspace.perform_handover(identity, Operation::Paste).is_err());
        assert_eq!(workspace.layout.current(), other);
        assert!(workspace.take_effects().is_empty());
    }
}
