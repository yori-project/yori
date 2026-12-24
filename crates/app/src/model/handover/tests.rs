use super::*;

fn draft() -> Draft {
    Draft::new(
        Source {
            pane: PaneId(1),
            place: Place::new(MachineId::new("host"), yori_client::SessionId::new("private")),
            terminal: TerminalId::new("terminal"),
            folder: "/work/sample".into(),
        },
        crate::model::layout::WindowId(1),
        1,
    )
}

#[test]
fn context_preserves_edits_and_marks_multibyte_truncation() {
    let mut draft = draft();
    draft.insert("reviewed task");
    let before = draft.editor.text();
    draft.append_context(Context::Selection, &"日".repeat(MAX_CONTEXT)).unwrap();
    assert!(draft.editor.text().starts_with(&before));
    assert!(draft.editor.text().contains(TRUNCATED.trim()));
    assert!(draft.notice.is_some());
    assert!(draft.editor.text().len() <= before.len() + MAX_CONTEXT + 30);
}

#[test]
fn insertion_never_exceeds_the_brief_bound_or_breaks_unicode() {
    let mut draft = draft();
    draft.editor.select_all();
    draft.insert(&"é".repeat(MAX_BRIEF));
    assert_eq!(draft.editor.text().len(), MAX_BRIEF);
    let before = draft.editor.text();
    assert!(draft.append_context(Context::Git, "branch main").is_err());
    assert_eq!(draft.editor.text(), before);
    assert!(draft.notice.is_some());
}

#[test]
fn controls_are_removed_but_newlines_and_unicode_remain_editable() {
    let mut draft = draft();
    let original = draft.editor.text();
    draft.editor.select_all();
    draft.insert("task\0\x1b\n日本\tsteps");
    assert_eq!(draft.editor.text(), "task\n日本\tsteps");
    draft.editor.undo();
    assert_eq!(draft.editor.text(), original);
}

#[test]
fn context_at_the_exact_limit_and_controls_reduced_to_fit_are_not_truncated() {
    for context in ["x".repeat(MAX_CONTEXT), format!("{}\0\x1b", "x".repeat(MAX_CONTEXT))] {
        let mut draft = draft();
        draft.append_context(Context::Selection, &context).unwrap();
        assert!(!draft.editor.text().contains(TRUNCATED.trim()));
        assert!(draft.editor.text().ends_with(&"x".repeat(MAX_CONTEXT)));
        assert!(draft.notice.is_none());
    }
}

#[test]
fn multibyte_context_just_over_the_bound_marks_actual_truncation() {
    let mut draft = draft();
    draft.append_context(Context::Selection, &format!("{}日", "x".repeat(MAX_CONTEXT - 1))).unwrap();
    assert!(draft.editor.text().ends_with(TRUNCATED));
    assert!(draft.notice.is_some());
}

#[test]
fn multiple_cursors_and_undo_redo_stay_within_the_brief_bound() {
    let mut draft = draft();
    draft.editor.select_all();
    draft.insert("first\nsecond");
    draft.editor.move_doc_start(false);
    draft.editor.add_cursor_vertical(1);
    assert_eq!(draft.editor.cursor_count(), 2);
    draft.insert(&"é".repeat(MAX_BRIEF));
    assert!(draft.editor.text().len() <= MAX_BRIEF);
    draft.editor.undo();
    assert!(draft.editor.text().len() <= MAX_BRIEF);
    draft.editor.redo();
    assert!(draft.editor.text().len() <= MAX_BRIEF);
}

#[test]
fn context_collapses_secondary_cursors_and_is_inserted_once() {
    let mut draft = draft();
    draft.editor.select_all();
    draft.insert("first\nsecond");
    draft.editor.move_doc_start(false);
    draft.editor.add_cursor_vertical(1);
    assert_eq!(draft.editor.cursor_count(), 2);
    draft.append_context(Context::Git, "unique-context").unwrap();
    assert_eq!(draft.editor.cursor_count(), 1);
    assert_eq!(draft.editor.text().matches("unique-context").count(), 1);
    assert!(draft.editor.text().len() <= MAX_BRIEF);
}
