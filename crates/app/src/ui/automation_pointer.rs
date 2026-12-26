//! The automation socket's pointer and modifier `input` events: the pointer as
//! the OS would move and press it, and the modifiers as the OS says they are
//! held (the link's mark follows them).

use super::App;
use super::ime::Source;
use crate::model::keymap::Mods;
use serde_json::Value;

impl App {
    /// `{"type": "pointer", …}`: move, press, let go or click, with the
    /// modifiers it names held for it (`mods`), else those held.
    pub(super) fn automation_pointer(&mut self, event: &Value) -> Result<(), String> {
        let (x, y) = (
            event["x"].as_f64().ok_or("a pointer event needs `x`")?,
            event["y"].as_f64().ok_or("a pointer event needs `y`")?,
        );
        let button = button_named(event["button"].as_str())?;
        // As the OS would say them for this event (else as held), then as they were.
        let held = self.modifiers.held;
        if !event["mods"].is_null() {
            self.modifiers.held = held_mods(&event["mods"])?;
        }
        let shift = self.modifiers.held.shift;
        // Moved there first, as the OS says a motion; a press or a
        // release where the pointer already is moves nothing, as
        // the OS says those with no motion of their own: what is
        // under it may have moved meanwhile (a tab dropped at the
        // strip's end scrolls it), and a motion would act on that.
        let (x, y) = (x as f32, y as f32);
        if self.automation_review_pointer(event, (x, y), button) {
            self.modifiers.held = held;
            return Ok(());
        }
        if event["action"] == "move" || self.ui().pointer != (x, y) {
            self.pointer_move(x, y);
        }
        let done = self.pointer_action(event["action"].as_str(), button, shift);
        self.modifiers.held = held;
        done?;
        self.mark_link();
        // Hit-testing follows what was just drawn; draw the change now.
        self.rebuild();
        Ok(())
    }

    fn automation_review_pointer(&mut self, event: &Value, at: (f32, f32), button: yori_vt::MouseButton) -> bool {
        match self.automation_review_target(event) {
            super::automation_input::AutomationReview::Live(review) => {
                let hit =
                    self.review_scene_mut(review).and_then(|scene| scene.hit(at.0, at.1)).map(|h| h.target.clone());
                let action = event["action"].as_str();
                if matches!(action, Some("down" | "click" | "double-click" | "triple-click"))
                    && let Some(target) = hit
                {
                    self.review_click(review, &target, button);
                    return true;
                }
                event["target"].as_str() == Some("handover") || matches!(action, Some("move" | "up"))
            }
            super::automation_input::AutomationReview::Discarded => true,
            super::automation_input::AutomationReview::Ordinary => false,
        }
    }

    /// Press, let go or click `button` where the pointer is, as `action`
    /// names it (a move has been made already).
    fn pointer_action(
        &mut self,
        action: Option<&str>,
        button: yori_vt::MouseButton,
        shift: bool,
    ) -> Result<(), String> {
        let clicks = match action {
            Some("move") => 0,
            Some("down") => {
                self.pointer_down_from(Source::Automation, button, shift);
                0
            }
            Some("up") => {
                self.pointer_up(button);
                0
            }
            Some("click") => 1,
            Some("double-click") => 2,
            Some("triple-click") => 3,
            other => return Err(format!("no pointer action {other:?}")),
        };
        for _ in 0..clicks {
            self.pointer_down_from(Source::Automation, button, shift);
            self.pointer_up(button);
        }
        Ok(())
    }

    /// `{"type": "modifiers", "held": ["ctrl"]}`: the modifiers held now.
    pub(super) fn automation_modifiers(&mut self, event: &Value) -> Result<(), String> {
        self.modifiers.held = held_mods(&event["held"])?;
        self.mark_link();
        self.rebuild();
        Ok(())
    }
}

/// The modifiers an automation event names held (`["shift", "cmd"]`;
/// `cmd` is the logo key).
fn held_mods(names: &Value) -> Result<Mods, String> {
    let names: Vec<&str> = names.as_array().map(|a| a.iter().filter_map(|m| m.as_str()).collect()).unwrap_or_default();
    if let Some(m) = names.iter().find(|m| !["shift", "ctrl", "alt", "cmd"].contains(m)) {
        return Err(format!("no modifier called `{m}`"));
    }
    Ok(Mods {
        shift: names.contains(&"shift"),
        ctrl: names.contains(&"ctrl"),
        alt: names.contains(&"alt"),
        logo: names.contains(&"cmd"),
    })
}

/// The pointer button an automation event names (`left` when none).
fn button_named(name: Option<&str>) -> Result<yori_vt::MouseButton, String> {
    match name {
        None | Some("left") => Ok(yori_vt::MouseButton::Left),
        Some("middle") => Ok(yori_vt::MouseButton::Middle),
        Some("right") => Ok(yori_vt::MouseButton::Right),
        Some(other) => Err(format!("no pointer button `{other}`")),
    }
}
