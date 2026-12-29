//! Bind input to its producer and edit revision without retaining text.
use super::*;
use crate::language::messages::extensions as says;
use crate::language::{Said, Theirs};
use crate::ui::ime::Source;

#[derive(Default)]
pub(in crate::ui) struct Compositions {
    native: Composition,
    automation: Composition,
    warning: Option<Source>,
}

#[derive(Default)]
pub(super) enum Composition {
    #[default]
    Idle,
    Editing((u64, u64)),
    // An empty preedit can precede the final commit.
    Ending((u64, u64)),
    Outside,
    OutsideEnding,
    Discard,
    AwaitStart,
}

impl Compositions {
    fn for_source(&mut self, source: Source) -> &mut Composition {
        match source {
            Source::Native => &mut self.native,
            Source::Automation => &mut self.automation,
        }
    }

    pub(in crate::ui) fn retire_native(&mut self) -> bool {
        // No more callbacks can arrive for this creation identity.
        let retired = std::mem::take(&mut self.native);
        matches!(retired, Composition::Outside) && !matches!(self.automation, Composition::Outside)
    }

    pub(in crate::ui) fn clear_native_mark(&mut self) -> bool {
        self.native.cancel();
        // A local clear is not an observed end of the discarded input.
        matches!(self.native, Composition::Outside | Composition::OutsideEnding | Composition::Idle)
    }
}

impl Composition {
    pub(super) fn cancel(&mut self) {
        match self {
            Self::Editing(_) => *self = Self::Discard,
            Self::Ending(_) => *self = Self::AwaitStart,
            _ => {}
        }
    }

    pub(super) fn intercept(&mut self, event: &ImeEvent, panel: &mut Panel) -> bool {
        if let Self::Editing(revision) | Self::Ending(revision) = self
            && (!panel.focused() || *revision != panel.edit_revision())
        {
            self.cancel();
        }
        match event {
            ImeEvent::Preedit(text) if text.is_empty() => self.end_mark(),
            ImeEvent::Preedit(_) => self.preedit(panel),
            ImeEvent::Commit(text) if text.is_empty() => !matches!(self, Self::Idle),
            ImeEvent::Commit(_) => self.commit(panel),
        }
    }

    fn end_mark(&mut self) -> bool {
        match self {
            Self::Discard => *self = Self::AwaitStart,
            Self::Editing(revision) => *self = Self::Ending(*revision),
            Self::Outside => {
                *self = Self::OutsideEnding;
                return false;
            }
            Self::Idle | Self::OutsideEnding => return false,
            _ => {}
        }
        true
    }

    fn preedit(&mut self, panel: &mut Panel) -> bool {
        match self {
            Self::Discard => return true,
            Self::Outside if panel.focused() => *self = Self::Discard,
            Self::Editing(revision) | Self::Ending(revision) => *self = Self::Editing(*revision),
            _ if !panel.focused() => *self = Self::Outside,
            _ if panel.begin_composition() => *self = Self::Editing(panel.edit_revision()),
            _ => *self = Self::Discard,
        }
        matches!(self, Self::Discard)
    }

    fn commit(&mut self, panel: &Panel) -> bool {
        let crossed = matches!(self, Self::Outside | Self::OutsideEnding) && panel.focused();
        let discard = crossed || matches!(self, Self::Discard | Self::AwaitStart);
        *self = if discard { Self::AwaitStart } else { Self::Idle };
        discard
    }
}

impl App {
    pub(in crate::ui) fn dismiss_input_warning(&mut self) {
        self.ui_mut().panel_composition.warning = None;
        if self.workspace.win().message == Some(says::unsent().into()) {
            self.workspace.win_mut().message = None;
            self.workspace.version += 1;
            self.redraw();
        }
    }

    pub(in crate::ui) fn cancel_panel_composition(&mut self) {
        let ui = self.ui_mut();
        ui.panel_composition.automation.cancel();
        if !matches!(ui.panel_composition.native, Composition::Editing(_) | Composition::Ending(_)) {
            return;
        }
        ui.panel_composition.native.cancel();
        if let Some(surface) = &ui.surface {
            surface.window.set_ime_allowed(false);
            ui.ime_allowed = Some(false);
            ui.ime_area = None;
        }
    }

    pub(in crate::ui) fn panel_ime(&mut self, source: Source, event: &ImeEvent) -> bool {
        let mut inputs = std::mem::take(&mut self.ui_mut().panel_composition);
        let discard = inputs.for_source(source).intercept(event, &mut self.workspace.win_mut().panel);
        if let ImeEvent::Commit(text) = event
            && !text.is_empty()
        {
            if discard {
                inputs.warning = Some(source);
                self.workspace.say(says::unsent());
            } else if inputs.warning == Some(source) {
                inputs.warning = None;
                self.dismiss_input_warning();
            }
        }
        self.ui_mut().panel_composition = inputs;
        if discard {
            return true;
        }
        if !self.workspace.win().panel.focused() {
            return false;
        }
        if let ImeEvent::Commit(text) = event {
            self.workspace.win_mut().panel.edit(text);
        }
        true
    }
}

pub(in crate::ui) fn warning(s: &mut Scene, look: &Look, fonts: &mut Fonts, message: Option<&Said>) {
    if message != Some(&says::unsent().into()) {
        return;
    }
    let mut c = Canvas { s, look, fonts };
    let ui = c.ui();
    let width = (c.s.size.0 - 16.).clamp(0., 420.);
    let area = Rect::new((c.s.size.0 - width) / 2., 52., width, 48.);
    c.s.boxed(area, ui.dialog, ui.dialog_border, 1., 9.);
    let dismiss = c.look.show(says::dismiss());
    c.s.hit_area(area, Target::DismissInputWarning, dismiss);
    let text = Type { face: Face::UiMedium, size: look.ui_size, colour: ui.text };
    let line = Rect::new(area.x + 10., area.y + 3., (area.w - 46.).max(0.), 21.);
    c.text(Rect::new(area.right() - 26., area.y, 24., area.h), text, Theirs::code("×"));
    let (unsent, instead) = (c.look.show(says::unsent()), c.look.show(says::type_instead()));
    c.fitted_shown(line, text, unsent);
    c.fitted_shown(Rect { y: line.y + 21., ..line }, Type { colour: ui.secondary, ..text }, instead);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retiring_a_window_ends_only_its_native_panel_producer() {
        let mut panel = Panel::at_url_form();
        let mut inputs = Compositions::default();
        let mut other = Compositions::default();
        let start = ImeEvent::Preedit("pending".into());
        assert!(!inputs.native.intercept(&start, &mut panel));
        assert!(!other.native.intercept(&start, &mut panel));
        inputs.automation = Composition::Discard;
        inputs.retire_native();
        assert!(matches!(other.native, Composition::Editing(_)));
        assert!(matches!(inputs.automation, Composition::Discard));
        assert!(matches!(inputs.native, Composition::Idle));
        assert!(!inputs.native.intercept(&start, &mut panel));
    }

    #[test]
    fn a_native_reset_cannot_consume_or_be_consumed_by_automation() {
        let mut panel = Panel::at_url_form();
        let mut inputs = Compositions::default();
        let start = ImeEvent::Preedit("pending".into());
        let commit = ImeEvent::Commit("word".into());
        assert!(!inputs.native.intercept(&start, &mut panel));
        assert!(!inputs.clear_native_mark());
        panel.select(None);
        assert!(!inputs.automation.intercept(&commit, &mut panel));
        assert!(!inputs.automation.intercept(&start, &mut panel));
        assert!(!inputs.automation.intercept(&commit, &mut panel));
        assert!(inputs.native.intercept(&start, &mut panel));
        assert!(inputs.native.intercept(&commit, &mut panel));
        assert!(inputs.native.intercept(&commit, &mut panel));
        assert!(!inputs.native.intercept(&start, &mut panel));
        assert!(!inputs.native.intercept(&commit, &mut panel));
        assert!(!inputs.native.intercept(&commit, &mut panel));
    }

    #[test]
    fn interrupted_preedit_keeps_its_observed_end_without_leaking_a_commit() {
        let mut panel = Panel::at_url_form();
        let mut input = Composition::Idle;
        let start = ImeEvent::Preedit("a".into());
        let commit = ImeEvent::Commit("a".into());
        for _ in 0..3 {
            assert!(!input.intercept(&start, &mut panel));
        }
        input.intercept(&ImeEvent::Preedit(String::new()), &mut panel);
        input.cancel();
        assert!(input.intercept(&ImeEvent::Commit(String::new()), &mut panel));
        assert!(input.intercept(&commit, &mut panel));
        assert!(!input.intercept(&start, &mut panel));
        assert!(!input.intercept(&commit, &mut panel));
    }

    #[test]
    fn a_native_display_reset_cannot_end_an_outside_composition() {
        let (_, native) = outside_mark();
        let mut inputs = Compositions { native, ..Compositions::default() };
        assert!(inputs.clear_native_mark());
        let mut panel = Panel::at_url_form();
        assert!(inputs.native.intercept(&ImeEvent::Preedit("continued".into()), &mut panel));
        assert!(inputs.native.intercept(&ImeEvent::Commit("terminal".into()), &mut panel));
    }

    fn outside_mark() -> (Panel, Composition) {
        let mut panel = Panel::default();
        let mut input = Composition::Idle;
        assert!(!input.intercept(&ImeEvent::Preedit("terminal".into()), &mut panel));
        (panel, input)
    }

    #[test]
    fn a_new_panel_composition_can_follow_either_order_of_focus_and_outside_clear() {
        for focus_first in [true, false] {
            let (mut panel, mut input) = outside_mark();
            if focus_first {
                panel = Panel::at_url_form();
            }
            let clear = ImeEvent::Preedit(String::new());
            assert!(!input.intercept(&clear, &mut panel));
            if !focus_first {
                panel = Panel::at_url_form();
            }
            assert!(!input.intercept(&ImeEvent::Preedit("に".into()), &mut panel));
            assert!(matches!(input, Composition::Editing(revision) if revision == panel.edit_revision()));
            assert!(input.intercept(&clear, &mut panel));
            assert!(!input.intercept(&ImeEvent::Commit("に".into()), &mut panel));
        }
    }

    #[test]
    fn outside_clear_never_redirects_late_commits_into_the_panel() {
        for focus_first in [true, false] {
            let (mut panel, mut input) = outside_mark();
            if focus_first {
                panel = Panel::at_url_form();
            }
            let clear = ImeEvent::Preedit(String::new());
            input.intercept(&clear, &mut panel);
            if !focus_first {
                panel = Panel::at_url_form();
            }
            input.intercept(&clear, &mut panel);
            input.intercept(&ImeEvent::Commit(String::new()), &mut panel);
            let late = ImeEvent::Commit("terminal".into());
            assert!(input.intercept(&late, &mut panel));
            assert!(input.intercept(&late, &mut panel));
            assert!(!input.intercept(&ImeEvent::Preedit("に".into()), &mut panel));
            assert!(!input.intercept(&ImeEvent::Commit("に".into()), &mut panel));
        }
    }

    #[test]
    fn outside_commit_still_reaches_the_terminal_after_its_mark_clears() {
        let (mut panel, mut input) = outside_mark();
        assert!(!input.intercept(&ImeEvent::Preedit(String::new()), &mut panel));
        assert!(!input.intercept(&ImeEvent::Commit("terminal".into()), &mut panel));
        panel = Panel::at_url_form();
        assert!(!input.intercept(&ImeEvent::Commit("direct".into()), &mut panel));
    }
}
