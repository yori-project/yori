//! What the Share dialog's controls do (the
//! dialog itself is `model::share`). Every change is the daemon's to make
//! (D3): the dialog asks the session's machine, through the client this
//! app keeps of it, and says what it answered. It opens only where
//! this home is an Owner of the session's machine, as the workspace knows
//! it from that machine's grant, which the daemon checks anyway.

mod invite;
mod join_from;
mod people;
mod questions;
#[cfg(test)]
mod tests;

use super::super::machines::{Kind, MachineId, Reach};
use super::super::share::{self, Changed, Invitation, Removing, Share, ShareEffect, ShareNotice, Works};
use super::{Effect, Workspace};
use std::time::{Instant, SystemTime};
use yori_client::SessionId;

impl Workspace {
    /// `session.share` (⌘S, the pane bar's invite button): the Share dialog
    /// of the focused pane's session, for an Owner of its machine only;
    /// anyone else is told so in the footer without asking.
    pub(super) fn share_focused(&mut self) -> Result<(), String> {
        let pane = self.layout.focused().and_then(|p| self.panes.get(&p)).ok_or("there's no session to share here")?;
        let session = pane.session.clone().ok_or("this pane's terminal has no session to share")?;
        let (machine, id) = (pane.machine.clone(), pane.id);
        let result = self.open_share(&machine, &session);
        // Refused: said whole in the pane, where there is room for it, and
        // shorter in the footer, which is narrow.
        if let Err(why) = &result {
            self.say_short(why.clone(), "owners only".into());
            if let Some(p) = self.panes.get_mut(&id) {
                p.announce(why.clone(), false);
            }
        }
        result
    }

    /// The dialog of `session` on `machine` (a pane's bar, or a join to ask
    /// about): refused, saying why, where this home isn't an Owner there.
    pub fn open_share(&mut self, machine: &MachineId, session: &SessionId) -> Result<(), String> {
        let m = self.machines.get(machine).ok_or("that machine isn't known here")?;
        if matches!(m.kind, Kind::Shared(_)) {
            return Err(format!("only an owner of {} shares its sessions", m.name));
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
        self.win_mut().share = Some(share);
        // Told when who has access changes there, where it says so.
        self.effects.push(Effect::Share(ShareEffect::Hear { machine: machine.clone() }));
        self.share_read_now();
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

    /// `machine` was reached, by a client new since the dialog last heard
    /// it: an open dialog for one of its sessions hears who has access
    /// changing there from now, and reads it once (opened while it wasn't
    /// reached, neither could happen then).
    pub(super) fn share_reached(&mut self, machine: &MachineId) {
        if !self.win().share.as_ref().is_some_and(|s| &s.machine == machine) {
            return;
        }
        self.effects.push(Effect::Share(ShareEffect::Hear { machine: machine.clone() }));
        self.share_read_now();
    }

    /// Whether the dialog's machine can be asked now: why not, if it can't.
    pub fn share_unreachable(&self) -> Option<String> {
        let share = self.win().share.as_ref()?;
        let m = self.machines.get(&share.machine)?;
        match &m.reach {
            Reach::Local | Reach::Online { .. } => None,
            Reach::NotAnswering => Some(format!("{} isn't answering: sharing waits until it does", m.name)),
            _ => Some(format!("{} can't be reached now: sharing waits until it can", m.name)),
        }
    }

    /// Read who has access now, if the machine can be asked.
    fn share_read_now(&mut self) {
        if self.share_unreachable().is_some() {
            return;
        }
        let Some(share) = self.win_mut().share.as_mut() else { return };
        // One read at a time: a newer one waits for it, so an older answer
        // never lands after a newer one.
        if share.reading {
            share.read_again = true;
            return;
        }
        share.reading = true;
        share.read_again = false;
        share.read_at = Some(Instant::now());
        let machine = share.machine.clone();
        self.effects.push(Effect::Share(ShareEffect::Read { machine }));
    }

    /// Read who has access again: now, or once [`share::READ_EVERY`] has
    /// passed since the last read (at most once a second).
    fn share_read_soon(&mut self) {
        let Some(share) = self.win_mut().share.as_mut() else { return };
        if share.read_due(Instant::now()) {
            self.share_read_now();
        } else {
            share.read_again = true;
        }
    }

    /// A read held back for its second, if it's due: when the next is (for
    /// the window's timer), else nothing to wake for.
    pub fn share_turn(&mut self, now: Instant) -> Option<Instant> {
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
        let answerable = answerable.filter(|at| *at > now);
        let read = match (share.read_again, share.read_due(now)) {
            (false, _) => None,
            (true, true) => {
                self.share_read_now();
                None
            }
            (true, false) => share.read_at.map(|at| at + share::READ_EVERY),
        };
        [answerable, read].into_iter().flatten().min()
    }

    /// Whether the person is busy with something over the window (Jump
    /// anywhere, a card, a question, a menu, a field being typed in): a
    /// join waits rather than open its dialog over it.
    fn overlay_busy(&self) -> bool {
        self.win().jump.is_some()
            || self.win().ssh_card.is_some()
            || self.connect.open
            || self.win().prompt.is_some()
            || self.win().new_tab_menu.is_some()
            || self.win().switcher.is_some()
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

    /// What came back for the dialog.
    pub fn on_share(&mut self, notice: ShareNotice) {
        match notice {
            ShareNotice::Invited { ask, machine, result } => self.on_invited(ask, machine, result),
            ShareNotice::Invitation { ask, event } => self.on_invitation(ask, event),
            ShareNotice::Relay { machine, address } => self.on_share_relay(&machine, address),
            // Who has access changed there: read again.
            ShareNotice::AccessChanged { machine } => {
                if self.win().share.as_ref().is_some_and(|s| s.machine == machine) {
                    self.share_read_soon();
                }
            }
            ShareNotice::Read { machine, result } => {
                let Some(share) = self.win_mut().share.as_mut().filter(|s| s.machine == machine) else { return };
                share.reading = false;
                match result {
                    Ok(access) => share.access = Some(access),
                    Err(why) => share.said = Some(why),
                }
                if share.read_again {
                    self.share_read_soon();
                }
            }
            ShareNotice::Changed { machine, what, result } => {
                let Some(share) = self.win_mut().share.as_mut().filter(|s| s.machine == machine) else {
                    if let Err(why) = result {
                        self.say(why);
                    }
                    return;
                };
                let who = match &what {
                    Changed::Role { who } | Changed::Removed { who, .. } => Some(*who),
                    Changed::Revoked { .. } => None,
                };
                share.busy.retain(|b| Some(*b) != who);
                match (result, what) {
                    (Ok(()), Changed::Removed { name, .. }) => {
                        share.said = Some(format!("{name} was removed from {}", share.session_name))
                    }
                    (Ok(()), _) => {}
                    (Err(why), _) => share.said = Some(why),
                }
                self.share_read_now();
            }
            ShareNotice::Previewed { machine, who, result } => {
                let Some(share) = self.win_mut().share.as_mut().filter(|s| s.machine == machine) else { return };
                share.busy.retain(|b| *b != who);
                match result {
                    Ok(preview) => {
                        share.removing = Some(Removing { who: who.to_string(), preview });
                        share.said = None;
                    }
                    Err(why) => share.said = Some(why),
                }
            }
        }
    }

    /// The dialog's code and its line, while one is shown.
    pub fn share_code(&self) -> Option<&Invitation> {
        let ask = self.win().share.as_ref()?.code?;
        self.invitations.get(&ask)
    }
}
