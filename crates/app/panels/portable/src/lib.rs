//! Isolated interpreter for a single API 4 guest.
mod command;
mod streams;
mod wasi;
use command::Host;
pub use command::run;
use runtime::{Config, EnforcedLimits, Engine, Error, Linker, Module, Store, TypedFunc};
use wasmi as runtime;

fn engine() -> Result<Engine, Error> {
    let mut config = Config::default();
    config.enforced_limits(EnforcedLimits::strict()).consume_fuel(true).wasm_multi_memory(false);
    Ok(Engine::new(&config))
}

fn link(linker: Linker<Host>, store: &mut Store<Host>, module: &Module) -> Result<TypedFunc<(), ()>, Error> {
    let instance = linker.instantiate_and_start(&mut *store, module)?;
    instance.get_memory(&*store, "memory").ok_or_else(|| error("missing memory"))?;
    instance.get_typed_func(&*store, "_start")
}

fn error(message: &'static str) -> Error {
    Error::new(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_traps_on_exhaustion() {
        let bytes = wat::parse_str(r#"(module (func (export "_start") (loop br 0)))"#).unwrap();
        let engine = engine().unwrap();
        let module = Module::new(&engine, bytes.as_slice()).unwrap();
        let mut store = Store::new(&engine, Host::new());
        store.set_fuel(1000).unwrap();
        let instance = Linker::new(&engine).instantiate_and_start(&mut store, &module).unwrap();
        let entry = instance.get_typed_func::<(), ()>(&store, "_start").unwrap();
        let trap = entry.call(&mut store, ()).unwrap_err();
        assert!(matches!(trap.as_trap_code(), Some(wasmi::TrapCode::OutOfFuel)));
    }
}
