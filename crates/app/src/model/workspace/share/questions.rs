//! The joins this app is asked about: one asked at a time, the rest
//! waiting, and the answer.

use super::super::super::share::{Question, ShareEffect, Told};
use super::super::{Effect, Workspace};
use crate::language::Theirs;
use crate::language::messages::sharing;
use crate::language::messages::words;
use std::time::Instant;

impl Workspace {
    /// Questions about invitation `ask` (only about `join`, if given) are
    /// asked no more: the join ended, or the invite went.
    pub(super) fn share_drop_questions(&mut self, ask: u64, join: Option<yori_client::JoinId>) {
        let matches = |q: &Question| q.ask == ask && join.is_none_or(|j| q.join == j);
        self.pending_questions.retain(|q| !matches(q));
        if let Some(share) = self.win_mut().share.as_mut()
            && share.question.as_ref().is_some_and(matches)
        {
            share.question = None;
        }
    }

    /// The line the dialog's code is for, to copy.
    pub fn share_line(&self) -> Option<String> {
        let ask = self.win().share.as_ref()?.code?;
        self.invitations.get(&ask).map(|i| i.line.clone())
    }

    /// "Let in" or "Refuse" (Escape refuses).
    pub fn share_answer(&mut self, yes: bool) {
        let Some(share) = self.win_mut().share.as_mut() else { return };
        let Some(q) = share.question.take() else { return };
        // Answered: nothing else of it waits.
        self.pending_questions.retain(|p| (p.ask, p.join) != (q.ask, q.join));
        let Some(share) = self.win_mut().share.as_mut() else { return };
        if !yes {
            share.said = Some(Told::Refused(sharing::not_let_in(Theirs::name(&q.name)).into()));
        }
        self.effects.push(Effect::Share(ShareEffect::Confirm { ask: q.ask, join: q.join, yes }));
        self.share_next_question();
    }

    /// The next join waiting to be asked about, if any, in its own dialog.
    fn share_next_question(&mut self) {
        if self.pending_questions.is_empty() {
            return;
        }
        let q = self.pending_questions.remove(0);
        self.share_ask(q);
    }

    /// Ask about `q`: in its session's dialog, opened over the window
    /// if nothing is open over it. While the person is busy (another
    /// session's dialog, Jump anywhere, a card, a field, another question)
    /// it waits, and the footer says who wants to join where; it is asked
    /// once nothing is open, or when that session's dialog is opened.
    pub(super) fn share_ask(&mut self, mut q: Question) {
        let Some(i) = self.invitations.get(&q.ask) else { return };
        let (machine, session) = (i.machine.clone(), i.session.clone());
        let session_name = self
            .sessions_of(&machine)
            .iter()
            .find(|s| s.id == session)
            .map(|s| s.name.clone())
            .or_else(|| i.invite.session_name.clone())
            .unwrap_or_else(|| session.as_str().to_string());
        let its_own = self.win().share.as_ref().is_some_and(|s| s.machine == machine && s.session == session);
        let free = match &self.win().share {
            Some(s) => its_own && s.question.is_none() && s.removing.is_none(),
            None => !self.overlay_busy(),
        };
        if !free {
            self.say_short(
                sharing::wants_to_join(Theirs::name(&q.name), Theirs::name(&session_name)),
                words::joined(Theirs::name(&q.name), Theirs::name(&session_name)),
            );
            self.pending_questions.push(q);
            return;
        }
        if !its_own && self.open_share(&machine, &session).is_err() {
            // No longer an owner there: refused, as the daemon would.
            self.effects.push(Effect::Share(ShareEffect::Confirm { ask: q.ask, join: q.join, yes: false }));
            return;
        }
        q.shown_at = Some(Instant::now());
        q.deferred = false;
        if let Some(share) = self.win_mut().share.as_mut() {
            share.question = Some(q);
            // The question is at the top: in view.
            share.scroll = 0.0;
        }
    }
}
