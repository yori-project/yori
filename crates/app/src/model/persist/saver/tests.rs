use super::super::COPY_FILE;
use super::super::made::{are, state, windows};
use super::super::tests::Folder;
use super::*;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long the saver's thread may take to save.
const WAIT: Duration = Duration::from_secs(10);

#[test]
fn what_is_wrong_with_saving_is_told_when_it_changes_and_once_it_is_over() {
    let folder = Folder::new("saver");
    let blocked = folder.0.join(format!("{COPY_FILE}.new"));
    std::fs::create_dir(&blocked).unwrap();
    let (tell, told) = mpsc::channel();
    let saver = Saver::start(Store::open(&folder.0).store, move |problem| {
        let _ = tell.send(problem);
    })
    .unwrap();
    let next = || told.recv_timeout(WAIT).expect("told");
    saver.save(state(&[("w1", &["a"])]));
    assert!(next().is_some_and(|why| why.in_english().contains("couldn't be written")));
    // The same again isn't told again: the next heard is that it is over.
    saver.save(state(&[("w1", &["b"])]));
    let asked = Instant::now();
    while folder.read().is_none_or(|saved| windows(&saved) != are(&[("w1", "b")])) {
        assert!(asked.elapsed() < WAIT, "it is saved again");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::remove_dir(&blocked).unwrap();
    saver.save(state(&[("w1", &["c"])]));
    assert_eq!(next(), None);
    drop(saver);
    assert_eq!(windows(&folder.read().unwrap()), are(&[("w1", "c")]), "on the disk once it is dropped");
}
