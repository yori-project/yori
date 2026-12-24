//! Tests of the reporting as a whole, against a stand-in for the
//! collector on this machine.

use super::*;
use crate::model::workspace::app_version;
use crate::model::workspace::usage::{OwnedMachine, ReachedMachine};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};
use yori_client::{System, UsageId};
use yori_version::Version;

/// Longer than anything here takes.
const SOON: Duration = Duration::from_secs(20);
/// How long a test gives something that must not happen.
const NEVER: Duration = Duration::from_millis(300);

/// A reporting app with a scratch home and a stand-in collector.
struct Scene {
    home: PathBuf,
    usage: Usage,
    /// The rounds the reporting asked the machines for.
    asked: mpsc::Receiver<u64>,
    collector: TcpListener,
}

/// A report as it arrived, its sender waiting for the answer.
struct Arrived {
    head: String,
    body: serde_json::Value,
    from: TcpStream,
}

impl Arrived {
    fn answer(mut self, status: &str) {
        write!(self.from, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    }
}

impl Scene {
    fn new(name: &str, consent: UsageReports) -> Scene {
        let home = std::env::temp_dir().join(format!("yori-usage-scene-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let (usage, asked) = start(&home, consent, &listener);
        Scene { home, usage, asked, collector: listener }
    }

    /// The app started again with the same home.
    fn starts_again(&mut self, consent: UsageReports) {
        (self.usage, self.asked) = start(&self.home, consent, &self.collector);
    }

    fn file(&self) -> PathBuf {
        self.home.join("usage.json")
    }

    /// The person uses the app, and the machines asked for are given.
    fn is_used(&mut self) {
        self.usage.note_use();
        let round = self.asked.recv_timeout(SOON).expect("a report is due");
        let told = Some(UsageId([5; UsageId::BYTES]));
        let reached = Some(ReachedMachine { sessions: 2, system: Some(System::Linux), release: Some("0.1.31".into()) });
        let machines = vec![OwnedMachine { key: "local".into(), told, reached }];
        self.usage.machines_gathered(Gathered { round, machines, complete: true });
    }

    /// The person uses the app, and no machine is asked for.
    fn is_used_with_nothing_due(&mut self) {
        self.usage.note_use();
        assert_eq!(self.asked.recv_timeout(NEVER).ok(), None);
        self.gets_nothing();
    }

    fn gets_a_report(&self) -> Arrived {
        self.connection(SOON).map(arrived).expect("a report")
    }

    fn gets_nothing(&self) {
        assert!(self.connection(NEVER).is_none(), "the collector was contacted");
    }

    fn connection(&self, within: Duration) -> Option<TcpStream> {
        let end = Instant::now() + within;
        while Instant::now() < end {
            if let Ok((stream, _)) = self.collector.accept() {
                stream.set_nonblocking(false).unwrap();
                return Some(stream);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn start(home: &Path, consent: UsageReports, collector: &TcpListener) -> (Usage, mpsc::Receiver<u64>) {
    let (ask, asked) = mpsc::channel();
    let address = format!("http://{}/v2/report", collector.local_addr().unwrap());
    let collector = Collector::stand_in(address);
    assert!(collector.is_some());
    (Usage::reporting_to(collector, home.join("usage.json"), consent, asking(ask)), asked)
}

/// Tell `ask` each round the machines are asked for, while the test listens.
fn asking(ask: mpsc::Sender<u64>) -> impl Fn(u64) + Send + 'static {
    move |round| {
        let _ = ask.send(round);
    }
}

fn arrived(stream: TcpStream) -> Arrived {
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut head).unwrap(), 0, "cut short: {head}");
    }
    let head = head.to_ascii_lowercase();
    let length = head.lines().find_map(|l| l.strip_prefix("content-length: ")).expect("a length").parse().unwrap();
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    Arrived { head, body: serde_json::from_slice(&body).unwrap(), from: reader.into_inner() }
}

/// Wait until `so`.
fn until(what: &str, so: impl Fn() -> bool) {
    let end = Instant::now() + SOON;
    while !so() {
        assert!(Instant::now() < end, "never {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn saved(file: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(file).unwrap_or_default()).unwrap_or_default()
}

#[test]
fn a_day_of_use_sends_one_report_and_a_restart_sends_none() {
    let mut scene = Scene::new("one", UsageReports::On);
    scene.gets_nothing();
    assert!(!scene.file().exists(), "open but unused, it has no ID");
    scene.is_used();
    let report = scene.gets_a_report();
    assert!(report.head.starts_with("post /v2/report http/1.1\r\n"), "{}", report.head);
    assert!(report.head.contains("\r\nuser-agent: yori\r\n"), "{}", report.head);
    let install = saved(&scene.file())["install"].clone();
    let machine = serde_json::json!({ "id": "05".repeat(16), "sessions": 2, "system": "linux", "version": "0.1.31" });
    let system = std::env::consts::OS;
    let mut expected = serde_json::json!({ "install": install, "system": system, "machines": [machine] });
    let app = Version::parse(app_version());
    if app.released {
        expected["version"] = app.release.into();
    }
    assert_eq!(report.body, expected);
    assert!(saved(&scene.file())["reported"].is_null(), "not before it is taken");
    report.answer("204 No Content");
    until("written as reported", || !saved(&scene.file())["reported"].is_null());
    scene.is_used_with_nothing_due();
    scene.starts_again(UsageReports::On);
    scene.is_used_with_nothing_due();
}

#[test]
fn only_a_204_is_taken_and_a_redirect_isnt_followed() {
    for status in ["200 OK", "302 Found\r\nLocation: /elsewhere", "429 Too Many Requests", "503 Service Unavailable"] {
        let mut scene = Scene::new("refused", UsageReports::On);
        scene.is_used();
        let report = scene.gets_a_report();
        let install = report.body["install"].clone();
        report.answer(status);
        scene.gets_nothing();
        assert!(saved(&scene.file())["reported"].is_null(), "{status}");
        // The next start tries again, as the same install.
        scene.starts_again(UsageReports::On);
        scene.is_used();
        assert_eq!(scene.gets_a_report().body["install"], install, "{status}");
    }
}

#[test]
fn off_sends_nothing_and_deletes_the_file_at_the_start_too() {
    let mut scene = Scene::new("off", UsageReports::On);
    scene.is_used();
    scene.gets_a_report().answer("204 No Content");
    until("written as reported", || !saved(&scene.file())["reported"].is_null());
    scene.usage.follow(UsageReports::Off);
    until("deleted", || !scene.file().exists());
    scene.is_used_with_nothing_due();
    std::fs::write(scene.file(), "{}").unwrap();
    scene.starts_again(UsageReports::Off);
    until("deleted at the start", || !scene.file().exists());
    scene.is_used_with_nothing_due();
}

#[test]
fn an_unknown_setting_sends_nothing_and_keeps_the_id() {
    let mut scene = Scene::new("unknown", UsageReports::On);
    scene.is_used();
    let report = scene.gets_a_report();
    let install = report.body["install"].clone();
    report.answer("503 Service Unavailable");
    scene.usage.follow(UsageReports::Unknown);
    scene.is_used_with_nothing_due();
    scene.starts_again(UsageReports::Unknown);
    scene.is_used_with_nothing_due();
    assert_eq!(saved(&scene.file())["install"], install);
    // Known again, it is the same install.
    scene.usage.follow(UsageReports::On);
    scene.is_used();
    assert_eq!(scene.gets_a_report().body["install"], install);
}

#[test]
fn turning_off_while_a_send_is_under_way_leaves_no_file() {
    let mut scene = Scene::new("in-flight", UsageReports::On);
    scene.is_used();
    let report = scene.gets_a_report();
    let install = report.body["install"].clone();
    scene.usage.follow(UsageReports::Off);
    until("deleted", || !scene.file().exists());
    report.answer("204 No Content");
    std::thread::sleep(NEVER);
    assert!(!scene.file().exists(), "the answer brought it back");
    // On again: a new install, due today though the old one was taken.
    scene.usage.follow(UsageReports::On);
    scene.is_used();
    assert_ne!(scene.gets_a_report().body["install"], install);
}

#[test]
fn an_install_that_cant_be_kept_is_never_reported() {
    let mut scene = Scene::new("unwritable", UsageReports::On);
    std::fs::create_dir_all(scene.file().join("in the way")).unwrap();
    scene.is_used();
    scene.gets_nothing();
}

#[test]
fn a_build_with_no_collector_never_asks_makes_an_id_or_sends() {
    let mut scene = Scene::new("no-collector", UsageReports::On);
    let (ask, asked) = mpsc::channel();
    scene.usage = Usage::reporting_to(None, scene.file(), UsageReports::On, asking(ask));
    scene.asked = asked;
    scene.is_used_with_nothing_due();
    assert!(!scene.usage.is_on() && !scene.file().exists());
}

#[test]
fn turned_off_by_the_person_it_stays_off_until_the_file_is_read_after_that_write() {
    let mut scene = Scene::new("turned-off", UsageReports::On);
    // The press that turns them off, the day's first, and only then use.
    scene.usage.turn_off();
    scene.usage.turning_off_by(7);
    scene.is_used_with_nothing_due();
    // The file as it was, read before the write; and another write done.
    scene.usage.follow(UsageReports::On);
    scene.usage.written(6);
    scene.usage.follow(UsageReports::On);
    scene.is_used_with_nothing_due();
    // It couldn't be saved: still off, until the file is read again.
    scene.usage.written(7);
    scene.is_used_with_nothing_due();
    scene.usage.follow(UsageReports::On);
    scene.is_used();
    scene.gets_a_report();
}
