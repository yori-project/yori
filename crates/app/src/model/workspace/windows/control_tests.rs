use super::tests::app;
use crate::model::commands::Command;

#[test]
fn window_controls_are_in_jump_without_keys() {
    let w = app(Vec::new());
    for id in ["window.minimize", "window.maximize"] {
        let command = Command::from_id(id).expect(id);
        assert!(
            w.jump_items().iter().any(|item| {
                matches!(item.target, crate::model::jump::Target::Command(c) if c == command) && item.key.is_none()
            }),
            "{id}"
        );
    }
}
