use super::*;
use std::time::{Duration, Instant};

pub(super) const PROBE: &[u8] = include_bytes!("../../../tests/fixtures/isolation-x86_64-unknown-linux-musl");

#[test]
fn no_sandbox_means_no_child() {
    assert!(Sandbox::launch(PROBE, "/missing/bwrap").is_err());
}

#[test]
fn denies_file_socket_and_process_creation() {
    let mut child = Sandbox::launch(PROBE, BWRAP).unwrap();
    // This one-shot probe exits after writing its reply.
    let reply = pipe::exchange(&mut child.0, b"probe\n", Instant::now() + Duration::from_secs(5)).unwrap();
    assert_eq!(reply, b"denied");
}

#[test]
fn failed_exchanges_release_the_child() {
    for (request, expected) in [
        ("stall\n", io::ErrorKind::TimedOut),
        ("oversize\n", io::ErrorKind::InvalidData),
        ("eof\n", io::ErrorKind::UnexpectedEof),
        ("partial\n", io::ErrorKind::UnexpectedEof),
    ] {
        let mut child = Sandbox::launch(PROBE, BWRAP).unwrap();
        let answer = child.exchange(request.as_bytes(), Instant::now() + Duration::from_millis(500));
        assert_eq!(answer.unwrap_err().kind(), expected, "{request:?}");
        super::cpu_tests::reaped(child);
    }
}

#[test]
fn launch_limits_are_hard_and_expired_deadlines_are_refused() {
    let start = Instant::now();
    let mut child = Sandbox::launch(PROBE, BWRAP).unwrap();
    use std::os::fd::AsRawFd;
    let pinned = std::fs::read_to_string(format!("/proc/self/fdinfo/{}", child.2.as_raw_fd())).unwrap();
    let pid = pinned.lines().find_map(|line| line.strip_prefix("Pid:")).unwrap().trim().parse::<i32>().unwrap();
    for child_pid in [child.0.id() as i32, pid] {
        for (resource, limit) in [(libc::RLIMIT_CPU, 3600), (libc::RLIMIT_CORE, 0), (libc::RLIMIT_AS, 64 * 1024 * 1024)]
        {
            let mut actual = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
            // SAFETY: a read-only query of the launched child's limits, with a valid output buffer.
            let result = unsafe { libc::prlimit(child_pid, resource, std::ptr::null(), &mut actual) };
            assert_eq!(result, 0);
            assert_eq!((actual.rlim_cur, actual.rlim_max), (limit, limit));
        }
    }
    assert_eq!(child.exchange(b"probe\n", start).unwrap_err().kind(), io::ErrorKind::TimedOut);
}

#[test]
fn a_launcher_that_exits_before_starting_the_panel_cannot_complete_a_turn() {
    assert!(Sandbox::launch(PROBE, "/usr/bin/false").is_err());
}

#[test]
#[ignore = "manual lifetime CPU diagnostic with a real sandboxed example"]
fn repeated_edits_under_the_lifetime_cap() {
    use crate::panel::protocol::{API, Action};
    let mut sandbox =
        Sandbox::launch(include_bytes!("../../../tests/fixtures/notebook-v4-x86_64-unknown-linux-musl"), BWRAP)
            .unwrap();
    let start = Instant::now();
    let mut view = sandbox.turn(Snapshot::default().opening().unwrap(), Instant::now() + WITHIN).unwrap();
    for turn in 1..=10000 {
        let mut fields = view.fields();
        fields[0].value = turn.to_string();
        fields[1].value = "a".repeat(8192);
        let action = Action::Submit { id: if turn < 32 { 3 } else { 1 } };
        let request = Request { api: API, turn, action, fields, state: String::new() };
        let before = Instant::now();
        match sandbox.turn(request, before + WITHIN) {
            Ok(next) => {
                assert_eq!(next.turn, turn);
                if turn >= 32 {
                    assert_eq!(next.fields()[0].value, turn.to_string());
                }
                view = next;
            }
            Err(why) => panic!(
                "{why:?} on turn {turn}, wall {:?}, last exchange {:?}, CPU {:?}",
                start.elapsed(),
                before.elapsed(),
                sandbox.1.as_ref().unwrap().last_cpu()
            ),
        }
    }
    let cpu = sandbox.1.as_ref().unwrap().last_cpu();
    eprintln!("{} turns in {:?}, guest CPU {cpu:?}", view.turn, start.elapsed());
    assert!(cpu > Duration::from_secs(5));
    super::cpu_tests::reaped(sandbox);
}
