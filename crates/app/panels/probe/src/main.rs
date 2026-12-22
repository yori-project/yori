//! Test executable for an independent host sandbox check. Never packaged.
use std::fs::File;
use std::io::{self, BufRead, Read};
use std::net::UdpSocket;

fn main() -> io::Result<()> {
    let mut line = String::new();
    io::stdin().lock().take(4097).read_line(&mut line)?;
    match line.trim() {
        "partial" => print!("missing newline"),
        "eof" => return Ok(()),
        "stall" => std::thread::park(),
        "oversize" => println!("{}", "x".repeat(2 * 1024 * 1024 + 1)),
        "probe" => probe(),
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    Ok(())
}

fn probe() {
    assert!(std::env::vars_os().all(|(key, value)| key == "PWD" && value == "/"));
    check_descriptors();
    let canary = if cfg!(target_os = "macos") { "/etc/hosts" } else { "/panel" };
    assert_eq!(File::open(canary).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(UdpSocket::bind("127.0.0.1:0").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    // Test process creation itself, independently of mounted programs.
    // SAFETY: single-threaded probe. An unexpected child exits immediately.
    let pid = unsafe { libc::fork() };
    if pid == 0 {
        // SAFETY: no Rust cleanup is safe in a fork child.
        unsafe { libc::_exit(1) }
    }
    assert_eq!(pid, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::EPERM));
    println!("denied");
}

#[cfg(target_os = "macos")]
fn check_descriptors() {
    // Darwin poll can report no events for invalid descriptors with an empty event mask.
    for fd in 3..256 {
        // SAFETY: F_GETFD reads a scalar flag without taking ownership of the descriptor.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        assert_eq!(flags, -1, "unexpected open descriptor {fd}");
        assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::EBADF));
    }
}

#[cfg(not(target_os = "macos"))]
fn check_descriptors() {
    let mut extra: Vec<_> = (3..256).map(|fd| libc::pollfd { fd, events: 0, revents: 0 }).collect();
    // SAFETY: poll inspects exactly the initialised entries, without waiting.
    let ready = unsafe { libc::poll(extra.as_mut_ptr(), extra.len() as _, 0) };
    assert_eq!(ready, extra.len() as i32);
    assert!(extra.iter().all(|fd| fd.revents == libc::POLLNVAL));
}
