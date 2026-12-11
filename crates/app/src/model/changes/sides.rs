//! Which two things a changed file's sides are, for their sizes and for
//! highlighting each whole: the old side is `HEAD`'s blob (staged), the index's
//! (not staged) or the merge base's (Branch vs main); the new side the index's
//! blob, the work tree's file, or the branch's blob. A patch names both blobs,
//! so only the list says which is a file.

use super::List;
use yori_client::git::changes::Side;
use yori_client::git::diff::{Change, FileDiff};

/// The old and the new side of `file`, as listed in `list`.
pub fn sides(list: List, file: &FileDiff) -> (Side, Side) {
    let new = match list {
        // The work tree's side is a file, not a blob, until it's staged.
        // A conflict's new side is the work tree's file too, git's markers in it.
        List::Unstaged | List::Conflicts | List::WorkingTree if file.change == Change::Deleted => Side::None,
        List::Unstaged | List::Conflicts | List::WorkingTree => Side::File(file.path.clone()),
        List::Staged | List::Branch => blob(&file.new_id),
    };
    (blob(&file.old_id), new)
}

/// The blob a patch names, or none: all zeroes is a side that isn't there.
fn blob(id: &Option<String>) -> Side {
    match id {
        Some(id) if id.chars().any(|c| c != '0') => Side::Blob(id.clone()),
        _ => Side::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(change: Change, old_id: &str, new_id: &str) -> FileDiff {
        FileDiff {
            path: "src/store.rs".into(),
            from: None,
            change,
            old_id: Some(old_id.into()),
            new_id: Some(new_id.into()),
            mode: None,
            binary: false,
            hunks: Vec::new(),
            whole: true,
        }
    }

    #[test]
    fn each_list_reads_its_own_two_sides() {
        let (head, index, base, tip) = (Side::Blob("aa11".into()), Side::Blob("bb22".into()), "cc33", "dd44");
        let work = Side::File("src/store.rs".into());
        // Staged: HEAD's blob against the index's.
        assert_eq!(sides(List::Staged, &file(Change::Modified, "aa11", "bb22")), (head, index.clone()));
        // Not staged: the index's blob against the work tree's file, whatever blob git would store.
        assert_eq!(sides(List::Unstaged, &file(Change::Modified, "bb22", "ee55")), (index, work.clone()));
        // Branch vs main: the merge base's blob against the branch's.
        assert_eq!(
            sides(List::Branch, &file(Change::Modified, base, tip)),
            (Side::Blob(base.into()), Side::Blob(tip.into()))
        );
        // A new file has no old side, a deleted one no new side.
        // The working tree against its merge base (a worktrees tab): listed as
        // a branch's changes, its new side the work tree's file.
        assert_eq!(
            sides(List::WorkingTree, &file(Change::Modified, base, "ee55")),
            (Side::Blob(base.into()), work.clone())
        );
        assert_eq!(sides(List::WorkingTree, &file(Change::Deleted, base, "0000")).1, Side::None);
        assert_eq!(sides(List::Unstaged, &file(Change::New, "0000", "ee55")), (Side::None, work));
        assert_eq!(sides(List::Staged, &file(Change::New, "0000", "bb22")).0, Side::None);
        assert_eq!(sides(List::Unstaged, &file(Change::Deleted, "bb22", "0000")).1, Side::None);
        assert_eq!(sides(List::Staged, &file(Change::Deleted, "aa11", "0000")).1, Side::None);
    }
}
