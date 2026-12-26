//! What a machine keeps without showing it: tabs and pinned items a later
//! release added to its files, which its daemon writes back as they were.

use super::MachineView;
use crate::language::Said;
use crate::language::messages::{panes, sidebar, words};

/// How many tabs of a machine's sessions and how many of its pinned items
/// its daemon keeps unseen, as it last said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeptUnseen {
    /// Tabs, of all its sessions.
    pub tabs: usize,
    /// Pinned items: pins and groups.
    pub pinned: usize,
}

impl KeptUnseen {
    /// What `m`'s daemon last said it keeps unseen.
    pub fn of(m: &MachineView) -> KeptUnseen {
        KeptUnseen {
            tabs: m.sessions.iter().map(|s| s.structure.kept_unseen).sum(),
            pinned: m.pins.as_ref().map_or(0, |p| p.kept_unseen),
        }
    }

    /// What its row under the machine says ("2 tabs and 1 pinned item only
    /// a newer Yori shows"), if anything is kept: the owner sees them again
    /// once the machine runs a release that shows them.
    pub fn words(self) -> Option<Said> {
        let kept: Said = match (self.tabs as u64, self.pinned as u64) {
            (0, 0) => return None,
            (tabs, 0) => panes::tabs(tabs).into(),
            (0, pinned) => sidebar::pinned_items(pinned).into(),
            (tabs, pinned) => words::and(panes::tabs(tabs), sidebar::pinned_items(pinned)).into(),
        };
        Some(sidebar::newer_shows(kept).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::InEnglish as _;

    #[test]
    fn it_says_each_kind_kept_and_nothing_when_none_is() {
        let words = |tabs, pinned| KeptUnseen { tabs, pinned }.words().in_english();
        assert_eq!(words(0, 0), None);
        assert_eq!(words(1, 0).as_deref(), Some("1 tab only a newer Yori shows"));
        assert_eq!(words(0, 3).as_deref(), Some("3 pinned items only a newer Yori shows"));
        assert_eq!(words(2, 1).as_deref(), Some("2 tabs and 1 pinned item only a newer Yori shows"));
    }
}
