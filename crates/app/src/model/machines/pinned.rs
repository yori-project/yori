//! The machine a snippet names: this home's own by its id or its whole name,
//! or why none. Stricter than [`Machines::find`]: what is named here is run
//! on, so a name two machines have, or a machine only shared with this home,
//! is refused rather than guessed.

use super::{MachineId, MachineView, Machines};
use crate::language::messages::{refusals, snippets as says};
use crate::language::{Said, Theirs};

impl Machines {
    /// The machine of this home's that `who`, an id or a name, is.
    pub fn pinned(&self, who: &str) -> Result<&MachineView, Said> {
        let is_id = MachineId::new(who).is_file_name();
        if let Some(by_id) = self.visible_owned().find(|m| is_id && m.id.as_str() == who) {
            return Ok(by_id);
        }
        let called: Vec<&MachineView> = self.visible_owned().filter(|m| m.name == who).collect();
        match called.as_slice() {
            [one] => Ok(one),
            [] => Err(self.why_not_pinned(who)),
            several => Err(says::several_machines(several.len() as u64, Theirs::name(who)).into()),
        }
    }

    /// Why no machine of this home's is `who`.
    fn why_not_pinned(&self, who: &str) -> Said {
        if let Some(shared) = self.shared().find(|m| m.name == who || m.id.as_str() == who) {
            return says::no_shared_terminal(Theirs::name(&shared.name)).into();
        }
        if !self.listed {
            return says::machines_unlisted(Theirs::name(who)).into();
        }
        refusals::machine_called(Theirs::name(who)).into()
    }
}

#[cfg(test)]
mod tests;
