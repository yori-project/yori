//! One absolute deadline covers both directions, even on partial progress.
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::process::Child;
use std::time::Instant;

use super::super::protocol::MAX_LINE;

pub(super) fn exchange(child: &mut Child, request: &[u8], deadline: Instant) -> io::Result<Vec<u8>> {
    let input = child.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
    let output = child.stdout.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
    if request.len() > MAX_LINE + 1 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut remaining = request;
    while !remaining.is_empty() {
        ready(input, libc::POLLOUT, deadline)?;
        let count = remaining.len().min(4096);
        match input.write(&remaining[..count]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => remaining = &remaining[n..],
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }
    let mut line = vec![0; MAX_LINE + 1];
    let mut used = 0;
    while used < line.len() {
        // A writer that exits can leave unread bytes. Drain them before reporting EOF.
        ready(output, libc::POLLIN | libc::POLLHUP, deadline)?;
        let count = output.read(&mut line[used..])?;
        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let start = used;
        used += count;
        if let Some(offset) = line[start..used].iter().position(|&byte| byte == b'\n') {
            let end = start + offset;
            if end + 1 != used {
                return Err(io::ErrorKind::InvalidData.into());
            }
            return Ok(line[..end].to_vec());
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}

pub(super) fn ready(pipe: &impl AsRawFd, events: i16, deadline: Instant) -> io::Result<()> {
    let mut fd = libc::pollfd { fd: pipe.as_raw_fd(), events, revents: 0 };
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let millis = remaining.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY: fd is a single initialised pollfd, borrowed through this call.
        return match unsafe { libc::poll(&mut fd, 1, millis) } {
            -1 if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted && Instant::now() < deadline => {
                continue;
            }
            -1 => Err(io::Error::last_os_error()),
            0 => Err(io::ErrorKind::TimedOut.into()),
            _ if Instant::now() >= deadline => Err(io::ErrorKind::TimedOut.into()),
            _ if fd.revents & events == 0 => Err(io::ErrorKind::BrokenPipe.into()),
            _ => Ok(()),
        };
    }
}

pub(super) fn nonblocking(child: &Child) -> io::Result<()> {
    set_nonblocking(child.stdin.as_ref().ok_or(io::ErrorKind::BrokenPipe)?)
}

pub(super) fn set_nonblocking(pipe: &impl AsRawFd) -> io::Result<()> {
    let fd = pipe.as_raw_fd();
    // SAFETY: live pipe descriptor with scalar flag arguments.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
