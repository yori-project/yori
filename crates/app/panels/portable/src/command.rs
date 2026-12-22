//! The interpreter and the isolated comparison tool share the entire guest boundary.
use crate::{
    error,
    runtime::{Error, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc},
    streams, wasi,
};
use std::io::{self, Read, Write};
use wasmparser::{Parser, Payload};

const MAX_IMPORTS: u32 = 5;
const MAX_MODULE: usize = streams::MAX_LINE - size_of::<u32>();
const MEMORY: usize = 16 * 1024 * 1024;
const TABLE: usize = 4096;
pub(super) const FUEL: u64 = 1_000_000_000;

pub(super) struct Host {
    limits: StoreLimits,
    pub(super) turns: streams::Turns,
    pub(super) exit: Option<i32>,
}

/// Validate and link before acknowledging, then run the command with only panel pipes.
pub fn run() -> Result<(), Error> {
    let bytes = receive_module()?;
    let engine = crate::engine()?;
    let module = Module::new(&engine, bytes.as_slice())?;
    drop(bytes);
    let mut store = Store::new(&engine, Host::new());
    store.limiter(|host| &mut host.limits);
    store.set_fuel(FUEL)?;
    let mut linker = Linker::new(&engine);
    wasi::bind(&mut linker)?;
    let entry = crate::link(linker, &mut store, &module)?;
    serve(entry, store)
}

fn serve(entry: TypedFunc<(), ()>, mut store: Store<Host>) -> Result<(), Error> {
    let mut output = io::stdout().lock();
    output.write_all(b"ready\n").and_then(|_| output.flush()).map_err(|_| error("broken pipe"))?;
    drop(output);
    match entry.call(&mut store, ()) {
        Err(_) if store.data().exit == Some(0) => Ok(()),
        result => result,
    }
}

fn receive_module() -> Result<Vec<u8>, Error> {
    let mut input = io::stdin().lock();
    let mut header = [0; size_of::<u32>()];
    input.read_exact(&mut header).map_err(|_| error("missing module length"))?;
    let size = u32::from_le_bytes(header) as usize;
    if !(8..=MAX_MODULE).contains(&size) {
        return Err(error("invalid module length"));
    }
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes).map_err(|_| error("missing module bytes"))?;
    // Instantiation executes a start section. Only the explicit entry may run guest code.
    for part in Parser::new(0).parse_all(&bytes) {
        match part.map_err(|_| error("invalid module"))? {
            Payload::StartSection { .. } => return Err(error("implicit start")),
            Payload::ImportSection(section) if section.count() > MAX_IMPORTS => {
                return Err(error("excess imports"));
            }
            _ => {}
        }
    }
    Ok(bytes)
}
impl Host {
    pub(super) fn new() -> Self {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MEMORY)
            .table_elements(TABLE)
            .memories(1)
            .tables(1)
            .instances(1)
            .trap_on_grow_failure(true)
            .build();
        Self { limits, exit: None, turns: streams::Turns::default() }
    }
}
