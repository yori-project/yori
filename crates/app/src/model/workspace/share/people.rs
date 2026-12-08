//! The people a session is shared with, in the Share dialog: their roles
//! changed, one removed (asked first) or kept.

use super::super::super::share::{self, ShareEffect};
use super::super::{Effect, Workspace};
use std::time::SystemTime;
use yori_client::{Fingerprint, Role};

impl Workspace {
    /// A member's role chosen in their row: the daemon changes it,
    /// and every connection of theirs takes it at once.
    pub fn share_set_role(&mut self, who: Fingerprint, role: Role) -> Result<(), String> {
        let Some(share) = self.win_mut().share.as_mut() else { return Ok(()) };
        if share.busy.contains(&who) {
            return Ok(());
        }
        let current = share.access.as_ref().and_then(|a| {
            a.trusted
                .members
                .iter()
                .find(|m| m.fingerprint == who)?
                .sessions
                .iter()
                .find(|g| g.session == share.session)
                .map(|g| g.role)
        });
        if current == Some(role) {
            return Ok(());
        }
        share.busy.push(who);
        let (machine, session) = (share.machine.clone(), share.session.clone());
        self.effects.push(Effect::Share(ShareEffect::SetRole { machine, who, session, role }));
        Ok(())
    }

    /// "Remove" in a member's row: what it would end is asked of the
    /// daemon first, and said in the row.
    pub fn share_ask_remove(&mut self, who: Fingerprint) {
        let Some(share) = self.win_mut().share.as_mut() else { return };
        if share.busy.contains(&who) {
            return;
        }
        share.busy.push(who);
        let (machine, session) = (share.machine.clone(), share.session.clone());
        self.effects.push(Effect::Share(ShareEffect::Preview { machine, who, session }));
    }

    /// The row's "Remove …" once asked: exactly what was previewed.
    pub fn share_remove(&mut self) {
        let Some(share) = self.win_mut().share.as_mut() else { return };
        let Some(removing) = share.removing.take() else { return };
        let who = removing.preview.fingerprint;
        share.busy.push(who);
        let machine = share.machine.clone();
        self.effects.push(Effect::Share(ShareEffect::Remove { machine, preview: removing.preview }));
    }

    /// "Keep" in the row asking: nothing is removed.
    pub fn share_keep(&mut self) {
        if let Some(share) = self.win_mut().share.as_mut() {
            share.removing = None;
        }
    }

    /// People with access to the dialog's session, now.
    pub fn share_people(&self) -> Vec<share::Person> {
        let Some(share) = &self.win().share else { return Vec::new() };
        let you = Fingerprint::parse(self.machines.local_id().as_str());
        let this_machine = &share.machine == self.machines.local_id();
        let session = self.sessions_of(&share.machine).iter().find(|s| s.id == share.session);
        share::people(share, you, this_machine, session, SystemTime::now())
    }
}
