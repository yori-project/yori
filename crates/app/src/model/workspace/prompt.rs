//! The questions the window asks before something that can't be undone:
//! the [`Prompt`] shown, what it does once answered ([`Asked`]), the commands
//! that ask, and the answer.

use super::super::layout::PaneId;
use super::super::machines::MachineId;
use super::super::pane::Status;
use super::Workspace;
use super::changes;
use super::effect::Effect;
use super::machine_settings::{Foot, Question, foot};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::machines;
use crate::language::messages::refusals;
use crate::model::machines::SessionView;
use yori_client::SessionId;

/// A question the window asks before something that can't be undone.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    /// What will happen, in plain words.
    pub text: Said,
    /// The button that does it.
    pub confirm: Said,
    /// Why its confirm is dimmed and does nothing now ("studio isn't
    /// answering"), if it is.
    pub dimmed: Option<Said>,
    /// What it does.
    pub action: Asked,
    /// The pane it's asked in; `None` for one asked from the sidebar,
    /// which is asked over the panes.
    pub pane: Option<PaneId>,
}

/// What a [`Prompt`] does once answered yes.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// End terminals someone else may be on (closing a pane or a tab, or
    /// End terminal), naming who: its words follow the listing.
    EndWatched(super::end_question::Watched),
    /// Leave a session shared with this home, and forget its machine if it
    /// gives this home nothing else; or forget a machine that no
    /// longer trusts this one.
    Forget {
        /// The machine.
        machine: MachineId,
        /// The session to leave.
        leave: Option<SessionId>,
        /// Whether the machine is forgotten too.
        forget: bool,
    },
    /// Switch a repository's branch, told first what
    /// comes along.
    Switch(changes::Switch),
    /// Run a git menu action that can't be undone (Drop).
    Git(PaneId, yori_client::git::action::Action),
    /// Download the font the language chosen needs.
    LanguageFont,
    /// Close this window and its tabs, terminals ending.
    CloseWindow(super::super::layout::WindowId),
    /// Discard a file's or a hunk's not-staged changes in a changes view.
    Discard {
        /// The view.
        pane: PaneId,
        /// What, as its read offered it.
        discard: yori_client::git::Discard,
    },
    /// Let the snippet being written go, then go on with what would leave it.
    DiscardDraft(super::AfterDraft),
    /// Discard open unsaved handover brief(s) and quit.
    DiscardHandoverQuit,
    /// Discard an unsaved handover brief on a window and continue closing it.
    DiscardHandoverWindow(super::super::layout::WindowId),
    /// Delete a snippet, as it was when asked.
    DeleteSnippet(crate::model::snippets::Snippet),
    /// Delete a quick action, as it was when asked.
    DeleteQuickAction(crate::model::quick_actions::Action),
    /// Confirm a destructive or conflict action on an edited viewer tab.
    Viewer(ViewerAsked),
    /// Write a copy of a layout over the one of its name.
    ReplaceLayout(Box<super::layout_copies::Copy>),
    /// Open a visible terminal on `machine` running the verified TailRemote installer.
    InstallTailRemote {
        /// The owned machine to install TailRemote on.
        machine: MachineId,
    },
    /// Delete a file or folder on `machine` after confirmation (M5w).
    DeleteEntry {
        /// The owned machine.
        machine: MachineId,
        /// The tree path to delete.
        path: String,
        /// Whether the target is a folder (deleted recursively).
        is_folder: bool,
    },
}

/// Confirmed action for an inline file editor prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerAsked {
    /// Close an editor tab, discarding its unsaved changes.
    Close(PaneId),
    /// Reload an editor tab from disk, discarding its unsaved changes.
    Reload(PaneId),
    /// Overwrite a file on disk after it changed since being read.
    Overwrite(PaneId),
}

impl Workspace {
    pub(super) fn ask_to_end(&mut self) -> Result<(), Said> {
        let Some(pane) = self.keyboard_pane().and_then(|p| self.panes.get(&p)) else {
            return Err(refusals::no_terminal().into());
        };
        if pane.terminal.is_none() {
            return Err(refusals::no_terminal().into());
        }
        match pane.status {
            Status::Live | Status::Unreachable | Status::Attaching | Status::Reconnecting => {}
            _ => return Err(refusals::already_ended().into()),
        }
        let pane = pane.id;
        self.ask_to_end_in(pane);
        Ok(())
    }

    /// `machine.remove` (any machine; before it, only one
    /// that no longer trusts this one, the sidebar's "Remove…"): asks
    /// first, saying what it ends. A machine that only shares sessions with
    /// this home is left, not removed (`session.leave`, or its card's
    /// "Leave…"), unless it isn't connected: then this home can only stop
    /// reaching it, its access there staying.
    pub(super) fn ask_to_remove(&mut self, id: &MachineId) -> Result<(), Said> {
        let m = self.machines.get(id).ok_or(refusals::no_longer_dialed())?;
        if id == self.machines.local_id() {
            return Err(refusals::not_this_machine().into());
        }
        let question = match foot(m) {
            Foot::Remove => Question::Remove,
            Foot::LeaveOrRemoveAnyway => Question::RemoveAnyway,
            Foot::Leave => {
                return Err(refusals::leave_first(Theirs::name(&m.name), Theirs::id("session.leave")).into());
            }
        };
        let text = self.card_question(id, question).ok_or_else(refusals::no_longer_dialed)?;
        self.win_mut().prompt = Some(Prompt {
            dimmed: None,
            text,
            confirm: question.confirm().into(),
            action: Asked::Forget { machine: id.clone(), leave: None, forget: true },
            pane: None,
        });
        Ok(())
    }

    /// "Leave" on a session shared with this home: leaves it, and
    /// forgets its machine if it gives this home nothing else, saying so first.
    pub(super) fn ask_to_leave(&mut self, id: &MachineId, session: &str) -> Result<(), Said> {
        let m = self.machines.get(id).ok_or(refusals::no_longer_dialed())?;
        let rows = m.shared_sessions();
        let Some(row) = rows.iter().find(|r| r.session.as_str() == session) else {
            return Err(refusals::not_shared(Theirs::name(&m.name), Theirs::id(session)).into());
        };
        let forget = rows.len() == 1;
        let name = Theirs::name(&m.name);
        let leave = machines::leave_question(Theirs::name(&row.name), name.clone());
        let text = if forget { machines::leave_and_forget(leave, name, machines::chats_deleted()) } else { leave };
        self.win_mut().prompt = Some(Prompt {
            dimmed: None,
            text: text.into(),
            confirm: Question::Leave.confirm().into(),
            action: Asked::Forget { machine: id.clone(), leave: Some(row.session.clone()), forget },
            pane: None,
        });
        Ok(())
    }

    /// Answer the question asked: `yes` does it.
    pub fn answer(&mut self, yes: bool) {
        let Some(prompt) = self.win_mut().prompt.take() else { return };
        if prompt.action == Asked::LanguageFont {
            return self.answer_language_font(yes);
        }
        if !yes {
            match prompt.action {
                Asked::DiscardDraft(next) => self.answer_draft(next, false),
                Asked::DiscardHandoverQuit => self.answer_handover_quit(false),
                _ => {}
            }
            return;
        }
        // A dimmed confirm does nothing: the question stays.
        if prompt.dimmed.is_some() {
            self.win_mut().prompt = Some(prompt);
            return;
        }
        self.apply_asked(prompt.action);
    }

    fn apply_asked(&mut self, action: Asked) {
        match action {
            Asked::EndWatched(watched) => self.confirm_end(watched),
            Asked::Forget { machine, leave, forget } => self.answer_forget(machine, leave, forget),
            Asked::Switch(switch) => self.run_switch(switch),
            Asked::Git(pane, action) => self.run_asked_action(pane, action),
            Asked::Discard { pane, discard } => self.run_discard(pane, discard),
            Asked::CloseWindow(window) => self.answer_close_window(window),
            other => self.apply_editor_or_draft_asked(other),
        }
    }

    fn apply_editor_or_draft_asked(&mut self, action: Asked) {
        match action {
            // Answered already, a no counting too.
            Asked::LanguageFont => {}
            Asked::DiscardDraft(next) => self.answer_draft(next, true),
            Asked::DiscardHandoverQuit => self.answer_handover_quit(true),
            Asked::DiscardHandoverWindow(window) => self.answer_handover_window(window),
            Asked::DeleteSnippet(snippet) => self.delete_snippet(snippet),
            Asked::ReplaceLayout(copy) => self.write_copy(*copy),
            Asked::DeleteQuickAction(action) => self.delete_quick_action(action),
            Asked::Viewer(action) => self.answer_viewer(action),
            Asked::InstallTailRemote { machine } => self.run_tailremote_install(machine),
            Asked::DeleteEntry { machine, path, is_folder } => self.run_delete_entry(machine, path, is_folder),
            _ => unreachable!("only non-pane prompts reach apply_editor_or_draft_asked"),
        }
    }

    fn answer_forget(&mut self, machine: MachineId, leave: Option<SessionId>, forget: bool) {
        // Its tabs go from this strip first (their terminals keep
        // running there); the structures there are left as they are.
        self.hide_tabs_of(&machine, leave.as_ref().filter(|_| !forget));
        // Leaving is the forgetting's to do: drop the plain `Leave`
        // closing its last pane asked for.
        self.effects.retain(|e| !matches!(e, Effect::Leave { machine: m, .. } if *m == machine));
        self.effects.push(Effect::Forget { machine, leave: leave.into_iter().collect(), forget });
    }

    fn answer_close_window(&mut self, window: super::super::layout::WindowId) {
        // A snippet or handover brief begun since this was asked.
        if self.has_settings(window) && self.draft_holds(super::AfterDraft::CloseWindow(window)) {
            return;
        }
        if self.handover_holds_window_close(window) {
            return;
        }
        if let Err(why) = self.close_window_now(window) {
            self.say(why);
        }
    }

    fn answer_viewer(&mut self, action: ViewerAsked) {
        match action {
            ViewerAsked::Close(pane) => self.close_viewer(pane),
            ViewerAsked::Reload(pane) => self.force_reload_viewer(pane),
            ViewerAsked::Overwrite(pane) => {
                if let Err(why) = self.save_viewer(pane, true) {
                    self.say(why);
                }
            }
        }
    }

    /// The session `id` on `machine`, or, with no machine named, on this
    /// machine, else on the one machine that lists it (an id on several is
    /// refused, never picked).
    pub(super) fn find_session(&self, id: &str, machine: Option<&MachineId>) -> Result<(MachineId, SessionView), Said> {
        let on = |m: &MachineId| self.sessions_of(m).iter().find(|s| s.id.as_str() == id).cloned();
        if let Some(m) = machine {
            return on(m).map(|s| (m.clone(), s)).ok_or_else(|| refusals::no_such_session(Theirs::id(id)).into());
        }
        let local = self.machines.local_id().clone();
        if let Some(s) = on(&local) {
            return Ok((local, s));
        }
        let found: Vec<(MachineId, SessionView)> =
            self.machines.list.iter().filter_map(|m| on(&m.id).map(|s| (m.id.clone(), s))).collect();
        match found.len() {
            0 => Err(refusals::no_such_session(Theirs::id(id)).into()),
            1 => Ok(found.into_iter().next().expect("one")),
            _ => Err(refusals::which_sessions_machine(Theirs::id(id)).into()),
        }
    }
}
