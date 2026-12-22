//! Newline framing prevents a guest from subdividing one request into unlimited fuel.
use crate::{error, runtime::Error};
use std::io::{self, BufRead, Read, Write};

pub(super) const MAX_LINE: usize = 2 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Turns {
    incoming: Vec<u8>,
    offset: usize,
    outgoing: Vec<u8>,
}

impl Turns {
    pub(super) fn receive(&mut self, dest: &mut [u8]) -> Result<ReadCount, Error> {
        let fresh = self.incoming.is_empty();
        if fresh {
            io::stdin()
                .lock()
                .take((MAX_LINE + 1) as u64)
                .read_until(b'\n', &mut self.incoming)
                .map_err(|_| error("input failed"))?;
            if self.incoming.is_empty() {
                return Ok(ReadCount::Partial(0));
            }
            if !self.incoming.ends_with(b"\n") {
                return Err(error("invalid request"));
            }
        }
        let remaining = &self.incoming[self.offset..];
        if remaining.is_empty() {
            return Err(error("reply required"));
        }
        let count = dest.len().min(remaining.len());
        dest[..count].copy_from_slice(&remaining[..count]);
        self.offset += count;
        Ok(if fresh { ReadCount::First(count) } else { ReadCount::Partial(count) })
    }

    pub(super) fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if self.offset == 0 || self.offset != self.incoming.len() || self.outgoing.len() + bytes.len() > MAX_LINE + 1 {
            return Err(error("invalid reply"));
        }
        match bytes.iter().position(|&byte| byte == b'\n') {
            None => self.outgoing.extend_from_slice(bytes),
            Some(end) if end + 1 == bytes.len() => {
                self.outgoing.extend_from_slice(bytes);
                let mut output = io::stdout().lock();
                output.write_all(&self.outgoing).and_then(|_| output.flush()).map_err(|_| error("output failed"))?;
                self.incoming.clear();
                self.outgoing.clear();
                self.offset = 0;
            }
            _ => return Err(error("excess replies")),
        }
        Ok(())
    }
}

pub(super) enum ReadCount {
    First(usize),
    Partial(usize),
}
