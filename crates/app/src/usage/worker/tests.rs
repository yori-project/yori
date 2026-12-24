//! Tests of what the thread does with a consent withdrawn before it hears
//! so: the window's word counts from the moment it is given.

use super::*;
use crate::model::workspace::usage::{OwnedMachine, ReachedMachine};
use std::net::TcpListener;
use std::time::Duration;

/// How long a connection that must not come is given.
const NEVER: Duration = Duration::from_millis(300);

/// A thread's worker, run by hand, with reports on and one due whose
/// machines are asked for.
struct Scene {
    home: PathBuf,
    worker: Worker,
    shared: SharedConsent,
    collector: TcpListener,
}

impl Scene {
    fn new(name: &str) -> Scene {
        let home = std::env::temp_dir().join(format!("yori-usage-worker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let collector = TcpListener::bind("127.0.0.1:0").unwrap();
        collector.set_nonblocking(true).unwrap();
        let address = format!("http://{}/v2/report", collector.local_addr().unwrap());
        let shared = SharedConsent::new(UsageReports::On);
        let (answers, _) = mpsc::channel();
        let file = home.join("usage.json");
        let mut worker = Worker::new(Collector::stand_in(address), file, shared.clone(), answers, Box::new(|_| {}));
        worker.hear(Heard::Consent(shared.now()));
        worker.hear(Heard::Used(UtcDay::today()));
        Scene { home, worker, shared, collector }
    }

    /// The machines asked for are given: what is left to do is to send.
    fn machines_come(&mut self) {
        let reached = Some(ReachedMachine { sessions: 1, ..ReachedMachine::default() });
        let machines = vec![OwnedMachine { key: "local".into(), told: None, reached }];
        // The report under way began the second round: the first is the setting's.
        self.worker.hear(Heard::Gathered(Gathered { round: 2, machines, complete: true }));
    }

    fn is_contacted(&self) -> bool {
        std::thread::sleep(NEVER);
        self.collector.accept().is_ok()
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

#[test]
fn machines_heard_of_after_reports_are_turned_off_but_before_that_is_heard_start_no_send() {
    let mut scene = Scene::new("on");
    scene.machines_come();
    assert!(scene.is_contacted(), "with reports on they do");
    for again in [None, Some(UsageReports::On)] {
        let mut scene = Scene::new("withdrawn");
        scene.shared.change(UsageReports::Off).unwrap();
        // On again isn't the consent the report began with.
        again.map(|on| scene.shared.change(on).unwrap());
        scene.machines_come();
        assert!(!scene.is_contacted(), "then {again:?}");
        assert!(!scene.home.join("usage.json").exists(), "and no ID is made");
    }
}
