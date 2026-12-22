//! Compiling runtime comparison. This standalone build has no release target.
#[path = "../src/command.rs"]
mod command;
#[path = "../src/streams.rs"]
mod streams;
#[path = "../src/wasi.rs"]
mod wasi;
use command::Host;
pub use command::run;
use runtime::{Config, Engine, Error, Linker, Module, Store, Strategy, TypedFunc};
use wasmtime as runtime;

fn engine() -> Result<Engine, Error> {
    let mut config = Config::new();
    config
        .consume_fuel(true)
        .wasm_multi_memory(false)
        .wasm_memory64(false)
        .memory_reservation(0)
        .memory_reservation_for_growth(0)
        .memory_guard_size(0)
        .memory_init_cow(false)
        .native_unwind_info(false)
        .strategy(Strategy::Winch);
    Engine::new(&config)
}

fn link(linker: Linker<Host>, store: &mut Store<Host>, module: &Module) -> Result<TypedFunc<(), ()>, Error> {
    let instance = linker.instantiate(&mut *store, module)?;
    instance.get_memory(&mut *store, "memory").ok_or_else(|| error("missing memory"))?;
    instance.get_typed_func(&mut *store, "_start")
}

fn error(message: &'static str) -> Error {
    Error::msg(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_traps_on_exhaustion() {
        let bytes = wat::parse_str(
            r#"(module (memory (export "memory") 1)
          (func (export "_start") (local i32)
            (loop (local.set 0 (i32.add (local.get 0) (i32.const 1)))
                  (br_if 0 (i32.lt_u (local.get 0) (i32.const 10000))))))"#,
        )
        .unwrap();
        let engine = engine().unwrap();
        let module = Module::new(&engine, bytes.as_slice()).unwrap();
        let mut store = Store::new(&engine, Host::new());
        store.set_fuel(1000).unwrap();
        let entry = link(Linker::new(&engine), &mut store, &module).unwrap();
        let trap = entry.call(&mut store, ()).unwrap_err();
        assert_eq!(trap.downcast_ref::<wasmtime::Trap>(), Some(&wasmtime::Trap::OutOfFuel));
    }
}
