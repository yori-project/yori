//! A session as the app shows it: as its machine listed it, or, until its
//! machine answers since launch, as the launch cache kept it. The app's own
//! type, so what the cache kept is never dressed up as what a daemon said.

use yori_client::{Role, Session, SessionId, Structure, Terminal};

/// A session as the app shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionView {
    /// Its id there.
    pub id: SessionId,
    /// Its name.
    pub name: String,
    /// Its terminals.
    pub terminals: Vec<Terminal>,
    /// Its tabs and splits, as its machine keeps them (none for a solo
    /// session, whose tabs are each device's own).
    pub structure: Structure,
    /// Whether it is **shared**: a person other than its machine's owners
    /// has a role in it, and its tabs and splits are its machine's.
    pub shared: bool,
    /// Where this view comes from.
    pub source: Source,
}

/// Where a [`SessionView`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Its machine listed it, with this app's role there now.
    Listed {
        /// The role this home's grant gives it there, as its daemon says.
        role: Role,
    },
    /// The launch cache kept it, which keeps no role: shown dimmed and
    /// read-only until its machine lists its sessions again.
    LaunchCache,
}

impl SessionView {
    /// This app's role there as its machine says it; `None` for one the
    /// launch cache kept.
    pub fn listed_role(&self) -> Option<Role> {
        match self.source {
            Source::Listed { role } => Some(role),
            Source::LaunchCache => None,
        }
    }
}

impl From<Session> for SessionView {
    fn from(s: Session) -> SessionView {
        SessionView {
            id: s.id,
            name: s.name,
            terminals: s.terminals,
            structure: s.structure,
            shared: s.shared,
            source: Source::Listed { role: s.role },
        }
    }
}
