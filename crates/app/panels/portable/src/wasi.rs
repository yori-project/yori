//! Only the imports needed by the Rust command's standard streams. All other imports fail at link time.
use crate::runtime::{Caller, Error, Extern, Linker, Memory};
use crate::{
    command::{FUEL, Host},
    error,
    streams::ReadCount,
};
use std::ops::Range;

const NS: &str = "wasi_snapshot_preview1";
const STDIN: u32 = 0;
const STDOUT: u32 = 1;
const MAX_VECTORS: u32 = 256;
const WORD: usize = size_of::<u32>();

type Guest<'a> = Caller<'a, Host>;

pub(super) fn bind(linker: &mut Linker<Host>) -> Result<(), Error> {
    linker.func_wrap(NS, "fd_read", read)?;
    linker.func_wrap(NS, "fd_write", write)?;
    linker.func_wrap(NS, "environ_sizes_get", empty_environment)?;
    linker.func_wrap(NS, "environ_get", |_: u32, _: u32| 0_i32)?;
    linker.func_wrap(NS, "proc_exit", exit)?;
    Ok(())
}

fn read(mut caller: Guest, fd: u32, list: u32, count: u32, result: u32) -> Result<u32, Error> {
    if fd != STDIN {
        return Err(error("invalid input descriptor"));
    }
    let memory = memory(&mut caller)?;
    let (bytes, host) = memory.data_and_store_mut(&mut caller);
    let range = first_buffer(bytes, list, count)?;
    let read = match host.turns.receive(&mut bytes[range])? {
        ReadCount::First(n) => {
            caller.set_fuel(FUEL)?;
            n
        }
        ReadCount::Partial(n) => n,
    };
    store(memory.data_mut(&mut caller), result, read as u32)
}

fn write(mut caller: Guest, fd: u32, list: u32, count: u32, result: u32) -> Result<u32, Error> {
    if fd != STDOUT {
        return Err(error("invalid output descriptor"));
    }
    let (bytes, host) = memory(&mut caller)?.data_and_store_mut(&mut caller);
    let range = first_buffer(bytes, list, count)?;
    let len = range.len();
    bytes.get(result as usize..).filter(|s| s.len() >= WORD).ok_or_else(invalid)?;
    host.turns.send(&bytes[range])?;
    store(bytes, result, len as u32)
}

fn memory(caller: &mut Guest) -> Result<Memory, Error> {
    caller.get_export("memory").and_then(Extern::into_memory).ok_or_else(invalid)
}

fn empty_environment(mut caller: Guest, count: u32, size: u32) -> Result<u32, Error> {
    let bytes = memory(&mut caller)?.data_mut(&mut caller);
    store(bytes, count, 0)?;
    store(bytes, size, 0)
}

// A short transfer is valid. Touch only one nonempty buffer, even when vectors alias each other.
fn first_buffer(bytes: &[u8], list: u32, count: u32) -> Result<Range<usize>, Error> {
    if count > MAX_VECTORS {
        return Err(invalid());
    }
    let vectors = bytes.get(list as usize..).and_then(|s| s.get(..count as usize * WORD * 2)).ok_or_else(invalid)?;
    for vector in vectors.as_chunks::<{ WORD * 2 }>().0 {
        let start = u32::from_le_bytes(vector[..WORD].try_into().map_err(|_| invalid())?) as usize;
        let len = u32::from_le_bytes(vector[WORD..].try_into().map_err(|_| invalid())?) as usize;
        if len != 0 {
            let end = start.checked_add(len).filter(|&end| end <= bytes.len()).ok_or_else(invalid)?;
            return Ok(start..end);
        }
    }
    Err(invalid())
}

fn store(bytes: &mut [u8], at: u32, value: u32) -> Result<u32, Error> {
    let dest = bytes.get_mut(at as usize..).and_then(|s| s.get_mut(..WORD)).ok_or_else(invalid)?;
    dest.copy_from_slice(&value.to_le_bytes());
    Ok(0)
}

fn invalid() -> Error {
    error("invalid memory access")
}

fn exit(mut caller: Guest, status: i32) -> Result<(), Error> {
    caller.data_mut().exit = Some(status);
    Err(error("command exited"))
}
