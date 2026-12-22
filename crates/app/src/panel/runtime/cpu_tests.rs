use super::*;
use std::process::Command;

fn spin_guest() -> &'static [u8] {
    static GUEST: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    GUEST.get_or_init(build_guest)
}

fn build_guest() -> Vec<u8> {
    use std::os::unix::fs::DirBuilderExt;
    let path = std::env::temp_dir().join(format!("panel-cpu-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    let binary = path.join("guest");
    let status = Command::new("rustc")
        .args(["--edition=2024", "--target=x86_64-unknown-linux-musl", "-Dwarnings", "-o"])
        .arg(&binary)
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cpu_guest.rs"))
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = std::fs::read(binary).unwrap();
    std::fs::remove_dir_all(path).unwrap();
    bytes
}

pub(super) fn reaped(child: Sandbox) {
    let pid = child.0.id() as libc::pid_t;
    let guest = child.2.try_clone().unwrap();
    drop(child);
    pipe::ready(&guest, libc::POLLIN, Instant::now() + Duration::from_millis(100)).unwrap();
    // SAFETY: read the wait status only for this test's child.
    assert_eq!(unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) }, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ECHILD));
}

#[test]
#[ignore = "requires the static Linux Rust target"]
fn idle_cpu_is_bounded_but_waiting_costs_nothing() {
    let bytes = spin_guest();
    let mut child = Sandbox::launch(bytes, BWRAP).unwrap();
    assert_eq!(child.exchange(b"wait\n", Instant::now() + WITHIN).unwrap(), b"ready");
    std::thread::sleep(Duration::from_millis(350));
    assert_eq!(child.exchange(b"idle\n", Instant::now() + WITHIN).unwrap(), b"ready");
    let stopped = pipe::ready(&child.2, libc::POLLIN, Instant::now() + Duration::from_secs(2));
    let cpu = child.1.as_ref().unwrap().last_cpu();
    eprintln!("idle spin stopped at {cpu:?} total CPU");
    assert!(cpu >= Duration::from_millis(100));
    reaped(child);
    stopped.expect("idle spin must be stopped independently of the worker");
}

#[test]
#[ignore = "requires the static Linux Rust target and two real deadlines"]
fn busy_and_stalled_guests_have_the_same_absolute_deadline() {
    let bytes = spin_guest();
    for request in [b"active\n".as_slice(), b"stall\n"] {
        let mut child = Sandbox::launch(bytes, BWRAP).unwrap();
        let start = Instant::now();
        let outcome = child.exchange(request, start + WITHIN);
        let elapsed = start.elapsed();
        eprintln!("exchange elapsed {elapsed:?}, CPU {:?}", child.1.as_ref().unwrap().last_cpu());
        reaped(child);
        assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(elapsed >= Duration::from_millis(4950) && elapsed < Duration::from_secs(6), "{elapsed:?}");
    }
}

#[test]
fn expired_or_unsupervised_work_never_reaches_the_pipe() {
    let child = Sandbox::launch(tests::PROBE, BWRAP).unwrap();
    let guard = child.1.as_ref().unwrap();
    let result = guard.exchange::<()>(Instant::now(), || panic!("expired dispatch"));
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
    assert!(guard.exchange::<()>(Instant::now() + WITHIN, || panic!("retried")).is_err());
    reaped(child);
}

#[test]
fn an_unresponsive_worker_cannot_extend_an_active_deadline() {
    let child = Sandbox::launch(tests::PROBE, BWRAP).unwrap();
    let guard = child.1.as_ref().unwrap();
    let start = Instant::now();
    let result = guard.exchange(start + Duration::from_millis(180), || {
        pipe::ready(&child.2, libc::POLLIN, start + Duration::from_secs(2)).expect("supervisor did not stop guest");
        Ok(())
    });
    assert!(start.elapsed() >= Duration::from_millis(180));
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
    assert!(child.check_running().is_err());
    reaped(child);
}

#[test]
fn failed_supervision_cannot_activate_or_send_another_request() {
    let child = Sandbox::launch(tests::PROBE, BWRAP).unwrap();
    let guard = child.1.as_ref().unwrap();
    guard.interrupt();
    pipe::ready(&child.2, libc::POLLIN, Instant::now() + Duration::from_secs(1)).unwrap();
    assert!(child.check_running().is_err());
    assert!(guard.exchange::<()>(Instant::now() + WITHIN, || panic!("stale dispatch")).is_err());
    reaped(child);
}

#[test]
fn a_pending_draft_is_retained_when_the_supervisor_stops() {
    let mut current = Snapshot::default();
    let latest = Latest::default();
    let fields = vec![crate::panel::protocol::Field { id: 1, value: "last".into() }];
    *latest.lock().unwrap() = Draft::Queued(fields.clone());
    let (tx, rx) = mpsc::channel();
    tx.send(Work::SaveDraft).unwrap();
    tx.send(Work::Submit(current.opening().unwrap())).unwrap();
    assert!(next_action(&rx, &latest, &mut current, &mut None, || true).is_err());
    assert_eq!(current.fields, fields);
    assert!(rx.try_recv().is_err());
    assert!(matches!(*latest.lock().unwrap(), Draft::Closed));
}

#[test]
fn supervisor_stop_preserves_an_edit_accepted_during_save_or_timeout() {
    use crate::panel::protocol::Field;
    for saving in [true, false] {
        let mut current = Snapshot::default();
        let latest = Latest::default();
        let (tx, rx) = mpsc::sync_channel(3);
        if saving {
            *latest.lock().unwrap() = Draft::Queued(vec![Field { id: 1, value: "first".into() }]);
            tx.try_send(Work::SaveDraft).unwrap();
        }
        let fields = vec![Field { id: 1, value: "second".into() }];
        let stopped = || {
            let mut slot = latest.lock().unwrap();
            *slot = Draft::Queued(fields.clone());
            tx.try_send(Work::SaveDraft).unwrap();
            true
        };
        assert!(next_action(&rx, &latest, &mut current, &mut None, stopped).is_err());
        assert_eq!(current.fields, fields);
    }
}

#[test]
fn failed_draft_enqueue_never_claims_a_later_edit_was_accepted() {
    use crate::panel::Session;
    let (sender, receiver) = mpsc::sync_channel(1);
    let session =
        Session { instance: Default::default(), sender: Some(sender), worker: None, latest: Default::default() };
    drop(receiver);
    let bytes = br#"{"api":4,"turn":1,"components":[{"kind":"input","id":1,"label":"Title","value":"edit","multiline":false}],"state":""}"#;
    let view = View::parse(bytes, 1).unwrap();
    assert!(!session.edited(&view));
    assert!(!session.edited(&view));
}
