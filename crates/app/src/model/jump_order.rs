//! Jump anywhere's order: places to go
//! (tabs, sessions, terminals, machines) before everything to run, each
//! group under its own label, and within a group the order it always had:
//! with nothing typed, what was used last, then the list's own order; with
//! a query, the best match, then the one used last, then the list's order.

use super::jump::{Found, Target};
use crate::language::{Message, messages};

/// The groups the results are shown in, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Somewhere to go.
    Places,
    /// Something to run.
    Actions,
}

impl Group {
    /// Its label over its results.
    pub fn label(self) -> Message {
        match self {
            Group::Places => messages::jump::places(),
            Group::Actions => messages::jump::actions(),
        }
    }
}

/// The group `target` is shown in.
pub fn group(target: &Target) -> Group {
    match target {
        Target::Tab(_) | Target::Session { .. } | Target::Terminal { .. } | Target::Machine(_) | Target::Pin { .. } => {
            Group::Places
        }
        Target::Command(_)
        | Target::Theme(_)
        | Target::SshAddress(_)
        | Target::HandOver(_)
        | Target::ToWindow(_)
        | Target::Forward(_)
        | Target::Extension(_) => Group::Actions,
    }
}

/// `found` (each result with how recently it was used, `usize::MAX` for
/// never) in its order: by group first, `group_of` saying each one's.
pub(super) fn sort(found: &mut [(Found, usize)], typed: bool, group_of: impl Fn(&Found) -> Group) {
    if typed {
        found.sort_by(|(a, ra), (b, rb)| {
            group_of(a).cmp(&group_of(b)).then(b.score.cmp(&a.score)).then(ra.cmp(rb)).then(a.item.cmp(&b.item))
        });
    } else {
        found.sort_by_key(|(f, recent)| (group_of(f), *recent, f.item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(item: usize, score: i64) -> (Found, usize) {
        (Found { item, score, matched: Vec::new() }, usize::MAX)
    }

    #[test]
    fn places_come_before_actions_and_each_group_keeps_its_best_match_first() {
        // Items 0 and 2 are commands, 1 and 3 places.
        let group_of = |f: &Found| if f.item.is_multiple_of(2) { Group::Actions } else { Group::Places };
        let mut typed = vec![found(0, 90), found(1, 10), found(2, 50), found(3, 40)];
        sort(&mut typed, true, group_of);
        assert_eq!(typed.iter().map(|(f, _)| f.item).collect::<Vec<_>>(), [3, 1, 0, 2]);
        let mut untyped = vec![found(2, 0), found(0, 0), found(3, 0), found(1, 0)];
        untyped[3].1 = 0;
        sort(&mut untyped, false, group_of);
        assert_eq!(untyped.iter().map(|(f, _)| f.item).collect::<Vec<_>>(), [1, 3, 0, 2], "used last first");
    }
}
