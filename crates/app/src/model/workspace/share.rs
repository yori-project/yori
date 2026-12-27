//! What the Share dialog's controls do (the
//! dialog itself is `model::share`). Every change is the daemon's to make
//! (D3): the dialog asks the session's machine, through the client this
//! app keeps of it, and says what it answered. It opens only where
//! this home is an Owner of the session's machine, as the workspace knows
//! it from that machine's grant, which the daemon checks anyway.

mod access;
mod invite;
mod join_from;
mod people;
mod questions;
#[cfg(test)]
mod tests;

use super::super::layout::WindowId;
use super::super::machines::{Kind, MachineId, Unreachable};
use super::super::share::{self, Asker, Changed, Invitation, Removing, Share, ShareEffect, ShareNotice, Told, Works};
use super::{Effect, Workspace};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{refusals, sharing};
use std::time::{Instant, SystemTime};
use yori_client::SessionId;

impl Workspace {
    /// `session.share` (⌘S, the pane bar's invite button): the Share dialog
    /// of the focused pane's session, for an Owner of its machine only;
    /// anyone else is told so in the footer without asking.
    pub(super) fn share_focused(&mut self) -> Result<(), Said> {
        let pane = self.layout.focused().and_then(|p| self.panes.get(&p)).ok_or_else(refusals::nothing_to_share)?;
        let session = pane.session.clone().ok_or_else(refusals::nothing_to_share)?;
        let (machine, id) = (pane.machine.clone(), pane.id);
        let result = self.open_share(&machine, &session);
        // Refused: said whole in the pane, where there is room for it, and
        // shorter in the footer, which is narrow.
        if let Err(why) = &result {
            self.say_short(why.clone(), refusals::owners_only());
            if let Some(p) = self.panes.get_mut(&id) {
                p.announce(why.clone());
            }
        }
        result
    }

    /// The dialog of `session` on `machine` (a pane's bar, or a join to ask
    /// about): refused, saying why, where this home isn't an Owner there.
    pub fn open_share(&mut self, machine: &MachineId, session: &SessionId) -> Result<(), Said> {
        let m = self.machines.get(machine).ok_or_else(refusals::machine_unknown)?;
        if matches!(m.kind, Kind::Shared(_)) {
            return Err(refusals::only_owner_shares(Theirs::name(&m.name)).into());
        }
        let machine_name = m.name.clone();
        if self.win().share.as_ref().is_some_and(|s| &s.machine == machine && &s.session == session) {
            return Ok(());
        }
        let session_name = self
            .sessions_of(machine)
            .iter()
            .find(|s| &s.id == session)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| session.as_str().to_string());
        let mut share = Share::new(machine.clone(), machine_name, session.clone(), session_name);
        self.share_show_code_made(&mut share);
        // A join waiting for this session is asked about now.
        let waiting = self
            .pending_questions
            .iter()
            .position(|q| self.invitations.get(&q.ask).is_some_and(|i| &i.machine == machine && &i.session == session));
        share.question = waiting.map(|i| {
            let mut q = self.pending_questions.remove(i);
            q.shown_at = Some(Instant::now());
            q.deferred = false;
            q
        });
        self.win_mut().jump = None;
        self.win_mut().new_tab_menu = None;
        self.win_mut().ssh_card = None;
        self.win_mut().switcher = None;
        self.win_mut().person_card = None;
        self.win_mut().share = Some(share);
        // Who has access there is read, and heard as it changes, from the
        // next turn ([`Workspace::access_turn`]).
        Ok(())
    }

    /// A code this app made for `share`'s session and waits on, shown
    /// again with the choices it was made with; a code for anywhere reads
    /// the machine's home relay again, for the line under the choice.
    fn share_show_code_made(&mut self, share: &mut Share) {
        let Some((ask, i)) =
            self.invitations.iter().rev().find(|(_, i)| i.machine == share.machine && i.session == share.session)
        else {
            return;
        };
        share.code = Some(*ask);
        share.role = i.invite.role;
        share.works = if i.invite.expires.duration_since(SystemTime::now()).is_ok_and(|d| d.as_secs() > 600) {
            Works::OneHour
        } else {
            Works::TenMinutes
        };
        if i.invite.anywhere.is_some() {
            share.from = yori_client::JoinFrom::Anywhere;
            self.effects.push(Effect::Share(ShareEffect::ReadRelay { machine: share.machine.clone() }));
        }
    }

    /// Whether the dialog's machine can be asked now: why not, if it can't.
    pub fn share_unreachable(&self) -> Option<Said> {
        let share = self.win().share.as_ref()?;
        let m = self.machines.get(&share.machine)?;
        let name = Theirs::name(&m.name);
        Some(match Unreachable::of(&m.reach)? {
            Unreachable::NotAnswering => sharing::waits_answer(name).into(),
            Unreachable::NotReached => sharing::waits_reach(name).into(),
        })
    }

    /// Read who has access to the dialog's machine now, if it can be asked.
    fn share_read_now(&mut self) {
        if let Some(machine) = self.win().share.as_ref().map(|s| s.machine.clone()) {
            self.access_read_now(&machine);
        }
    }

    /// Read who has access to the dialog's machine again: now, or once
    /// [`share::READ_EVERY`] has passed since the last read.
    fn share_read_soon(&mut self) {
        if let Some(machine) = self.win().share.as_ref().map(|s| s.machine.clone()) {
            self.access_read_soon(&machine);
        }
    }

    /// A join waiting asked about once nothing is open, person cards whose
    /// buttons went back to showing, and who has access read for every
    /// dialog and card that wants it: when the next thing is due (for the
    /// window's timer), else nothing to wake for.
    pub fn share_turn(&mut self, now: Instant) -> Option<Instant> {
        self.person_card_turn();
        let access = self.access_turn(now);
        let question = self.question_turn(now);
        [access, question].into_iter().flatten().min()
    }

    /// A join waiting asked about once nothing is open, and when its
    /// buttons take a click.
    fn question_turn(&mut self, now: Instant) -> Option<Instant> {
        // A join waiting while something else was open is asked about once
        // nothing is: never over what the person is doing.
        if self.win().share.is_none()
            && !self.overlay_busy()
            && let Some(i) = self.pending_questions.iter().position(|q| !q.deferred)
        {
            let q = self.pending_questions.remove(i);
            self.share_ask(q);
        }
        let share = self.win().share.as_ref()?;
        // Its buttons take a click a moment after it shows: a frame then.
        let answerable = share.question.as_ref().and_then(|q| q.shown_at).map(|at| at + share::ANSWER_AFTER);
        answerable.filter(|at| *at > now)
    }

    /// Whether the person is busy with something over the window (Jump
    /// anywhere, a card, a person card, a question, a menu, a field being
    /// typed in): a join waits rather than open its dialog over it.
    pub(super) fn overlay_busy(&self) -> bool {
        self.win().jump.is_some()
            || self.win().ssh_card.is_some()
            || self.connect.open
            || self.win().prompt.is_some()
            || self.win().new_tab_menu.is_some()
            || self.win().switcher.is_some()
            || self.win().person_card.is_some()
            || self.machine_settings.typing.is_some()
    }

    /// Close the dialog: Escape, its close button, a click outside. With a
    /// join asked about, Escape refuses it instead.
    pub fn share_escape(&mut self) {
        if self.win().share.as_ref().is_some_and(|s| s.question.is_some()) {
            self.share_answer(false);
            return;
        }
        if let Some(share) = self.win_mut().share.as_mut()
            && share.removing.take().is_some()
        {
            return;
        }
        self.win_mut().share = None;
    }

    /// The dialog's close button, or a click outside it: closed, a question
    /// left waiting for the next time it opens (nothing answers it but a
    /// person's click).
    pub fn share_close(&mut self) {
        if let Some(mut q) = self.win_mut().share.as_mut().and_then(|s| s.question.take()) {
            q.deferred = true;
            self.pending_questions.insert(0, q);
        }
        self.win_mut().share = None;
    }

    /// What came back for the dialog or a person card.
    pub fn on_share(&mut self, notice: ShareNotice) {
        match notice {
            ShareNotice::Invited { ask, by, machine, result } => self.on_invited((ask, by), machine, result),
            ShareNotice::Invitation { ask, event } => self.on_invitation(ask, event),
            ShareNotice::Relay { machine, address } => self.on_share_relay(&machine, address),
            // Who has access changed there: read again.
            ShareNotice::AccessChanged { machine } => self.access_read_soon(&machine),
            ShareNotice::Read { machine, read, result } => self.on_access_read(&machine, read, result),
            ShareNotice::Revoked { machine, by, result } => self.on_revoked(by, &machine, result),
            ShareNotice::Changed { machine, what, by: Asker::Dialog { window, ask }, result } => {
                self.on_dialog_changed((window, ask), &machine, what, result)
            }
            ShareNotice::Previewed { by: Asker::Dialog { window, ask }, result, .. } => {
                self.on_dialog_previewed((window, ask), result)
            }
            ShareNotice::Changed { machine, what, by: Asker::Card { window, ask }, result } => {
                self.on_card_changed(window, ask, &machine, what, result)
            }
            ShareNotice::Previewed { by: Asker::Card { window, ask }, result, .. } => {
                self.on_card_previewed(window, ask, result)
            }
        }
    }

    /// An invite the dialog of `window` took away was, or why not: said in
    /// it while it is open on that machine, else in the footer.
    fn on_revoked(&mut self, window: WindowId, machine: &MachineId, result: Result<(), Said>) {
        let dialog = self.dialog_of(window).filter(|s| &s.machine == machine);
        match (dialog, result) {
            (_, Ok(())) => {}
            (Some(share), Err(why)) => share.said = Some(Told::Refused(why)),
            (None, Err(why)) => self.say_in(window, why),
        }
        self.access_read_now(machine);
    }

    /// A change the dialog of `window` asked for (`ask`) was made, or
    /// refused: said in it while it waits on that ask, else in the footer.
    fn on_dialog_changed(
        &mut self,
        (window, ask): (WindowId, u64),
        machine: &MachineId,
        what: Changed,
        result: Result<(), Said>,
    ) {
        let Some(share) = self.dialog_of(window).filter(|s| s.waits_on(ask)) else {
            if let Err(why) = result {
                self.say_in(window, why);
            }
            return;
        };
        share.busy.retain(|(_, a)| *a != ask);
        match (result, what) {
            (Ok(()), Changed::Removed { name, .. }) => {
                let session = Theirs::name(&share.session_name);
                share.said = Some(Told::Happened(sharing::was_removed(Theirs::name(name), session).into()))
            }
            (Ok(()), _) => {}
            (Err(why), _) => share.said = Some(Told::Refused(why)),
        }
        self.access_read_now(machine);
    }

    /// What removing someone would end, as the dialog of `window` asked
    /// (`ask`): nothing once it no longer waits on that ask.
    fn on_dialog_previewed(&mut self, (window, ask): (WindowId, u64), result: Result<yori_client::Untrusting, Said>) {
        let Some(share) = self.dialog_of(window).filter(|s| s.waits_on(ask)) else { return };
        share.busy.retain(|(_, a)| *a != ask);
        match result {
            Ok(preview) => {
                share.removing = Some(Removing { who: preview.fingerprint.to_string(), preview });
                share.said = None;
            }
            Err(why) => share.said = Some(Told::Refused(why)),
        }
    }

    /// The Share dialog of `window`, open or not, in front or not.
    pub(super) fn dialog_of(&mut self, window: WindowId) -> Option<&mut Share> {
        self.windows.get_mut(&window)?.share.as_mut()
    }

    /// The dialog's code and its line, while one is shown.
    pub fn share_code(&self) -> Option<&Invitation> {
        let ask = self.win().share.as_ref()?.code?;
        self.invitations.get(&ask)
    }
}
