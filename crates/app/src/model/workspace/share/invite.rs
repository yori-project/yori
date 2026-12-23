//! Making an invite in the Share dialog: the role and what it
//! works on chosen, the code asked of the session's machine, copied, revoked,
//! and what the machine says of it as it is used.

use super::super::super::layout::WindowId;
use super::super::super::machines::{Kind, MachineId};
use super::super::super::share::{self, Copied, Invitation, Question, Share, ShareEffect, Works};
use super::super::{Effect, Workspace};
use crate::language::Said;
use yori_client::{InviteEnd, InviteEvent, Role, SessionId};

impl Workspace {
    /// "They can" chosen: a code shown is taken away, as its choice
    /// no longer holds.
    pub fn share_choose_role(&mut self, role: Role) {
        let Some(share) = self.win_mut().share.as_mut().filter(|s| s.making.is_none() && s.role != role) else {
            return;
        };
        share.role = role;
        self.share_take_code_away();
    }

    /// "Invite works for" chosen, as [`Workspace::share_choose_role`].
    pub fn share_choose_works(&mut self, works: Works) {
        let Some(share) = self.win_mut().share.as_mut().filter(|s| s.making.is_none() && s.works != works) else {
            return;
        };
        share.works = works;
        self.share_take_code_away();
    }

    /// The code shown taken away (`InviteRemove`), and its invitation no
    /// longer waited on: "Make key code" is offered again.
    pub(super) fn share_take_code_away(&mut self) {
        let Some(share) = self.win_mut().share.as_mut() else { return };
        share.copied = None;
        let Some(ask) = share.code.take() else { return };
        if let Some(i) = self.invitations.remove(&ask) {
            self.effects.push(Effect::Share(ShareEffect::Revoke {
                machine: i.machine,
                invite: i.invite.id,
                by: i.window,
            }));
        }
        self.effects.push(Effect::Share(ShareEffect::StopWaiting { ask }));
        // Nothing waits on it now, so no join with it can be answered.
        self.share_drop_questions(ask, None);
    }

    /// "Make key code": an invite with the choices made, waited on
    /// from then on while the app runs.
    pub fn share_make(&mut self) -> Result<(), Said> {
        if let Some(why) = self.share_unreachable().or_else(|| self.share_no_relay()) {
            return Err(why.into());
        }
        match self.win().share.as_ref() {
            Some(share) if share.code.is_none() && share.making.is_none() => {}
            _ => return Ok(()),
        }
        self.next_ask += 1;
        let ask = self.next_ask;
        let by = self.layout.current();
        let Some(share) = self.win_mut().share.as_mut() else { return Ok(()) };
        share.making = Some(ask);
        share.said = None;
        let effect = ShareEffect::Invite {
            ask,
            by,
            machine: share.machine.clone(),
            session: share.session.clone(),
            role: share.role,
            expires: share.works.duration(),
            from: share.from,
        };
        self.effects.push(Effect::Share(effect));
        Ok(())
    }

    /// Where the joiner reaches the dialog's machine: this machine by
    /// its name (as `yori invite` says it); another by the address this
    /// home dials it at first, as `yori machines` lists it.
    fn share_address(&self, machine: &MachineId) -> String {
        match self.machines.get(machine) {
            Some(m) if m.kind == Kind::Local => m.name.clone(),
            Some(m) => m.addresses.first().cloned().unwrap_or_else(|| m.name.clone()),
            None => machine.as_str().to_string(),
        }
    }

    /// What `what` puts on the clipboard, while a code is shown: the line
    /// the joiner runs, or a code for anywhere's `y1:` address alone.
    pub fn share_copy_text(&self, what: Copied) -> Option<String> {
        match what {
            Copied::Line => self.share_line(),
            Copied::Address => self.share_anywhere(),
        }
    }

    /// `what` was put on the clipboard: "Copied" only now, and on
    /// its button alone.
    pub fn share_copied(&mut self, what: Copied) {
        if let Some(share) = self.win_mut().share.as_mut().filter(|s| s.code.is_some()) {
            share.copied = Some(what);
        }
    }

    /// "Revoke" on an unused invite: taken away without asking, as
    /// nobody is affected.
    pub fn share_revoke(&mut self, invite: yori_client::InviteId) {
        let Some(share) = self.win().share.as_ref() else { return };
        let machine = share.machine.clone();
        // One this app waits on is waited on no more.
        if let Some((&ask, _)) = self.invitations.iter().find(|(_, i)| i.machine == machine && i.invite.id == invite) {
            self.invitations.remove(&ask);
            self.effects.push(Effect::Share(ShareEffect::StopWaiting { ask }));
            // Nothing waits on it now: a join with it is asked about no more.
            self.share_drop_questions(ask, None);
            if let Some(share) = self.win_mut().share.as_mut().filter(|s| s.code == Some(ask)) {
                share.code = None;
                share.copied = None;
            }
        }
        let by = self.layout.current();
        self.effects.push(Effect::Share(ShareEffect::Revoke { machine, invite, by }));
    }

    /// The invite `ask` the dialog of window `by` asked for was made, or
    /// refused: its code shown in that dialog, the line the joiner runs
    /// with it.
    pub(super) fn on_invited(
        &mut self,
        (ask, by): (u64, WindowId),
        machine: MachineId,
        result: Result<(yori_client::Invite, String), String>,
    ) {
        let making = self.dialog_of(by).is_some_and(|s| s.making == Some(ask));
        match result {
            Ok((invite, code)) if !making => {
                // The dialog went meanwhile (or another choice was made):
                // the invite isn't wanted, so it is taken away, and waited
                // on no more.
                let _ = code;
                self.effects.push(Effect::Share(ShareEffect::Revoke { machine, invite: invite.id, by }));
                self.effects.push(Effect::Share(ShareEffect::StopWaiting { ask }));
            }
            Ok((invite, code)) => {
                // A code for anywhere is joined at the `y1:` address its
                // machine gave; one for its networks where this home dials it.
                let at = invite.anywhere.clone().unwrap_or_else(|| self.share_address(&machine));
                let line = share::join_line(&code, &at);
                let session = invite.session.clone();
                let invitation = Invitation {
                    window: by,
                    machine: machine.clone(),
                    session,
                    invite,
                    code,
                    line,
                    joined: false,
                    asked: Vec::new(),
                    notice: None,
                };
                self.invitations.insert(ask, invitation);
                if let Some(share) = self.dialog_of(by) {
                    share.making = None;
                    share.code = Some(ask);
                    share.copied = None;
                }
                self.access_read_now(&machine);
            }
            Err(why) => {
                if let Some(share) = self.dialog_of(by).filter(|_| making) {
                    share.making = None;
                    share.said = Some(why);
                }
            }
        }
    }

    /// Something happened to an invitation this app waits on.
    pub(super) fn on_invitation(&mut self, ask: u64, event: InviteEvent) {
        let Some(i) = self.invitations.get(&ask) else { return };
        let (machine, session, role) = (i.machine.clone(), i.session.clone(), i.invite.role);
        let session_name = self.invited_session_name(i);
        let joiner = |w: &Workspace, join: yori_client::JoinId| {
            w.invitations
                .get(&ask)
                .and_then(|i| i.asked.iter().find(|(j, _)| *j == join).map(|(_, n)| n.clone()))
                .unwrap_or_else(|| "someone".into())
        };
        fn its_dialog<'a>(w: &'a mut Workspace, machine: &MachineId, session: &SessionId) -> Option<&'a mut Share> {
            w.win_mut().share.as_mut().filter(|s| &s.machine == machine && &s.session == session)
        }
        match event {
            InviteEvent::JoinRequest { join, name, fingerprint, code, .. } => {
                let name = yori_client::peer_text(&name);
                if let Some(i) = self.invitations.get_mut(&ask) {
                    i.asked.push((join, name.clone()));
                }
                let q = Question { ask, join, name, fingerprint, digits: code, role, shown_at: None, deferred: false };
                self.share_ask(q);
            }
            InviteEvent::Joined { join } => {
                let who = joiner(self, join);
                self.share_drop_questions(ask, Some(join));
                if let Some(i) = self.invitations.get_mut(&ask) {
                    i.joined = true;
                }
                if let Some(share) = its_dialog(self, &machine, &session) {
                    share.said = Some(format!("{who} joined {session_name}"));
                }
                self.share_read_now();
            }
            InviteEvent::NotLetIn { join, why } => {
                let who = joiner(self, join);
                // Its question goes: the joiner gave up, timed out or was
                // refused, and nothing answers it now.
                self.share_drop_questions(ask, Some(join));
                if let Some(share) = its_dialog(self, &machine, &session) {
                    share.said = Some(format!("{who} wasn't let in: {why}"));
                }
            }
            InviteEvent::Ended(why) => self.invitation_ended(ask, why),
            InviteEvent::Notice(why) => {
                if let Some(i) = self.invitations.get_mut(&ask) {
                    i.notice = Some(yori_client::peer_text(&why));
                }
            }
        }
    }

    /// The invitation `ask` lets nobody in any more.
    fn invitation_ended(&mut self, ask: u64, why: InviteEnd) {
        let joined = self.invitations.remove(&ask).is_some_and(|i| i.joined);
        self.share_drop_questions(ask, None);
        if let Some(share) = self.share_of_invitation(ask) {
            share.code = None;
            share.copied = None;
            if !joined {
                share.said = Some(match why {
                    // The invite outlives the connection; nobody here waits on it now.
                    InviteEnd::Disconnected => {
                        format!("Nobody can join with the key code now: the connection to {} ended", share.machine_name)
                    }
                    how => format!("The key code lets nobody in any more: {}", share::invite_end(&how)),
                });
            }
        }
        self.share_read_soon();
    }

    /// What was noticed of joins with the key code the dialog `share` shows.
    pub fn share_notice(&self, share: &Share) -> Option<&str> {
        self.invitations.get(&share.code?)?.notice.as_deref()
    }

    /// The current window's Share dialog, while it shows `ask`'s key code.
    fn share_of_invitation(&mut self, ask: u64) -> Option<&mut Share> {
        self.win_mut().share.as_mut().filter(|s| s.code == Some(ask))
    }

    /// A session's name as its machine lists it, else as it was invited to.
    fn invited_session_name(&self, i: &Invitation) -> String {
        let listed = self.sessions_of(&i.machine).iter().find(|s| s.id == i.session).map(|s| s.name.clone());
        listed.or_else(|| i.invite.session_name.clone()).unwrap_or_else(|| i.session.as_str().to_string())
    }
}
