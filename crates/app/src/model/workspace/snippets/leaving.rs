//! What would leave a draft behind: another draft, another section, closing
//! Settings or its window, a quit. A draft that would lose something is
//! asked about first, and a change being written is waited for, so neither
//! is dropped without the person knowing.

use super::super::super::layout::WindowId;
use super::super::super::snippets::{Draft, Start};
use super::super::prompt::{Asked, Prompt};
use super::super::{Section, Workspace};
use crate::language::Theirs;
use crate::language::messages::{files, snippets as says};

/// What goes on once the draft may be left.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// Nothing: the form closes.
    Nothing,
    /// Another draft.
    Draft(Start),
    /// Another section of Settings.
    Section(Section),
    /// The settings tab closes.
    CloseSettings,
    /// The window showing Settings closes.
    CloseWindow(WindowId),
    /// The app quits.
    Quit,
}

impl Workspace {
    /// Whether `next` has to wait: for a change being written, or for the
    /// answer about a draft that would lose something, asked now. A draft
    /// that wouldn't is let go.
    pub(in super::super) fn draft_holds(&mut self, next: Next) -> bool {
        if self.snippets.is_writing() {
            let replaced = self.snippets.waiting.replace(next);
            self.drop_next(replaced);
            return true;
        }
        if self.snippets.draft.as_ref().is_some_and(Draft::is_changed) {
            self.ask_about_draft(next);
            return true;
        }
        self.snippets.draft = None;
        false
    }

    /// Whether the app may quit now. If not, [`Workspace::take_quit`] says
    /// later whether it may.
    pub fn may_quit(&mut self) -> bool {
        !self.draft_holds(Next::Quit) && !self.handover_holds_quit()
    }

    /// Whether a quit that had to wait goes on (`true`) or is dropped, once
    /// that is known.
    pub fn take_quit(&mut self) -> Option<bool> {
        self.snippets.quit.take()
    }

    /// Whether window `window` shows the settings tab.
    pub fn has_settings(&self, window: WindowId) -> bool {
        self.settings_tab.and_then(|pane| self.layout.window_of_pane(pane)) == Some(window)
    }

    /// Ask, in the window with Settings, which comes forward, whether the
    /// draft goes. A question that window is asking already stays, and
    /// `next` is dropped.
    fn ask_about_draft(&mut self, next: Next) {
        self.open_settings();
        let Some(window) = self.settings_tab.and_then(|pane| self.layout.window_of_pane(pane)) else { return };
        if self.windows.get(&window).is_some_and(|w| w.prompt.is_some()) {
            self.say_in(window, says::answer_there_first());
            self.drop_next(Some(next));
            return;
        }
        let editing = self.snippets.draft.as_ref().and_then(Draft::editing);
        let text = match (editing.map(|snippet| Theirs::name(&snippet.name)), next == Next::Quit) {
            (Some(name), false) => says::discard_changes(name),
            (Some(name), true) => says::discard_changes_and_quit(name),
            (None, false) => says::discard_new(),
            (None, true) => says::discard_new_and_quit(),
        };
        let prompt = Prompt {
            text: text.into(),
            confirm: files::discard().into(),
            dimmed: None,
            action: Asked::DiscardDraft(next),
            pane: None,
        };
        self.change_view(window, |w| w.prompt = Some(prompt));
        self.version += 1;
    }

    /// The question about the draft was answered: `yes` lets it go and goes
    /// on with `next`.
    pub(in super::super) fn answer_draft(&mut self, next: Next, yes: bool) {
        if !yes {
            self.drop_next(Some(next));
            return;
        }
        self.snippets.draft = None;
        self.go_on(next);
    }

    /// What waited for the draft or for a change, done now.
    pub(super) fn go_on(&mut self, next: Next) {
        match next {
            Next::Nothing => {}
            Next::Draft(start) => self.start_draft(start),
            Next::Section(section) => self.show_section(section),
            Next::CloseSettings => {
                if let Err(why) = self.close_settings_page() {
                    self.say(why);
                }
            }
            Next::CloseWindow(window) => {
                if let Err(why) = self.close_window(Some(window)) {
                    self.say(why);
                }
            }
            Next::Quit => {
                if !self.handover_holds_quit() {
                    self.snippets.quit = Some(true);
                }
            }
        }
    }

    /// The change couldn't be written: what waited for it is dropped, and
    /// where it did, Settings comes forward to say so.
    pub(super) fn stay_with_the_draft(&mut self, waiting: Option<Next>) {
        if waiting.is_some() {
            self.open_settings();
        }
        self.drop_next(waiting);
    }

    fn drop_next(&mut self, next: Option<Next>) {
        if next == Some(Next::Quit) {
            self.snippets.quit = Some(false);
        }
    }
}
