//! Removing a panel straight after closing it.
use super::*;
use crate::language::messages::extensions as says;
use crate::panel::{
    Stage,
    session::{Ended, Session, Start},
};
use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

const CHILD: &str = "panel::runtime::handover::tests::closing::a_removal_waits_for_the_closing_panel";

#[test]
fn removal_waits_for_the_panel_it_follows() {
    let home = std::env::temp_dir().join(format!("handover-closing-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let (passed, said) = run_alone(CHILD, Some(&home), &home);
    fs::remove_dir_all(home).unwrap();
    assert!(passed, "{said}");
}

#[test]
#[ignore = "run by removal_waits_for_the_panel_it_follows"]
fn a_removal_waits_for_the_closing_panel() {
    let panel = installed_native();
    let lease = discovery::lease(&panel.repository).unwrap();
    assert_eq!(removed(&panel, &mut None), Err(says::open_elsewhere()), "another window's panel");
    let (running, ended) = mpsc::channel();
    let closing = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop((lease, running));
    });
    assert_eq!(removed(&panel, &mut Some(Mutex::new(ended))), Ok(()));
    closing.join().unwrap();
    assert!(discovery::installed(&panel.repository).unwrap().is_none());
}

fn removed(panel: &Package, last: &mut Option<Ended>) -> Result<()> {
    let (sender, answers) = mpsc::channel();
    let stage =
        Session::start(Arc::new(panel.clone()), Start::Remove, last, move |delivery| sender.send(delivery).is_ok());
    let answer = answers.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(stage, Stage::Pending(_)));
    answer.result.map(|answer| assert!(matches!(answer, crate::panel::Response::Removed)))
}
