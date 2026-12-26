//! What would leave a Settings draft (either a snippet or a quick action)
//! behind: another draft, another section, an immediate surface edit, closing
//! Settings or its window, or a quit. A draft that would lose something is
//! asked about first, and a change being written is waited for, so neither
//! is dropped without the person knowing.

use super::super::super::layout::WindowId;
use super::super::super::quick_actions::{Placed, QuickActionDraft, QuickStart, Surface};
use super::super::super::snippets::{Draft, Start};
use super::super::prompt::{Asked, Prompt};
use super::super::{Section, Workspace};
use crate::language::Theirs;
use crate::language::messages::{files, snippets as says};

/// Where a placed quick action moves within a surface's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTo {
    /// Step by `delta` (`-1` up, `+1` down) from the item's current position.
    Step(isize),
    /// Move to exact target `index` (drag-to-reorder).
    Index(usize),
}

/// An immediate Settings → Quick actions surface change (writes at once unless
/// a draft is dirty).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickOp {
    /// Add `placed` to the end of `surface`.
    Add {
        /// Target surface.
        surface: Surface,
        /// Action or built-in to place.
        placed: Placed,
    },
    /// Remove `placed` from `surface` (unplaces only; never deletes the action).
    Remove {
        /// Target surface.
        surface: Surface,
        /// Action or built-in to remove.
        placed: Placed,
    },
    /// Move `placed` within `surface` (resolved against the live list so queued
    /// moves never undo each other).
    Move {
        /// Target surface.
        surface: Surface,
        /// Item being moved.
        placed: Placed,
        /// Relative step or target index.
        to: MoveTo,
    },
    /// Reset `surface` back to its default list.
    Reset(Surface),
    /// Drag-and-drop `dragged` onto `target` on `surface` to create a group or
    /// add `dragged` into an existing group.
    Group {
        /// Target surface.
        surface: Surface,
        /// Row dropped onto.
        target: Placed,
        /// Row dragged.
        dragged: Placed,
    },
    /// Unpack `group_id`'s items back onto `surface`.
    Ungroup {
        /// Target surface.
        surface: Surface,
        /// Group handle.
        group_id: String,
    },
}

/// What goes on once the draft may be left.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// Nothing: the form closes.
    Nothing,
    /// Another snippet draft.
    Draft(Start),
    /// Another quick action draft.
    QuickActionDraft(QuickStart),
    /// Switch the surface tab in Settings → Quick actions.
    QuickActionSurface(Surface),
    /// Carry out an immediate quick-action surface list operation.
    QuickActionOp(QuickOp),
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
        if self.snippets.is_writing() || self.quick_actions.is_writing() {
            let replaced = self.snippets.waiting.replace(next);
            self.drop_next(replaced);
            return true;
        }
        let dirty_snippet = self.snippets.draft.as_ref().is_some_and(Draft::is_changed);
        let dirty_quick = self.quick_actions.draft.as_ref().is_some_and(QuickActionDraft::is_changed);
        if dirty_snippet || dirty_quick {
            self.ask_about_draft(next);
            return true;
        }
        self.snippets.draft = None;
        self.quick_actions.draft = None;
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
        let text: crate::language::Said = if let Some(what) = self.dirty_quick_draft_words() {
            let then = if next == Next::Quit { " and quit" } else { "" };
            crate::language::Said::AsSent(format!("Discard {what}{then}?"))
        } else {
            let editing = self.snippets.draft.as_ref().and_then(Draft::editing);
            match (editing.map(|snippet| Theirs::name(&snippet.name)), next == Next::Quit) {
                (Some(name), false) => says::discard_changes(name),
                (Some(name), true) => says::discard_changes_and_quit(name),
                (None, false) => says::discard_new(),
                (None, true) => says::discard_new_and_quit(),
            }
            .into()
        };
        let prompt = Prompt {
            text,
            confirm: files::discard().into(),
            dimmed: None,
            action: Asked::DiscardDraft(next),
            pane: None,
        };
        self.change_view(window, |w| w.prompt = Some(prompt));
        self.version += 1;
    }

    fn dirty_quick_draft_words(&self) -> Option<String> {
        let draft = self.quick_actions.draft.as_ref().filter(|d| d.is_changed())?;
        Some(match &draft.editing {
            Some(action) => format!("the changes to `{}`", action.definition.label),
            None => "the new quick action".into(),
        })
    }

    /// The question about the draft was answered: `yes` lets it go and goes
    /// on with `next`.
    pub(in super::super) fn answer_draft(&mut self, next: Next, yes: bool) {
        if !yes {
            self.drop_next(Some(next));
            return;
        }
        self.snippets.draft = None;
        self.quick_actions.draft = None;
        self.go_on(next);
    }

    /// What waited for the draft or for a change, done now.
    pub(in super::super) fn go_on(&mut self, next: Next) {
        match next {
            Next::Nothing => {}
            Next::Draft(start) => self.start_draft(start),
            Next::QuickActionDraft(start) => self.start_quick_action_draft(start),
            Next::QuickActionSurface(surface) => self.select_quick_action_surface(surface),
            Next::QuickActionOp(op) => self.quick_action_op(op),
            Next::Section(section) => self.show_section(section),
            other => self.go_on_window(other),
        }
    }

    fn go_on_window(&mut self, next: Next) {
        match next {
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
            Next::Quit if !self.handover_holds_quit() => {
                self.snippets.quit = Some(true);
            }
            _ => {}
        }
    }

    /// The change couldn't be written: what waited for it is dropped, and
    /// where it did, Settings comes forward to say so.
    pub(in super::super) fn stay_with_the_draft(&mut self, waiting: Option<Next>) {
        if waiting.is_some() {
            self.open_settings();
        }
        self.drop_next(waiting);
    }

    pub(in super::super) fn take_waiting_after_draft(&mut self) -> Option<Next> {
        self.snippets.waiting.take()
    }

    pub(in super::super) fn restore_waiting_after_draft(&mut self, next: Next) {
        if self.snippets.waiting.is_none() {
            self.snippets.waiting = Some(next);
        }
    }

    fn drop_next(&mut self, next: Option<Next>) {
        if next == Some(Next::Quit) {
            self.snippets.quit = Some(false);
        }
    }
}
