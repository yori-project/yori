use super::super::listing::tests::{BASE, listed, repository, worktree};
use super::*;
use crate::language::InEnglish as _;
use yori_client::worktrees::Facts;

const DAY: u64 = 86_400_000;
const MB: u64 = 1_000_000;

fn committed(mut w: Worktree, at: u64, ahead: u32, uncommitted: u32) -> Worktree {
    let against = AgainstDefault { ahead, behind: 2, files_changed: 6, insertions: 403, deletions: 2 };
    w.state = State::Read(Facts {
        last_commit_at: Some(at),
        compared_with: ComparedWith::MergeBase { branch: "main".into(), commit: BASE.into(), counts: against },
        uncommitted,
    });
    w
}

/// A worktree at `path` of `size`: its megabytes, or still measured.
fn sized(path: &str, megabytes: Option<u64>) -> Worktree {
    let size = megabytes.map_or(DiskSize::Measuring, |megabytes| DiskSize::Known(megabytes * MB));
    Worktree { size, ..worktree(path, "b") }
}

fn lines(list: &Worktrees) -> Vec<Line> {
    rows(list).iter().filter_map(Row::line).cloned().collect()
}

/// Each row's name, a repository's in brackets.
fn names(list: &Worktrees) -> Vec<String> {
    let name = |row: &Row| match row {
        Row::Repository { name, .. } => format!("[{name}]"),
        Row::Worktree(line) => line.name.clone(),
    };
    rows(list).iter().map(name).collect()
}

#[test]
fn the_biggest_come_first_repositories_by_their_worktrees_together_and_the_unmeasured_last() {
    let api =
        repository("/h/api", vec![sized("/h/typo", Some(104)), sized("/h/new", None), sized("/h/links", Some(19_200))]);
    // One worktree bigger than any of api's, but less than api's together.
    let web = repository("/h/web", vec![sized("/h/site", Some(19_250))]);
    let unmeasured = repository("/h/lib", vec![sized("/h/a", None), sized("/h/b", None)]);
    let list = listed(vec![unmeasured, web, api]);
    assert_eq!(names(&list), ["[api]", "links", "typo", "new", "[web]", "site", "[lib]", "a", "b"]);
    let headings: Vec<String> = rows(&list)
        .iter()
        .filter_map(|row| match row {
            Row::Repository { worktrees, size, .. } => Some(heading_words(*worktrees, *size).in_english()),
            Row::Worktree(_) => None,
        })
        .collect();
    // A repository's size is said only once every worktree of it is measured.
    assert_eq!(headings, ["3 worktrees · measuring…", "1 worktree · 19.3 GB", "2 worktrees · measuring…"]);
    let measured = listed(vec![repository("/h/api", vec![sized("/h/typo", Some(104)), sized("/h/x", Some(1))])]);
    let together = DiskSize::Known(105 * MB);
    assert!(matches!(&rows(&measured)[0], Row::Repository { worktrees: 2, size, .. } if *size == together));
}

#[test]
fn a_card_says_its_size_or_that_it_is_being_measured_or_for_good_that_it_isnt_known() {
    let stuck = Worktree { size: DiskSize::Unknown, ..worktree("/h/stuck", "b") };
    let trees = vec![stuck, sized("/h/new", None), sized("/h/links", Some(19_200))];
    let list = listed(vec![repository("/h/api", trees)]);
    let said: Vec<(String, String)> =
        lines(&list).iter().map(|l| (l.name.clone(), size_words(l.size).in_english())).collect();
    // What has no bytes comes last, as the daemon listed it.
    let cards = [("links", "19.2 GB"), ("stuck", "size unknown"), ("new", "measuring…")];
    assert_eq!(said, cards.map(|(name, size)| (name.to_string(), size.to_string())));
    // A repository says so too, once none of its worktrees is still measured.
    let heading = |list: &Worktrees| match &rows(list)[0] {
        Row::Repository { worktrees, size, .. } => heading_words(*worktrees, *size).in_english(),
        Row::Worktree(_) => panic!("no heading"),
    };
    assert_eq!(heading(&list), "3 worktrees · measuring…");
    let stuck = Worktree { size: DiskSize::Unknown, ..worktree("/h/stuck", "b") };
    let settled = listed(vec![repository("/h/api", vec![stuck, sized("/h/links", Some(19_200))])]);
    assert_eq!(heading(&settled), "2 worktrees · size unknown");
}

#[test]
fn a_card_says_the_daemons_facts_in_the_sidebars_ages() {
    let mut links = committed(worktree("/h/yori-links", "feat/links"), 3 * DAY, 1, 11);
    links.made_at = Some(DAY);
    links.terminals = vec![TerminalId::new("web")];
    // Ages are against the daemon's clock as it answered, whatever
    // this device's says (a machine a year ahead here).
    let mut list = listed(vec![repository("/h/yori", vec![links])]);
    list.now = 3 * DAY + 7_200_000;
    let line = &lines(&list)[0];
    assert_eq!((line.name.as_str(), line.head.in_english().as_str()), ("yori-links", "feat/links"));
    let age = |at: Option<u64>, since: u64| at.map(|at| Age::of(at, &list, Duration::from_secs(since)).short);
    assert_eq!(age(line.made, 0).in_english().as_deref(), Some("2d ago"));
    assert_eq!(age(line.last_commit, 0).in_english().as_deref(), Some("2h ago"));
    // The list held for an hour: its ages have moved on by that.
    assert_eq!(age(line.last_commit, 3600).in_english().as_deref(), Some("3h ago"));
    let against = line.against.as_ref().unwrap();
    assert_eq!(
        (against.base.as_str(), against.ahead().in_english(), against.files().in_english()),
        ("main", "1 ahead".into(), "6 files".into())
    );
    assert_eq!(line.uncommitted, Some(11));
    assert_eq!(line.terminals, [TerminalId::new("web")]);
    assert!(line.marks.is_empty() && !line.is_merged());
}

#[test]
fn marks_come_from_what_the_daemon_said_and_nothing_to_lose_needs_a_comparison() {
    let mut clean = committed(worktree("/h/done", "done"), DAY, 0, 0);
    clean.locked = true;
    let mut detached = worktree("/h/at", "x");
    detached.head = Head::Detached("3f2a9c1d5e6f7a8b".into());
    // Read, with nothing uncommitted, but nothing to compare with.
    detached.state = State::Read(Facts { last_commit_at: None, compared_with: ComparedWith::Head, uncommitted: 0 });
    let mut broken = worktree("/h/broken", "broken");
    broken.state = State::Unreadable { reason: "index file corrupt".into() };
    broken.gone = true;
    let all = lines(&listed(vec![repository("/h/api", vec![clean, detached, broken])]));
    let of = |name: &str| all.iter().find(|l| l.name == name).unwrap();
    assert_eq!(of("done").marks, [Mark::Locked, Mark::NothingToLose]);
    assert!(of("done").is_merged());
    assert_eq!(of("at").marks, [], "not compared: never nothing to lose");
    assert_eq!(of("broken").marks, [Mark::FolderGone]);
    assert_eq!(
        (of("at").head.in_english().as_str(), &of("at").against, of("at").uncommitted),
        ("detached at 3f2a9c1", &None, Some(0))
    );
    assert_eq!(
        (of("broken").unreadable.as_ref().in_english().as_deref(), of("broken").uncommitted),
        (Some("index file corrupt"), None)
    );
}

#[test]
fn the_heading_counts_linked_worktrees_and_says_when_the_search_ran() {
    let mut list = listed(vec![repository("/h/api", vec![worktree("/h/fix", "fix")])]);
    list.searched_at = DAY;
    list.now = DAY + 200_000;
    let since = Duration::from_secs;
    assert_eq!(summary(&list, since(0)).in_english(), "1 linked worktree in 1 repository · searched 3m ago");
    assert_eq!(summary(&list, since(120)).in_english(), "1 linked worktree in 1 repository · searched 5m ago");
    list.cut = true;
    list.repositories.clear();
    list.now = DAY;
    assert_eq!(
        summary(&list, since(0)).in_english(),
        "0 linked worktrees in 0 repositories · searched just now · the search was cut short: there may be more"
    );
}

#[test]
fn a_bare_repository_heads_its_worktrees_as_any_other() {
    let mut bare = repository("/h/api.git", vec![worktree("/h/one", "one")]);
    bare.bare = true;
    let all = rows(&listed(vec![bare]));
    assert!(matches!(&all[0], Row::Repository { bare: true, name, worktrees: 1, .. } if name == "api.git"));
    assert_eq!(all.len(), 2);
}

#[test]
fn a_size_reads_as_the_daemons_command_prints_it() {
    for bytes in [0, 499_999, 500_000, 104_000_000, 999_499_999, 999_500_000, 1_049_999_999, 19_250_000_000] {
        assert_eq!(disk_size(bytes).in_english(), yori_client::worktrees::disk_size(bytes), "{bytes}");
    }
}
