//! The pane bar's git reads' tests.

use super::*;

fn build() -> MachineId {
    MachineId::new("4f2c91d077aba91e")
}

fn repo(root: &str, added: u64) -> Result<GitRead, String> {
    Ok(GitRead::Repository(Status {
        root: root.into(),
        branch: Some("main".into()),
        added,
        removed: 1,
        ..Status::default()
    }))
}

fn reads(asks: &[Ask]) -> Vec<String> {
    asks.iter()
        .filter_map(|a| match a {
            Ask::Read(_, f) => Some(f.display().to_string()),
            Ask::Check(_) => None,
        })
        .collect()
}

#[test]
fn git_is_checked_once_before_the_first_read_and_a_folder_shows_its_repository() {
    let (mut g, now, m) = (Git::default(), Instant::now(), build());
    assert_eq!(g.pending(), 0, "nothing asked yet");
    g.want(&m, Path::new("/r"), Why::Shown, now);
    assert_eq!(g.take_asks(), [Ask::Check(m.clone())], "nothing read before git is known to be there");
    g.want(&m, Path::new("/r/src"), Why::Shown, now);
    assert!(g.take_asks().is_empty(), "checked once");
    assert_eq!(g.pending(), 3, "the check, and two reads waiting behind it");
    g.on_check(&m, Ok(true));
    assert_eq!(reads(&g.take_asks()), ["/r", "/r/src"]);
    assert_eq!(g.pending(), 2, "two reads not back yet");
    assert!(g.on_read(&m, Path::new("/r"), repo("/r", 3), now));
    assert!(g.on_read(&m, Path::new("/r/src"), repo("/r", 3), now));
    assert_eq!(g.pending(), 0, "every answer has come");
    assert_eq!(g.status(&m, Path::new("/r/src")).map(|s| s.added), Some(3));
    assert!(g.status(&m, Path::new("/elsewhere")).is_none());
    // Not a repository: nothing shows.
    g.want(&m, Path::new("/"), Why::Shown, now);
    g.take_asks();
    g.on_read(&m, Path::new("/"), Ok(GitRead::NotARepository), now);
    assert!(g.status(&m, Path::new("/")).is_none());
}

#[test]
fn a_machine_without_git_reads_nothing_until_focus_checks_again() {
    let (mut g, now, m) = (Git::default(), Instant::now(), build());
    g.want(&m, Path::new("/r"), Why::Shown, now);
    g.take_asks();
    g.on_check(&m, Ok(false));
    assert!(g.take_asks().is_empty() && g.no_git(&m));
    g.want(&m, Path::new("/r"), Why::Quiet, now);
    assert!(g.take_asks().is_empty());
    g.on_focus();
    g.want(&m, Path::new("/r"), Why::Focus, now);
    assert_eq!(g.take_asks(), [Ask::Check(m.clone())]);
    g.on_check(&m, Ok(true));
    assert_eq!(reads(&g.take_asks()), ["/r"]);
}

#[test]
fn output_reads_a_repository_at_most_once_every_5_s_and_the_held_read_comes_when_due() {
    let (mut g, t0, m) = (Git::default(), Instant::now(), build());
    g.want(&m, Path::new("/r"), Why::Shown, t0);
    g.on_check(&m, Ok(true));
    g.take_asks();
    g.on_read(&m, Path::new("/r"), repo("/r", 1), t0);
    let t1 = t0 + Duration::from_secs(2);
    g.want(&m, Path::new("/r"), Why::Quiet, t1);
    assert!(g.take_asks().is_empty(), "within 5 s of the last");
    assert_eq!(g.tick(t1), Some(t0 + EVERY), "a deadline, only because output asked");
    assert!(g.take_asks().is_empty());
    assert_eq!(g.tick(t0 + EVERY), None);
    assert_eq!(reads(&g.take_asks()), ["/r"]);
    // Nothing more pending: no deadline, so an idle window wakes for nothing.
    g.on_read(&m, Path::new("/r"), repo("/r", 2), t0 + EVERY);
    assert_eq!(g.tick(t0 + Duration::from_secs(60)), None);
    assert!(g.take_asks().is_empty());
    // Other reasons aren't held back.
    g.want(&m, Path::new("/r"), Why::Focus, t0 + EVERY + Duration::from_secs(1));
    assert_eq!(reads(&g.take_asks()), ["/r"]);
}

#[test]
fn one_read_per_repository_at_a_time_and_one_asked_meanwhile_follows_it() {
    let (mut g, now, m) = (Git::default(), Instant::now(), build());
    g.want(&m, Path::new("/r"), Why::Shown, now);
    g.on_check(&m, Ok(true));
    g.take_asks();
    g.want(&m, Path::new("/r"), Why::Focus, now);
    assert!(g.take_asks().is_empty(), "already being read");
    g.on_read(&m, Path::new("/r"), repo("/r", 1), now);
    assert_eq!(reads(&g.take_asks()), ["/r"], "read again once back: it may have changed meanwhile");
    // A failed read keeps what showed.
    assert!(!g.on_read(&m, Path::new("/r"), Err("took longer than 10 s".into()), now));
    assert_eq!(g.status(&m, Path::new("/r")).map(|s| s.added), Some(1));
}

#[test]
fn at_most_4_reads_run_on_a_machine_and_at_most_64_wait_oldest_first() {
    let (mut g, now, m) = (Git::default(), Instant::now(), build());
    g.want(&m, Path::new("/0"), Why::Shown, now);
    g.on_check(&m, Ok(true));
    for i in 1..100 {
        g.want(&m, &PathBuf::from(format!("/{i}")), Why::Shown, now);
    }
    assert_eq!(reads(&g.take_asks()), ["/0", "/1", "/2", "/3"]);
    g.on_read(&m, Path::new("/1"), Ok(GitRead::NotARepository), now);
    assert_eq!(reads(&g.take_asks()), ["/4"], "the oldest waiting next");
    // 64 waited behind the four; the rest weren't queued.
    let waiting = &g.machines[&m].waiting;
    assert_eq!(waiting.len(), WAITING - 1);
    assert!(waiting.iter().any(|f| f == Path::new("/67")));
    assert!(!waiting.iter().any(|f| f == Path::new("/68")));
    // Another machine has its own four.
    let other = MachineId::new("aaaa");
    g.want(&other, Path::new("/x"), Why::Shown, now);
    g.on_check(&other, Ok(true));
    assert_eq!(reads(&g.take_asks()), ["/x"]);
}
