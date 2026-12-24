use super::super::listing::tests::{BASE, worktree};
use super::*;
use crate::language::InEnglish as _;
use yori_client::worktrees::{AgainstDefault, Facts, State};

const DOUBLE_CLICK: Duration = Duration::from_millis(400);

fn with(ahead: u32, uncommitted: u32) -> Worktree {
    let mut w = worktree("/h/yori-links", "feat/links");
    let against = AgainstDefault { ahead, behind: 0, files_changed: 0, insertions: 0, deletions: 0 };
    w.state = State::Read(Facts {
        last_commit_at: Some(0),
        compared_with: ComparedWith::MergeBase { branch: "main".into(), commit: BASE.into(), counts: against },
        uncommitted,
    });
    w
}

/// The dialog for `worktree` as it opens.
fn open(worktree: &Worktree, workers: Option<Said>) -> CleanUp {
    CleanUp::open(WouldLose::of(worktree, workers), 0)
}

/// The dialog for `w`, its list checked.
fn dialog(w: &Worktree) -> CleanUp {
    let mut d = open(w, None);
    d.checked(Instant::now(), DOUBLE_CLICK);
    d
}

/// `d` refused with `why`, and the list after it come at `at`.
fn refused(d: &mut CleanUp, why: &str, at: Instant) {
    d.on_answer(Err(NotRemoved::Refused(why.into())), 0);
    d.checked(at, DOUBLE_CLICK);
}

#[test]
fn it_says_what_would_go_and_remove_is_the_default_only_with_nothing_to_lose() {
    let workers = Some("A terminal in web · studio works here.".into());
    let d = open(&with(3, 11), workers);
    assert_eq!(d.question().in_english(), "Remove yori-links?");
    assert_eq!(
        d.lose.lines.in_english(),
        [
            "11 uncommitted changes would be lost",
            "3 commits aren't on main: the branch keeps them",
            "A terminal in web · studio works here.",
        ]
    );
    assert!(!d.remove_is_default() && !d.delete_branch());
    let clean = dialog(&with(0, 0));
    assert!(clean.lose.lines.is_empty() && clean.remove_is_default() && clean.delete_branch());
    assert_eq!(clean.lose.branch.as_deref(), Some("feat/links"));
}

#[test]
fn nothing_is_removed_until_a_list_has_said_what_would_go_and_each_list_says_it_again() {
    let now = Instant::now();
    // Listed clean a while ago: opened, it checks first.
    let mut d = open(&with(0, 0), None);
    assert_eq!((d.button(), d.press(now)), (Button::Checking, None), "Remove waits for the list");
    assert!(!d.remove_is_default(), "Enter removes nothing yet");
    // The list says an agent wrote there since: the lines, the default
    // and the branch's box are the list's, not what was kept.
    d.say_again(WouldLose::of(&with(1, 2), None));
    d.checked(now, DOUBLE_CLICK);
    assert_eq!(
        d.lose.lines.in_english(),
        ["2 uncommitted changes would be lost", "1 commit isn't on main: the branch keeps it"]
    );
    assert_eq!((d.button(), d.remove_is_default(), d.delete_branch()), (Button::Remove, false, false));
    // A later list, the dialog still open: said again; a box the
    // person set stays as they set it.
    d.say_again(WouldLose::of(&with(0, 0), None));
    assert!(d.lose.lines.is_empty() && d.remove_is_default() && d.delete_branch());
    d.toggle_branch();
    d.say_again(WouldLose::of(&with(0, 0), None));
    assert!(!d.delete_branch(), "unticked by hand");
}

#[test]
fn what_cant_be_known_is_said_and_never_reads_as_nothing_to_lose() {
    let mut unread = with(0, 0);
    unread.state = State::Unreadable { reason: "index file corrupt".into() };
    let d = dialog(&unread);
    assert_eq!(d.lose.lines.in_english(), ["Git couldn't read it: what removing it would lose isn't known"]);
    assert!(!d.remove_is_default() && !d.delete_branch());
    let mut alone = with(0, 0);
    alone.state = State::Read(Facts { last_commit_at: None, compared_with: ComparedWith::Head, uncommitted: 0 });
    let d = dialog(&alone);
    assert_eq!(
        d.lose.lines.in_english(),
        ["It couldn't be compared with a default branch: its commits may be on no other"]
    );
    assert!(!d.remove_is_default());
}

#[test]
fn force_goes_only_with_a_separate_click_after_a_refusal_and_the_list_after_it() {
    let now = Instant::now();
    let mut d = dialog(&with(1, 2));
    assert_eq!(d.button(), Button::Remove);
    assert_eq!(d.press(now), Some(Removal { force: false, delete_branch: false }), "the first click never forces");
    assert_eq!((d.button(), d.press(now)), (Button::Removing, None), "nothing to click while it runs");
    // Refused: its words show, but nothing is offered until the list
    // asked for after it has said again what would go.
    d.on_answer(Err(NotRemoved::Refused("'/h/yori-links' contains modified or untracked files".into())), 0);
    assert_eq!((d.button(), d.press(now)), (Button::Checking, None));
    assert_eq!(d.said().in_english().as_deref(), Some("'/h/yori-links' contains modified or untracked files"));
    d.checked(now, DOUBLE_CLICK);
    assert_eq!(d.button(), Button::RemoveAnyway);
    assert!(!d.remove_is_default(), "Remove anyway is never the default");
    // The second press of a double-click on Remove lands on it: ignored.
    assert_eq!(d.press(now + DOUBLE_CLICK / 2), None, "not a separate click");
    assert_eq!(d.button(), Button::RemoveAnyway);
    assert_eq!(d.press(now + DOUBLE_CLICK), Some(Removal { force: true, delete_branch: false }));
    // A lock still refuses: the dialog stays, saying so.
    refused(&mut d, "cannot remove a locked working tree", now);
    assert_eq!(
        (d.button(), d.said().in_english().as_deref()),
        (Button::RemoveAnyway, Some("cannot remove a locked working tree"))
    );
}

#[test]
fn a_machine_that_never_answered_offers_no_force() {
    let now = Instant::now();
    let mut d = dialog(&with(0, 0));
    d.press(now);
    d.on_answer(Err(NotRemoved::Unanswered("that machine isn't connected".into())), 0);
    assert_eq!((d.button(), d.said().in_english().as_deref()), (Button::Remove, Some("that machine isn't connected")));
    assert_eq!(d.press(now), Some(Removal { force: false, delete_branch: true }));
}

#[test]
fn what_happened_is_worded_from_the_machines_answer() {
    let d = dialog(&with(0, 0));
    assert_eq!(d.done_words(&BranchOutcome::NotAsked).in_english(), "Removed yori-links.");
    let deleted = BranchOutcome::Deleted { branch: "feat/links".into() };
    assert_eq!(d.done_words(&deleted).in_english(), "Removed yori-links. Deleted branch feat/links.");
    let kept = BranchOutcome::Kept {
        branch: "feat/links".into(),
        reason: "the branch 'feat/links' is not fully merged".into(),
    };
    assert_eq!(
        d.done_words(&kept).in_english(),
        "Removed yori-links. Kept feat/links: the branch 'feat/links' is not fully merged."
    );
}

#[test]
fn a_detached_worktree_has_no_branch_to_delete() {
    let mut detached = with(2, 0);
    detached.head = Head::Detached("3f2a9c1d5e".into());
    let mut d = dialog(&detached);
    assert_eq!(d.lose.branch, None);
    assert_eq!(d.lose.lines.in_english(), ["2 commits aren't on main: no branch keeps them (detached at 3f2a9c1)"]);
    d.toggle_branch();
    assert!(!d.delete_branch(), "no box to tick");
    assert_eq!(d.press(Instant::now()), Some(Removal { force: false, delete_branch: false }));
}
