//! Jump anywhere's order: places to go
//! (tabs, sessions, terminals, machines) before everything to run, the
//! person's own snippets before the app's commands, each group under its own
//! label, and within a group the order it always had: with nothing typed,
//! what was used last, then the list's own order; with a query, the best
//! match, then the one used last, then the list's order.

use super::jump::{Found, Target};
use crate::language::{Message, messages};

/// The results each group is given before any group gets more, so a group
/// with many never hides another's.
const OF_EACH: usize = 10;

/// The groups the results are shown in, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Somewhere to go.
    Places,
    /// The person's own commands, to run in a terminal.
    Snippets,
    /// The person's own quick actions.
    QuickActions,
    /// Something the app does.
    Actions,
}

impl Group {
    const ALL: [Group; 4] = [Group::Places, Group::Snippets, Group::QuickActions, Group::Actions];

    /// Its label over its results.
    pub fn label(self) -> Message {
        match self {
            Group::Places => messages::jump::places(),
            Group::Snippets => messages::snippets::title(),
            Group::QuickActions => messages::settings::section_quick_actions(),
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
        Target::Snippet { .. } => Group::Snippets,
        Target::QuickAction { .. } => Group::QuickActions,
        Target::Command(_)
        | Target::Theme(_)
        | Target::StackNode(_)
        | Target::Layout(_)
        | Target::HideBlock(_)
        | Target::ShowBlock(_)
        | Target::NameLayout(_)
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

/// Keep the first `most` of `found`, in its order ([`sort`]'s): first up to
/// [`OF_EACH`] of each group, then what room is left to the groups in turn.
pub(super) fn keep(found: &mut Vec<(Found, usize)>, most: usize, group_of: impl Fn(&Found) -> Group) {
    let count = |g: Group| found.iter().filter(|(f, _)| group_of(f) == g).count();
    let counts = Group::ALL.map(count);
    let mut kept = counts.map(|n| n.min(OF_EACH));
    let mut left = most.saturating_sub(kept.iter().sum());
    for (kept, count) in kept.iter_mut().zip(counts) {
        let more = (count - *kept).min(left);
        *kept += more;
        left -= more;
    }
    found.retain(|(f, _)| {
        let room = &mut kept[group_of(f) as usize];
        let stays = *room > 0;
        *room = room.saturating_sub(1);
        stays
    });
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

    #[test]
    fn many_of_one_group_never_hide_another_and_room_nobody_wants_isnt_lost() {
        let kept = |counts: [usize; 4]| {
            let groups: Vec<Group> =
                Group::ALL.into_iter().zip(counts).flat_map(|(g, n)| std::iter::repeat_n(g, n)).collect();
            let mut results: Vec<(Found, usize)> = (0..groups.len()).map(|i| found(i, 0)).collect();
            keep(&mut results, 50, |f| groups[f.item]);
            Group::ALL.map(|g| {
                let of_it: Vec<usize> = results.iter().map(|(f, _)| f.item).filter(|i| groups[*i] == g).collect();
                assert!(of_it.windows(2).all(|w| w[0] + 1 == w[1]), "the first of each: {of_it:?}");
                of_it.len()
            })
        };
        assert_eq!(kept([500, 1, 2, 200]), [37, 1, 2, 10]);
        assert_eq!(kept([500, 0, 0, 0]), [50, 0, 0, 0]);
        assert_eq!(kept([2, 100, 100, 100]), [2, 28, 10, 10]);
        assert_eq!(kept([3, 2, 1, 4]), [3, 2, 1, 4]);
    }
}
