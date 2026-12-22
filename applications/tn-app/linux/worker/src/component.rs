use wasmtime::{
    Config, Engine, Store,
    component::{Component, Linker},
};

type Limits = wasmtime::StoreLimits;

mod desktop {
    wasmtime::component::bindgen!({
        path: "../../../guest-kit/wit-host",
        world: "sandbox",
        additional_derives: [serde::Deserialize, serde::Serialize],
    });
}

pub struct Runtime {
    engine: Engine,
    component: Component,
    linker: Linker<Limits>,
}

impl Runtime {
    pub fn compile(bytes: &[u8]) -> super::Result<Self> {
        let mut config = Config::new();
        config.wasm_component_model(true).consume_fuel(true);
        config
            .memory_init_cow(false)
            .memory_reservation(16 << 20)
            .memory_reservation_for_growth(0)
            .memory_guard_size(65536);
        let engine = Engine::new(&config)?;
        // No unsafe native image deserialization or linker-provided imports.
        let component = Component::new(&engine, bytes)?;
        let ty = component.component_type();
        let exports = ty
            .exports(&engine)
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        if ty.imports(&engine).len() != 0 {
            return Err("unsupported component imports".into());
        }
        if exports.as_slice() != ["tn:host-trial/application@0.7.0"] {
            return Err("unsupported component world".into());
        }
        let linker = Linker::new(&engine);
        let runtime = Self {
            engine,
            component,
            linker,
        };
        // Type check and instantiate before signalling readiness for any data.
        let mut store = runtime.store()?;
        desktop::Sandbox::instantiate(&mut store, &runtime.component, &runtime.linker)?;
        Ok(runtime)
    }

    fn store(&self) -> super::Result<Store<Limits>> {
        let mut store = {
            let limits = wasmtime::StoreLimitsBuilder::new()
                .memory_size(16 << 20)
                .memories(1)
                .tables(1)
                .instances(4)
                .table_elements(1024)
                .trap_on_grow_failure(true)
                .build();
            let mut store = Store::new(&self.engine, limits);
            store.limiter(|limits| limits);
            store
        };
        // Wasmtime charges nested strings and lists during result lifting,
        // independently of the instruction budget and the encoded pipe size.
        store.set_hostcall_fuel(96 * 1024);
        store.set_fuel(200_000)?;
        Ok(store)
    }

    pub fn step(&self, request: &[u8]) -> super::Result<Vec<u8>> {
        use desktop::exports::tn::host_trial::application::Event;
        let (state, event): (Vec<u8>, Event) = serde_json::from_slice(request)?;
        if state.len() > 16 * 1024 {
            return Err("oversized state".into());
        }
        let mut store = self.store()?;
        let app = desktop::Sandbox::instantiate(&mut store, &self.component, &self.linker)?;
        let result = app
            .tn_host_trial_application()
            .call_step(&mut store, &state, &event)?;
        let mut encoded = vec![0; super::MAX_FRAME];
        let mut sink = encoded.as_mut_slice();
        serde_json::to_writer(&mut sink, &result)?;
        let len = super::MAX_FRAME - sink.len();
        encoded.truncate(len);
        Ok(encoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use desktop::exports::tn::host_trial::application::Event;
    use serde_json::json;

    fn portable() -> super::super::Result<Runtime> {
        Runtime::compile(include_bytes!(
            "../../../../../experiments/local-applications/fixtures/player.wasm"
        ))
    }

    fn entries(count: usize, width: usize) -> super::super::Result<Event> {
        let rows = (0..count)
            .map(|i| {
                json!({
                    "label":"x".repeat(width),
                    "target":{"schema":"video/webm","token":u64::MAX-i as u64},
                })
            })
            .collect::<Vec<_>>();
        Ok(serde_json::from_value(json!({"Reply":{"Entries":rows}}))?)
    }
    use wasmtime::{Instance, Module, Trap};

    #[test]
    fn refuse_wrong_world_and_imports_before_open() -> super::super::Result<()> {
        // (component (type (func)) (import "f" (func (type 0))))
        let imported =
            b"\0asm\x0d\0\x01\0\x07\x05\x01\x40\x00\x01\x00\x0a\x06\x01\x00\x01f\x01\x00";
        let runtime = portable()?;
        let component = Component::new(&runtime.engine, imported)?;
        assert_eq!(component.component_type().imports(&runtime.engine).len(), 1);
        assert!(Runtime::compile(imported).is_err());
        assert!(Runtime::compile(b"\0asm\x0d\0\x01\0").is_err());
        assert!(Runtime::compile(b"\0asm\x01\0\0\0").is_err());
        assert!(Runtime::compile(&runtime.component.serialize()?).is_err());
        Ok(())
    }

    #[test]
    fn bound_nested_results_separately_from_instruction_and_frame_budgets()
    -> super::super::Result<()> {
        let runtime = portable()?;
        let mut store = runtime.store()?;
        let app = desktop::Sandbox::instantiate(&mut store, &runtime.component, &runtime.linker)?;
        let event = entries(9, 140)?;
        store.set_hostcall_fuel(256);
        let result = app
            .tn_host_trial_application()
            .call_step(&mut store, &[0, 0], &event);
        let Err(error) = result else {
            panic!("unbounded lifting")
        };
        assert!(format!("{error:#}").contains("fuel allocated for hostcalls"));
        assert!(store.get_fuel()? > 0);
        let request = |state: &[u8]| serde_json::to_vec(&(state, &event)).unwrap();
        assert!(runtime.step(&request(&[0, 0])).is_ok());
        assert!(runtime.step(&request(&[0; 16385])).is_err());
        let rejected = runtime.step(&serde_json::to_vec(&([0, 0], entries(1, 65536)?))?)?;
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&rejected)?,
            json!({"Err":"name"})
        );
        let large = entries(1, 65535)?;
        assert!(
            runtime
                .step(&serde_json::to_vec(&([0, 0], large))?)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn guest_cannot_allocate_a_second_memory_or_grow_past_16_mib() -> super::super::Result<()> {
        let runtime = portable()?;
        let mut store = runtime.store()?;
        // Module-defined memories count against the instance budget.
        // (module (memory (export "m") 1))
        let module = Module::new(
            &runtime.engine,
            b"\0asm\x01\0\0\0\x05\x03\x01\x00\x01\x07\x05\x01\x01m\x02\x00",
        )?;
        let instance = Instance::new(&mut store, &module, &[])?;
        let memory = instance.get_memory(&mut store, "m").unwrap();
        memory.grow(&mut store, 255)?;
        assert!(memory.grow(&mut store, 1).is_err());
        assert!(Instance::new(&mut store, &module, &[]).is_err());
        Ok(())
    }

    #[test]
    fn measure_fuel_including_instantiation_and_recover_after_a_trap() -> super::super::Result<()> {
        let runtime = portable()?;
        let mut starved = runtime.store()?;
        starved.set_fuel(1)?;
        let app = desktop::Sandbox::instantiate(&mut starved, &runtime.component, &runtime.linker)?;
        let open = || {
            serde_json::from_value::<Event>(
                json!({"Open":{"available":["Recordings","Presentation"],"request":null,"shortcuts":[]}}),
            )
        };
        let Err(trap) = app
            .tn_host_trial_application()
            .call_step(&mut starved, &[], &open()?)
        else {
            panic!("missing fuel trap")
        };
        assert_eq!(trap.downcast_ref::<Trap>(), Some(&Trap::OutOfFuel));
        for (count, width) in [(2, 15), (9, 140)] {
            let mut samples = Vec::new();
            let mut state = vec![];
            for event in [
                open()?,
                Event::Activate(1),
                entries(count, width)?,
                Event::Activate(100 + count as u32 - 1),
                Event::Activate(2),
                serde_json::from_value(json!({"Reply":{"Completed":null}}))?,
            ] {
                let mut store = runtime.store()?;
                let budget = store.get_fuel()?;
                let app =
                    desktop::Sandbox::instantiate(&mut store, &runtime.component, &runtime.linker)?;
                let reply = app
                    .tn_host_trial_application()
                    .call_step(&mut store, &state, &event)?
                    .expect("valid screening turn");
                state = reply.state;
                samples.push(budget - store.get_fuel()?);
            }
            println!(
                "{count} rows, {width} label bytes, open/browse/list/select/play/feedback fuel {samples:?}"
            );
        }
        Ok(())
    }
}
