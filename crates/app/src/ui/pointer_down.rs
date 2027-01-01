//! A button going down: on the sidebar, the strip, a pane's bar, a card,
//! a dialog or a pane's terminal, each doing what it's for. Its own
//! module as the pointer's press.

mod files;
mod open_cards;
mod panes;
mod press;
mod settings;
mod sidebar;
mod window;

use super::drag::Drag;
use super::pane_pointer::double_click;
use super::scene::Target;
use super::{App, Field, FieldFor};
use crate::model::layout::PaneId;
use std::time::Instant;

/// Where the pointer was when the button went down, and how it went down.
#[derive(Clone, Copy)]
struct Press {
    at: (f32, f32),
    button: yori_vt::MouseButton,
    shift: bool,
}

pub(super) struct Click {
    time: Instant,
    target: Target,
    at: (f32, f32),
}

// The same logical travel that starts a tab or pane drag.
pub(super) const DRAG_THRESHOLD: f32 = 4.;

impl super::windows::WinUi {
    fn double_click_on(&mut self, target: &Target) -> bool {
        self.cancel_distant_click(self.pointer);
        let double = self
            .last_click
            .as_ref()
            .is_some_and(|click| click.time.elapsed() < double_click() && same_click_target(&click.target, target));
        self.last_click = (!double).then(|| Click { time: Instant::now(), target: target.clone(), at: self.pointer });
        double
    }

    pub(super) fn cancel_distant_click(&mut self, at: (f32, f32)) {
        if let Some(Click { target: Target::MoveWindow, at: (x, y), .. }) = &self.last_click
            && (at.0 - x).hypot(at.1 - y) > DRAG_THRESHOLD
        {
            self.last_click = None;
        }
    }

    pub(super) fn cancel_move_click(&mut self) {
        // Native drags can consume the motion and release events.
        if matches!(self.last_click, Some(Click { target: Target::MoveWindow, .. })) {
            self.last_click = None;
        }
    }
}

impl App {
    /// `button` going down where the pointer is, `shift` held or not: an
    /// exposed native handle comes first, then an open card or a pane.
    pub(super) fn pointer_down(&mut self, button: yori_vt::MouseButton, shift: bool) {
        if self.layout_in_transition() {
            return;
        }
        self.workspace.machine_settings.setup.acted = true;
        let (x, y) = self.ui().pointer;
        let Some(target) = self.ui().scene.hit(x, y).map(|h| h.target.clone()) else {
            self.forget_panel_input();
            return;
        };
        if self.layout_captures() {
            self.press_over_layout(target, button, (x, y));
            return;
        }
        // Only uncovered movement areas reach here. The outer frame stays
        // usable over a modal card without clicking through or dismissing it.
        if matches!(target, Target::MoveWindow | Target::ResizeWindow(_)) {
            if button == yori_vt::MouseButton::Left {
                let double = self.ui_mut().double_click_on(&target);
                self.press_window(target, double);
            }
            return;
        }
        self.ui_mut().cancel_move_click();
        if target == Target::DismissInputWarning {
            self.dismiss_input_warning();
            return;
        }
        if self.open_card_takes(&target, button) {
            return;
        }
        self.put_fields_away(&target);
        self.workspace.focus_panes_at((x, y));
        if let Target::Pane(id) | Target::PaneBar(id) = target {
            self.press_pane(&target, id, Press { at: (x, y), button, shift });
            return;
        }
        if button != yori_vt::MouseButton::Left {
            self.press_non_left(&target, button, (x, y));
            return;
        }
        self.press_control(target, (x, y));
    }

    fn press_over_layout(&mut self, target: Target, button: yori_vt::MouseButton, at: (f32, f32)) {
        if self.ui().scene.layout_overlay.is_none() || self.open_card_takes(&target, button) {
            return;
        }
        if button != yori_vt::MouseButton::Left || self.ui().drag.is_some() {
            return;
        }
        match target {
            Target::DropdownButton(_) => {
                self.workspace.layouts.copies.editor.menu = None;
                self.press_control(target, at);
            }
            Target::SettingsAction(_) | Target::PromptYes | Target::PromptNo | Target::LayoutCard(_) => {
                self.press_control(target, at);
            }
            _ => {}
        }
    }

    fn press_control(&mut self, target: Target, (x, y): (f32, f32)) {
        let double = self.ui_mut().double_click_on(&target);
        self.redraw();
        if self.workspace.win().prompt.is_some() && !matches!(target, Target::PromptYes | Target::PromptNo) {
            return;
        }
        if self.chat_clicked(&target) || self.shells_clicked(&target) {
            return;
        }
        self.press(target, (x, y), double);
    }

    /// The fields a click anywhere else puts away: the font field, a
    /// card's field, a group's name field and Add a machine's.
    fn put_fields_away(&mut self, target: &Target) {
        if *target != Target::FontField && self.font_field.take().is_some() {
            self.redraw();
        }
        self.put_card_field_away(target);
        // A group's name or inline sidebar create/rename field goes with a click anywhere else.
        let keep_field = match &self.ui().field {
            Some(Field { what: FieldFor::Rename(..), .. }) => matches!(target, Target::GroupName { .. }),
            Some(Field { what: FieldFor::NewEntry { .. } | FieldFor::RenameEntry { .. }, .. }) => {
                matches!(target, Target::SidebarInlineField)
            }
            _ => true,
        };
        if !keep_field {
            self.ui_mut().field = None;
            self.redraw();
        }
        if !matches!(target, Target::Connect(_)) && self.workspace.connect.editing.take().is_some() {
            self.redraw();
        }
    }

    /// A card's field gives the keyboard back, put back, with a click
    /// anywhere but in it or on one of its suggestions.
    fn put_card_field_away(&mut self, target: &Target) {
        use crate::model::workspace::CardField;
        let in_field = |t: &Target, typing: &crate::model::workspace::Typing| match t {
            Target::CardField(m, f) => *m == typing.machine && *f == typing.field,
            Target::CardSuggest(_) => typing.field == CardField::Ssh,
            _ => false,
        };
        if self.workspace.machine_settings.typing.as_ref().is_some_and(|t| !in_field(target, t)) {
            self.workspace.leave_card_field();
            self.redraw();
        }
    }

    fn press_non_left(&mut self, target: &Target, button: yori_vt::MouseButton, at: (f32, f32)) {
        if button == yori_vt::MouseButton::Right && self.try_open_sidebar_menu(target, at) {
            return;
        }
        match *target {
            Target::Browser(crate::model::browser::Hit::Viewport(pane)) => {
                self.press_browser_button(pane, button, at);
            }
            Target::Browser(crate::model::browser::Hit::TabSelect(pane, tab_id))
                if button == yori_vt::MouseButton::Middle =>
            {
                self.release_browser_inputs();
                self.workspace.close_browser_tab(pane, tab_id);
                self.redraw();
            }
            _ => {}
        }
    }

    /// A press on pane `id` (`target`) or its bar, with any button.
    fn press_pane(&mut self, target: &Target, id: PaneId, press: Press) {
        self.release_browser_inputs();
        if self.workspace.win().prompt.is_none() {
            self.workspace.focus(id);
            // Its bar, where nothing on it is a button: held, it may lift
            // the pane; a click only focuses it.
            if press.button == yori_vt::MouseButton::Left && *target == Target::PaneBar(id) {
                self.ui_mut().drag = Some(Drag::PaneBar { pane: id, from: press.at, moved: false });
                self.redraw();
            } else {
                self.pane_pointer_down(id, press.button, press.shift);
            }
        }
    }
}

/// Whether two pointer hits represent the same control for double-click suppression.
fn same_click_target(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (Target::QuickAction(p1, a1, _), Target::QuickAction(p2, a2, _)) => p1 == p2 && a1 == a2,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::{Target, same_click_target};
    use crate::language::{Languages, Said};
    use crate::model::jump::{Item, Jump, Target as JumpTarget};
    use crate::model::machines::MachineId;
    use crate::model::quick_actions::Placed;
    use crate::model::workspace::quick_actions::{PressedAt, QuickTarget};

    #[test]
    fn quick_action_double_click_ignores_execution_target_change() {
        let placed = Placed::Action("deploy".into());
        let first =
            Target::QuickAction(placed.clone(), PressedAt::TopBar, QuickTarget::Machine(MachineId::new("local")));
        let second =
            Target::QuickAction(placed.clone(), PressedAt::TopBar, QuickTarget::Pane(crate::model::layout::PaneId(7)));
        let other_action = Target::QuickAction(Placed::FavouriteAgent, PressedAt::TopBar, QuickTarget::Unresolved);
        assert!(same_click_target(&first, &second));
        assert!(!same_click_target(&first, &other_action));
    }

    #[test]
    fn jump_click_rejects_stale_rendered_target() {
        let lang = Languages::default();
        let old_target =
            JumpTarget::QuickAction { id: "fav".into(), snippet: false, target_key: "machine:local".into() };
        let new_target =
            JumpTarget::QuickAction { id: "fav".into(), snippet: false, target_key: "machine:sb-1".into() };
        let item = |target: JumpTarget, detail: Option<&str>| Item {
            target,
            title: Said::AsSent("Fav".into()),
            detail: detail.map(|s| Said::AsSent(s.into())),
            key: None,
            runs: None,
        };
        let mut jump = Jump::new(vec![item(old_target.clone(), None)], &[], &lang);
        let old_drawn = jump.result(0).unwrap().clone();
        jump.set_items(vec![item(new_target.clone(), None)], &[], &lang);
        let new_drawn = jump.result(0).unwrap().clone();
        assert!(!jump.select_matching(0, &old_drawn));
        assert!(jump.select_matching(0, &new_drawn));
        assert_eq!(jump.selected, Some(0));

        // Same snippet handle, target key, and row index, but edited command must be rejected.
        let snip_target = JumpTarget::Snippet { id: "deploy".into(), target_key: "machine:local".into() };
        let mut snip_jump = Jump::new(vec![item(snip_target.clone(), Some("echo safe"))], &[], &lang);
        let old_snip = snip_jump.result(0).unwrap().clone();
        snip_jump.set_items(vec![item(snip_target, Some("rm -rf /tmp/oops"))], &[], &lang);
        let new_snip = snip_jump.result(0).unwrap().clone();
        assert_eq!(snip_jump.selected, None);
        assert!(!snip_jump.select_matching(0, &old_snip));
        assert!(snip_jump.select_matching(0, &new_snip));
        assert_eq!(snip_jump.selected, Some(0));
    }

    #[test]
    fn a_window_double_click_stays_near_the_first_press() {
        let mut ui = super::super::windows::WinUi { pointer: (20., 20.), ..Default::default() };
        assert!(!ui.double_click_on(&Target::MoveWindow));
        ui.pointer = (500., 10.);
        assert!(!ui.double_click_on(&Target::MoveWindow));
        ui.pointer = (502., 11.);
        assert!(ui.double_click_on(&Target::MoveWindow));
        assert!(!ui.double_click_on(&Target::MoveWindow));
        ui.cancel_distant_click((550., 10.));
        assert!(!ui.double_click_on(&Target::MoveWindow));
        ui.cancel_move_click();
        assert!(!ui.double_click_on(&Target::MoveWindow));
    }
}
