//! Local sandbox visibility, ordering and clipboard restrictions.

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
        for m in &mut self.list {
            m.is_sandbox = self.sandbox_id.as_ref().is_some_and(|sid| sid == &m.id);
        }
    }

    /// Preserve each block's screen settings while blocking sandbox OSC 52 writes.
    pub(crate) fn apply_screen_setup(
        &self,
        pane: &mut crate::model::pane::Pane,
        setup: &crate::model::pane::ScreenSetup,
    ) {
        if setup.clipboard_writes && self.sandbox_id.as_ref() == Some(&pane.machine) {
            let mut restricted = setup.clone();
            restricted.clipboard_writes = false;
            pane.set_setup(&restricted);
        } else {
            pane.set_setup(setup);
        }
    }
}
