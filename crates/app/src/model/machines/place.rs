//! Which session, on which machine.

use super::MachineId;

/// Which session, on which machine: a group of the strip.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    /// The machine.
    pub machine: MachineId,
    /// The session there.
    pub session: yori_client::SessionId,
}

impl Place {
    /// `session` on `machine`.
    pub fn new(machine: MachineId, session: yori_client::SessionId) -> Place {
        Place { machine, session }
    }
}
