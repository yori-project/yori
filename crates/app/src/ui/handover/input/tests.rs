use super::*;
use crate::model::handover::{Draft, MAX_BRIEF, Source};
use crate::model::layout::PaneId;
use crate::model::machines::{MachineId, Place};
use crate::ui::input::from_json;
use serde_json::json;

fn draft() -> Draft {
    let source = Source {
        pane: PaneId(1),
        place: Place::new(MachineId::new("host"), yori_client::SessionId::new("session")),
        terminal: yori_client::TerminalId::new("terminal"),
        folder: "/work/sample".into(),
    };
    let mut draft = Draft::new(source, crate::model::layout::WindowId(1), 1);
    draft.editor.select_all();
    draft.insert("text");
    draft.editor.select_all();
    draft
}

#[test]
fn layout_altgr_and_option_text_are_not_mistaken_for_shortcuts() {
    for platform in [Platform::Other, Platform::Mac] {
        let mut draft = draft();
        let chord = if platform == Platform::Other { "ctrl-alt-q" } else { "alt-q" };
        let press = from_json(&json!({"type": "key", "key": chord, "text": "@", "right": ["alt"]}), platform)
            .unwrap()
            .remove(0);
        edit(&mut draft, &press, platform);
        assert_eq!(draft.editor.text(), "@");
    }
}

#[test]
fn dead_key_then_composed_text_is_inserted_once_and_bounded() {
    let mut draft = draft();
    let mut press = from_json(&json!({"type": "key", "code": "KeyE", "text": "é", "dead": true}), Platform::Other)
        .unwrap()
        .remove(0);
    edit(&mut draft, &press, Platform::Other);
    assert_eq!(draft.editor.text(), "text");
    press.dead = false;
    press.text = "é".repeat(MAX_BRIEF);
    edit(&mut draft, &press, Platform::Other);
    assert_eq!(draft.editor.text().len(), MAX_BRIEF);
}

#[test]
fn modifier_only_key_preserves_existing_notice() {
    let mut draft = draft();
    draft.notice = Some("keep this notice".into());
    let press = from_json(&json!({"type": "key", "code": "ShiftLeft", "text": ""}), Platform::Other).unwrap().remove(0);
    edit(&mut draft, &press, Platform::Other);
    assert_eq!(draft.notice.as_deref(), Some("keep this notice"));
}

#[test]
fn cursor_motion_and_undo_clear_pending_close_confirmation() {
    let mut draft = draft();
    draft.confirm_close = true;
    let left = from_json(&json!({"type": "key", "key": "left"}), Platform::Other).unwrap().remove(0);
    edit(&mut draft, &left, Platform::Other);
    assert!(!draft.confirm_close);

    draft.confirm_close = true;
    let undo = from_json(&json!({"type": "key", "key": "ctrl-z"}), Platform::Other).unwrap().remove(0);
    edit(&mut draft, &undo, Platform::Other);
    assert!(!draft.confirm_close);
}
