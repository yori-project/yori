//! What a machine keeps without showing it: tabs and pinned items a later
//! release added to its files, which its daemon writes back as they were.

use super::MachineView;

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
    pub fn words(self) -> Option<String> {
        let counted = [(self.tabs, "tab", "tabs"), (self.pinned, "pinned item", "pinned items")]
            .into_iter()
            .filter(|(n, ..)| *n > 0)
            .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
            .collect::<Vec<_>>();
        (!counted.is_empty()).then(|| format!("{} only a newer Yori shows", counted.join(" and ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_each_kind_kept_and_nothing_when_none_is() {
        let words = |tabs, pinned| KeptUnseen { tabs, pinned }.words();
        assert_eq!(words(0, 0), None);
        assert_eq!(words(1, 0).as_deref(), Some("1 tab only a newer Yori shows"));
        assert_eq!(words(0, 3).as_deref(), Some("3 pinned items only a newer Yori shows"));
        assert_eq!(words(2, 1).as_deref(), Some("2 tabs and 1 pinned item only a newer Yori shows"));
    }
}
