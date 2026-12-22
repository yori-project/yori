//! One request in flight. An incomplete frame never reaches the plugin.
use crate::panel::{protocol::MAX_LINE, runtime::pipe};
use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::net::UnixStream,
    },
    time::Instant,
};

pub(super) struct Channel(pub UnixStream);

impl Channel {
    pub fn from_owner() -> io::Result<Self> {
        Self::new(UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?))
    }

    pub fn new(socket: UnixStream) -> io::Result<Self> {
        if !socket.local_addr()?.is_unnamed() || !socket.peer_addr()?.is_unnamed() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        socket.set_nonblocking(true)?;
        Ok(Self(socket))
    }

    pub fn send(&mut self, bytes: &[u8], deadline: Instant) -> io::Result<()> {
        let len = length(bytes.len())?;
        self.write(&(len as u32).to_be_bytes(), deadline)?;
        self.write(bytes, deadline)
    }

    fn write(&mut self, mut remaining: &[u8], deadline: Instant) -> io::Result<()> {
        while !remaining.is_empty() {
            pipe::ready(&self.0, libc::POLLOUT, deadline)?;
            match self.0.write(remaining) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => remaining = &remaining[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    pub fn receive(&mut self, deadline: Instant) -> io::Result<Vec<u8>> {
        let mut header = [0; 4];
        self.read(&mut header, deadline)?;
        let mut bytes = vec![0; length(u32::from_be_bytes(header) as usize)?];
        self.read(&mut bytes, deadline)?;
        Ok(bytes)
    }

    fn read(&mut self, mut remaining: &mut [u8], deadline: Instant) -> io::Result<()> {
        while !remaining.is_empty() {
            pipe::ready(&self.0, libc::POLLIN, deadline)?;
            match self.0.read(remaining) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => remaining = &mut remaining[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    pub fn quiet(&self) -> bool {
        matches!(state(&self.0), State::Quiet)
    }

    pub fn pending(&self, deadline: Instant) -> io::Result<bool> {
        match pipe::ready(&self.0, libc::POLLIN, deadline) {
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(false),
            Err(e) => Err(e),
            Ok(()) => Ok(true),
        }
    }
}

fn length(n: usize) -> io::Result<usize> {
    (1..=MAX_LINE + 1).contains(&n).then_some(n).ok_or(io::ErrorKind::InvalidData.into())
}

pub(in crate::panel::runtime::mac) fn disconnected(socket: &UnixStream) -> bool {
    matches!(state(socket), State::Closed)
}

enum State {
    Quiet,
    Pending,
    Closed,
}

fn state(socket: &UnixStream) -> State {
    // A Darwin stream can report readable EOF without POLLHUP. Peek so
    // the memory monitor never consumes bytes intended for the relay.
    let mut byte = 0u8;
    // SAFETY: the socket is nonblocking and the one-byte destination is live.
    match unsafe { libc::recv(socket.as_raw_fd(), std::ptr::addr_of_mut!(byte).cast(), 1, libc::MSG_PEEK) } {
        -1 if io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock => State::Quiet,
        1 => State::Pending,
        _ => State::Closed,
    }
}
