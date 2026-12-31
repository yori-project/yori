//! Local sandbox visibility and starring rules for [`Machines`] (Phase 1).

use super::{MachineId, Machines};

impl Machines {
    /// Whether `This machine` is hidden in the sidebar (either daemonless
    /// remote-only mode or sandbox-only visibility mode).
    pub fn local_hidden(&self) -> bool {
        self.remote_only || self.sandbox_hides_local
    }

    /// Whether implicit terminal/agent launches must avoid `This machine`
    /// (either hidden or awaiting a `SandboxOnly` start/restart transition).
    pub fn local_launch_blocked(&self) -> bool {
        self.local_hidden() || self.sandbox_blocks_local_launch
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
            m.is_sandbox = m.daemon_is_sandbox || self.sandbox_id.as_ref().is_some_and(|sid| sid == &m.id);
        }
    }
}
