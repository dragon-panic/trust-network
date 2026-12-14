//! Comparison only. Both copies are checked against the module's memory.
use wasmi::{Config, Engine, Linker, Module, Store};

pub struct Runtime {
    engine: Engine,
    module: Module,
    linker: Linker<()>,
}

impl Runtime {
    pub fn new() -> super::Result<Self> {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, include_bytes!("../../fixtures/list-core.wasm"))?;
        if module.imports().len() != 0 {
            return Err("unexpected core import".into());
        }
        let linker = Linker::new(&engine);
        Ok(Self {
            engine,
            module,
            linker,
        })
    }

    pub fn step(&self, request: &[u8]) -> super::Result<Vec<u8>> {
        let mut store = Store::new(&self.engine, ());
        store.set_fuel(1_000_000)?;
        let instance = self
            .linker
            .instantiate_and_start(&mut store, &self.module)?;
        let memory = instance.get_memory(&store, "memory").ok_or("no memory")?;
        let buffer = instance.get_typed_func::<(), u32>(&store, "buffer")?;
        let step = instance.get_typed_func::<u32, u32>(&store, "step")?;
        let address = buffer.call(&mut store, ())? as usize;
        memory.write(&mut store, address, request)?;
        let size = step.call(&mut store, request.len() as u32)? as usize;
        if !(1..=super::MAX_FRAME).contains(&size) {
            return Err("invalid reply".into());
        }
        let mut result = vec![0; size];
        memory.read(&store, address, &mut result)?;
        Ok(result)
    }
}
