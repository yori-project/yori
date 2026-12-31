//! Local sandbox visibility and starring rules for [`Machines`] (Phase 1).

use super::{MachineId, Machines};

impl Machines {
    /// Whether `This machine` is hidden in the sidebar (either daemonless
    /// remote-only mode or sandbox-only visibility mode).
    pub fn local_hidden(&self) -> bool {
        self.remote_only || self.sandbox_hides_local
    }

    /// Record which dialed machine is the local sandbox VM and refresh flags
    /// and default sidebar placement (directly under `This machine` until
    /// manually reordered).
    pub fn set_sandbox_id(&mut self, id: Option<MachineId>) {
        self.sandbox_id = id;
        self.apply_sandbox_flag();
        self.sort();
    }

    pub(super) fn apply_sandbox_flag(&mut self) {
        if self.sandbox_id.is_none()
            && let Some(tagged) = self.list.iter().find(|m| m.daemon_is_sandbox)
        {
            self.sandbox_id = Some(tagged.id.clone());
        }
        for m in &mut self.list {
            m.is_sandbox = m.daemon_is_sandbox || self.sandbox_id.as_ref().is_some_and(|sid| sid == &m.id);
        }
    }
}
