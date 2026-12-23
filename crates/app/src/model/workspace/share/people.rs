//! The people a session is shared with, in the Share dialog: their roles
//! changed, one removed (asked first) or kept.

use super::super::super::share::{self, Asker, ShareEffect};
use super::super::{Effect, Workspace};
use crate::language::Said;
use std::time::SystemTime;
use yori_client::{Fingerprint, Role};

impl Workspace {
    /// A member's role chosen in their row: the daemon changes it,
    /// and every connection of theirs takes it at once.
    pub fn share_set_role(&mut self, who: Fingerprint, role: Role) -> Result<(), Said> {
        let Some(share) = &self.win().share else { return Ok(()) };
        let current = self.access_of(&share.machine).and_then(|a| a.role_in(&who, &share.session));
        if share.is_busy(&who) || current == Some(role) {
            return Ok(());
        }
        let (by, ask) = self.dialog_ask();
        let Some(share) = self.win_mut().share.as_mut() else { return Ok(()) };
        share.busy.push((who, ask));
        let (machine, session) = (share.machine.clone(), share.session.clone());
        self.effects.push(Effect::Share(ShareEffect::SetRole { machine, who, session, role, by }));
        Ok(())
    }

    /// "Remove" in a member's row: what it would end is asked of the
    /// daemon first, and said in the row.
    pub fn share_ask_remove(&mut self, who: Fingerprint) {
        if self.win().share.as_ref().is_none_or(|s| s.is_busy(&who)) {
            return;
        }
        let (by, ask) = self.dialog_ask();
        let Some(share) = self.win_mut().share.as_mut() else { return };
        share.busy.push((who, ask));
        let (machine, session) = (share.machine.clone(), share.session.clone());
        self.effects.push(Effect::Share(ShareEffect::Preview { machine, who, session, by }));
    }

    /// The row's "Remove …" once asked: exactly what was previewed.
    pub fn share_remove(&mut self) {
        if self.win().share.as_ref().is_none_or(|s| s.removing.is_none()) {
            return;
        }
        let (by, ask) = self.dialog_ask();
        let Some(share) = self.win_mut().share.as_mut() else { return };
        let Some(removing) = share.removing.take() else { return };
        let who = removing.preview.fingerprint;
        share.busy.push((who, ask));
        let machine = share.machine.clone();
        self.effects.push(Effect::Share(ShareEffect::Remove { machine, preview: removing.preview, by }));
    }

    /// "Keep" in the row asking: nothing is removed.
    pub fn share_keep(&mut self) {
        if let Some(share) = self.win_mut().share.as_mut() {
            share.removing = None;
        }
    }

    /// A new ask of the window's dialog, and its number: its answer is
    /// the dialog's only while it waits on that number.
    fn dialog_ask(&mut self) -> (Asker, u64) {
        self.next_ask += 1;
        let ask = self.next_ask;
        (Asker::Dialog { window: self.layout.current(), ask }, ask)
    }

    /// People with access to the dialog's session, now.
    pub fn share_people(&self) -> Vec<share::Person> {
        let Some(share) = &self.win().share else { return Vec::new() };
        let session = self.sessions_of(&share.machine).iter().find(|s| s.id == share.session);
        let access = self.access_of(&share.machine);
        share::people(share, access, self.machines.local_id(), session, SystemTime::now())
    }
}
