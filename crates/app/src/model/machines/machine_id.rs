//! Which machine: its id, the same on every device.

use std::sync::Arc;
use yori_client::Fingerprint;

/// Which machine: its device key's fingerprint, 16 hex digits with no
/// spaces (`4f2c91d077aba91e`), so it is the same on every device and
/// never its name (`state`'s `sidebar.machines[].id`). The client of it is
/// kept under it, and it is what `connect_to` is given.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MachineId(Arc<str>);

impl MachineId {
    /// The machine whose key has `fingerprint`.
    pub fn of(fingerprint: &Fingerprint) -> MachineId {
        MachineId(Arc::from(fingerprint.to_string().replace(' ', "")))
    }

    /// From text [`MachineId::as_str`] gave.
    pub fn new(text: impl Into<String>) -> MachineId {
        MachineId(Arc::from(text.into()))
    }

    /// As text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for MachineId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl MachineId {
    /// Whether it is a name a file may have (16 hex digits): the launch
    /// cache's files are named by it; "local" (this machine before
    /// its key is known) never is.
    pub fn is_file_name(&self) -> bool {
        self.0.len() == 16 && self.0.bytes().all(|b| b.is_ascii_hexdigit())
    }
}
