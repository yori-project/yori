use super::*;
use crate::panel::protocol::{API, Action, Request, Snapshot};
use crate::panel::runtime::{WITHIN, cpu::Process, reap};
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::time::Duration;

#[test]
#[ignore = "native Apple silicon stress test with the local Rust test guest"]
fn idle_spin_and_unresponsive_guests_are_reaped() {
    let root = std::env::temp_dir().join(format!("panel-cpu-test-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let binary = root.join("guest");
    let status = std::process::Command::new("rustc")
        .args(["--edition=2024", "-Dwarnings", "-o"])
        .arg(&binary)
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cpu_guest.rs"))
        .status()
        .unwrap();
    assert!(status.success());
    exited_guest_cannot_be_activated(&binary);
    suspended_helper_does_not_hold_up_close(&binary);
    stop_idle_spin(&binary);
    stop_without_host_progress(&binary, b"active\n");
    stop_without_host_progress(&binary, b"large\n");
    for partial in [b"\0\0".as_slice(), b"\0\0\0\x06act"] {
        let mut helper = Supervisor::launch(&binary).unwrap();
        let child = only_guest(helper.process().id());
        helper.socket().write_all(partial).unwrap();
        assert_reaped(helper);
        assert_gone(child);
    }
    for request in [b"active\n".as_slice(), b"stall\n"] {
        let mut guest = Supervisor::launch(&binary).unwrap();
        assert_eq!(guest.exchange(b"wait\n", Instant::now() + WITHIN).unwrap(), b"ready");
        let deadline = Instant::now() + Duration::from_millis(300);
        let child = only_guest(guest.process().id());
        assert_eq!(guest.exchange(request, deadline).unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_reaped(guest);
        assert_gone(child);
        assert!(Instant::now() < deadline + Duration::from_secs(1));
    }
    std::fs::remove_dir_all(root).unwrap();
}

fn exited_guest_cannot_be_activated(binary: &Path) {
    let mut helper = Supervisor::launch(binary).unwrap();
    let child = only_guest(helper.process().id());
    let _ = helper.exchange(b"exit\n", Instant::now() + WITHIN);
    std::thread::sleep(Duration::from_millis(10));
    let alive = helper.check_running();
    assert_reaped(helper);
    assert_gone(child);
    assert!(alive.is_err(), "a quiet socket does not establish that the guest is still running");
}

fn suspended_helper_does_not_hold_up_close(binary: &Path) {
    let mut helper = Supervisor::launch(binary).unwrap();
    let pid = helper.process().id() as libc::pid_t;
    let child = only_guest(helper.process().id());
    // SAFETY: stop only the direct child of this test. Resume it before asserting on close.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGSTOP) }, 0);
    let (closed, receiver) = std::sync::mpsc::channel();
    let closer = std::thread::spawn(move || {
        drop(helper);
        closed.send(()).unwrap();
    });
    let bounded = receiver.recv_timeout(Duration::from_secs(1));
    // SAFETY: the suspended child cannot be reaped until it resumes.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGCONT) }, 0);
    closer.join().unwrap();
    bounded.expect("a stopped supervisor must not hold the panel lease indefinitely");
    let deadline = Instant::now() + WITHIN;
    // SAFETY: signal zero only observes the process.
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_gone(pid);
    assert_gone(child);
}

fn stop_without_host_progress(binary: &Path, request: &[u8]) {
    let mut helper = Supervisor::launch(binary).unwrap();
    let child = only_guest(helper.process().id());
    assert_eq!(helper.exchange(b"ignore\n", Instant::now() + WITHIN).unwrap(), b"ready");
    let started = Instant::now();
    helper.socket().write_all(&(request.len() as u32).to_be_bytes()).unwrap();
    helper.socket().write_all(request).unwrap();
    // The owner neither reads nor closes its socket while work is pending.
    reap(helper.process(), started + WITHIN + Duration::from_secs(2)).unwrap();
    assert!(started.elapsed() >= WITHIN - Duration::from_millis(20));
    assert_reaped(helper);
    assert_gone(child);
}

fn stop_idle_spin(binary: &Path) {
    let mut guest = Supervisor::launch(binary).unwrap();
    assert_eq!(guest.exchange(b"ignore\n", Instant::now() + WITHIN).unwrap(), b"ready");
    let child = only_guest(guest.process().id());
    let started = Instant::now();
    assert_eq!(guest.exchange(b"idle\n", started + WITHIN).unwrap(), b"ready");
    reap(guest.process(), started + WITHIN).unwrap();
    let elapsed = started.elapsed();
    eprintln!("idle spin stopped after {elapsed:?}");
    assert_reaped(guest);
    assert_gone(child);
    assert!(elapsed >= Duration::from_millis(100));
    assert!(elapsed < WITHIN);
}

#[test]
#[ignore = "sustained native editing past the previous lifetime limit"]
fn notebook_keeps_editing_past_five_cpu_seconds() {
    let root = std::env::temp_dir().join(format!("panel-notebook-test-{}", std::process::id()));
    let dir = Directory::lock(root.clone()).unwrap();
    let package = crate::panel::package::fixtures().into_iter().find(|p| p.id == "notebook").unwrap();
    let asset = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(&package.asset);
    cache::install(&dir, &package.digest, |_| Ok(std::fs::read(asset).unwrap()), |_| Ok(())).unwrap();
    let installed = Installed { directory: dir, package: &package };
    let (_sender, requests) = std::sync::mpsc::sync_channel(1);
    let executable = installed.verified_executable(&requests).unwrap();
    let mut guest = Supervisor::launch(&executable).unwrap();
    let mut view = guest.turn(Snapshot::default().opening().unwrap(), Instant::now() + WITHIN).unwrap();
    let started = Instant::now();
    let process = Process::new(only_guest(guest.process().id()) as u32).unwrap();
    let mut consumed = Duration::ZERO;
    for turn in 1..=50_000 {
        let mut fields = view.fields();
        fields[0].value = turn.to_string();
        fields[1].value = "a".repeat(8192);
        let action = Action::Submit { id: if turn < 32 { 3 } else { 1 } };
        let request = Request { api: API, turn, action, fields, state: String::new() };
        view = guest.turn(request, Instant::now() + WITHIN).unwrap();
        if turn >= 32 {
            assert_eq!(view.fields()[0].value, turn.to_string());
        }
        consumed = process.cpu().unwrap();
        if consumed > Duration::from_secs(6) {
            break;
        }
    }
    eprintln!("{} turns in {:?}, CPU {consumed:?}", view.turn, started.elapsed());
    assert_reaped(guest);
    assert!(consumed > Duration::from_secs(5));
    drop(installed);
    std::fs::remove_dir_all(root).unwrap();
}
