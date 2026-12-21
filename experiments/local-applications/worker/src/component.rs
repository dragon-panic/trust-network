use wasmtime::{
    Config, Engine, Store,
    component::{Component, Linker},
};

wasmtime::component::bindgen!({
    path: "../wit",
    world: "player",
    additional_derives: [serde::Deserialize, serde::Serialize],
});
use exports::tn::local::application::{Event, Row, View};

fn check_rows(rows: &[Row], heading: &str, button: Option<&(u8, String)>) -> super::Result<()> {
    let mut ids = [false; 256];
    let mut text = heading.len();
    if let Some((id, label)) = button {
        ids[*id as usize] = true;
        text += label.len();
    }
    if rows.is_empty() || rows.len() >= 128 {
        return Err("invalid list size".into());
    }
    for row in rows {
        if row.seconds == 0 || std::mem::replace(&mut ids[row.id as usize], true) {
            return Err("invalid row".into());
        }
        text += row.label.len();
    }
    if text > 64 * 1024 {
        return Err("view text too long".into());
    }
    Ok(())
}

fn check_view(view: &View) -> super::Result<()> {
    check_rows(&view.rows, &view.heading, Some(&view.button))?;
    if !view.rows.iter().any(|r| r.id == view.selected) {
        return Err("invalid selection".into());
    }
    Ok(())
}

#[cfg(feature = "restricted")]
type Limits = wasmtime::StoreLimits;
#[cfg(not(feature = "restricted"))]
type Limits = ();

mod desktop {
    wasmtime::component::bindgen!({
        path: "../wit-host",
        world: "sandbox",
        additional_derives: [serde::Deserialize, serde::Serialize],
    });
}

mod resources {
    wasmtime::component::bindgen!({
        path: "../wit-resources",
        world: "workspace",
        additional_derives: [serde::Deserialize, serde::Serialize],
    });
}

mod estimate {
    wasmtime::component::bindgen!({
        path: "../wit-estimator",
        world: "estimator",
        additional_derives: [serde::Deserialize, serde::Serialize],
    });
}

mod photo {
    wasmtime::component::bindgen!({
        path: "../wit-photo",
        world: "editor",
        additional_derives: [serde::Deserialize, serde::Serialize],
    });
}

#[derive(Clone, Copy)]
enum World {
    Desktop,
    List,
    Resources,
    Photo,
    Estimate,
}

pub struct Runtime {
    world: World,
    engine: Engine,
    component: Component,
    linker: Linker<Limits>,
}

impl Runtime {
    pub fn new() -> super::Result<Self> {
        Self::compile(include_bytes!("../../fixtures/list.wasm"))
    }

    pub fn compile(bytes: &[u8]) -> super::Result<Self> {
        let mut config = Config::new();
        config.wasm_component_model(true).consume_fuel(true);
        #[cfg(feature = "restricted")]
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
        let world = match exports.as_slice() {
            ["tn:host-trial/application@0.2.0"] => World::Desktop,
            ["tn:local/resources@0.2.0"] => World::Resources,
            ["tn:local/application@0.1.0"] => World::List,
            ["tn:trial/estimate@0.1.0"] => World::Estimate,
            ["tn:trial/photo@0.1.0"] => World::Photo,
            _ => return Err("unsupported component world".into()),
        };
        let linker = Linker::new(&engine);
        let runtime = Self {
            world,
            engine,
            component,
            linker,
        };
        // Type check and instantiate before signalling readiness for any data.
        let mut store = runtime.store()?;
        match world {
            World::Desktop => {
                desktop::Sandbox::instantiate(&mut store, &runtime.component, &runtime.linker)?;
            }
            World::Resources => {
                resources::Workspace::instantiate(&mut store, &runtime.component, &runtime.linker)?;
            }
            World::Estimate => {
                estimate::Estimator::instantiate(&mut store, &runtime.component, &runtime.linker)?;
            }
            World::Photo => {
                photo::Editor::instantiate(&mut store, &runtime.component, &runtime.linker)?;
            }
            World::List => {
                Player::instantiate(&mut store, &runtime.component, &runtime.linker)?;
            }
        }
        Ok(runtime)
    }

    fn store(&self) -> super::Result<Store<Limits>> {
        #[cfg(feature = "restricted")]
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
        #[cfg(not(feature = "restricted"))]
        let mut store = Store::new(&self.engine, ());
        // Wasmtime charges nested strings and lists during result lifting,
        // independently of the instruction budget and the encoded pipe size.
        store.set_hostcall_fuel(96 * 1024);
        store.set_fuel(if cfg!(feature = "restricted") {
            200_000
        } else {
            1_000_000
        })?;
        Ok(store)
    }

    pub fn step(&self, request: &[u8]) -> super::Result<Vec<u8>> {
        if matches!(self.world, World::Desktop) {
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
            return Ok(encoded);
        }
        if matches!(self.world, World::Estimate) {
            let input: estimate::exports::tn::trial::estimate::Fields =
                serde_json::from_slice(request)?;
            let mut store = self.store()?;
            let guest =
                estimate::Estimator::instantiate(&mut store, &self.component, &self.linker)?;
            let result = guest
                .tn_trial_estimate()
                .call_calculate(&mut store, input)?;
            return Ok(serde_json::to_vec(&result)?);
        }
        if matches!(self.world, World::Photo) {
            let selection: photo::exports::tn::trial::photo::Selection =
                serde_json::from_slice(request)?;
            let mut store = self.store()?;
            let guest = photo::Editor::instantiate(&mut store, &self.component, &self.linker)?;
            let crop = guest.tn_trial_photo().call_develop(&mut store, selection)?;
            return Ok(serde_json::to_vec(&crop)?);
        }
        if matches!(self.world, World::Resources) {
            let model: resources::exports::tn::local::resources::Model =
                serde_json::from_slice(request)?;
            if model.entries.len() > 24
                || model.page.len() > 32
                || model.activation.as_ref().is_some_and(|a| a.len() > 32)
                || model
                    .entries
                    .iter()
                    .any(|e| e.label.len() > 512 || e.status.len() > 128)
            {
                return Err("invalid resource view".into());
            }
            let mut store = self.store()?;
            let guest =
                resources::Workspace::instantiate(&mut store, &self.component, &self.linker)?;
            let result = guest
                .tn_local_resources()
                .call_step(&mut store, &model)?
                .ok();
            return Ok(serde_json::to_vec(&result)?);
        }
        let (previous, event): (Option<View>, Event) = serde_json::from_slice(request)?;
        match (&previous, &event) {
            (None, Event::Open((rows, heading))) => check_rows(rows, heading, None)?,
            (_, Event::Open(_)) | (None, _) => return Err("invalid prior view".into()),
            (Some(view), _) => check_view(view)?,
        }
        let mut store = self.store()?;
        let app = Player::instantiate(&mut store, &self.component, &self.linker)?;
        let reply = app
            .tn_local_application()
            .call_step(&mut store, previous.as_ref(), &event)?;
        if let Ok(reply) = &reply {
            check_view(&reply.view)?;
        }
        let mut encoded = vec![0; super::MAX_FRAME];
        let mut sink = encoded.as_mut_slice();
        serde_json::to_writer(&mut sink, &reply.ok())?;
        let len = super::MAX_FRAME - sink.len();
        encoded.truncate(len);
        Ok(encoded)
    }
}

#[cfg(all(test, feature = "restricted"))]
mod tests {
    use super::*;
    use exports::tn::local::application::{Playback, Row};
    use wasmtime::{Instance, Module, Trap};

    #[test]
    fn refuse_wrong_world_and_imports_before_open() -> super::super::Result<()> {
        // (component (type (func)) (import "f" (func (type 0))))
        let imported =
            b"\0asm\x0d\0\x01\0\x07\x05\x01\x40\x00\x01\x00\x0a\x06\x01\x00\x01f\x01\x00";
        let runtime = Runtime::new()?;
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
        let runtime = Runtime::new()?;
        let mut store = runtime.store()?;
        let app = Player::instantiate(&mut store, &runtime.component, &runtime.linker)?;
        let row = Row {
            id: 1,
            label: "x".repeat(500),
            seconds: 1,
            item: 2,
        };
        let event = Event::Open((vec![row.clone()], "List".into()));
        store.set_hostcall_fuel(256);
        let error = app
            .tn_local_application()
            .call_step(&mut store, None, &event)
            .unwrap_err();
        assert!(format!("{error:#}").contains("fuel allocated for hostcalls"));
        assert!(store.get_fuel()? > 0);
        let request = |event: &Event| serde_json::to_vec(&(None::<View>, event)).unwrap();
        assert!(runtime.step(&request(&event)).is_ok());
        for rows in [vec![row.clone(); 2], vec![row.clone(); 128]] {
            assert!(
                runtime
                    .step(&request(&Event::Open((rows, String::new()))))
                    .is_err()
            );
        }
        for label in ["x".repeat(65536), "\0".repeat(45000)] {
            let event = Event::Open((
                vec![Row {
                    label,
                    ..row.clone()
                }],
                "Title".into(),
            ));
            assert!(runtime.step(&request(&event)).is_err());
        }
        Ok(())
    }

    #[test]
    fn guest_cannot_allocate_a_second_memory_or_grow_past_16_mib() -> super::super::Result<()> {
        let runtime = Runtime::new()?;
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
        let runtime = Runtime::new()?;
        let mut starved = runtime.store()?;
        starved.set_fuel(1)?;
        let app = Player::instantiate(&mut starved, &runtime.component, &runtime.linker)?;
        let trap = app
            .tn_local_application()
            .call_step(&mut starved, None, &Event::Open((vec![], String::new())))
            .unwrap_err();
        assert_eq!(trap.downcast_ref::<Trap>(), Some(&Trap::OutOfFuel));

        for (count, width) in [(2u8, 15), (127, 500)] {
            let view = View {
                rows: (1..=count)
                    .map(|id| Row {
                        id,
                        label: "x".repeat(width),
                        item: u64::from(id) + 100,
                        seconds: 40,
                    })
                    .collect(),
                heading: "Library".into(),
                selected: count,
                button: (255, "Play selected".into()),
            };
            let mut samples = Vec::new();
            for event in [
                Event::Open((view.rows.clone(), view.heading.clone())),
                Event::Select(1),
                Event::Activate(255),
                Event::Playback((1, Playback::Paused)),
            ] {
                let mut store = runtime.store()?;
                let budget = store.get_fuel()?;
                let app = Player::instantiate(&mut store, &runtime.component, &runtime.linker)?;
                let previous = (!matches!(event, Event::Open(_))).then_some(&view);
                let proposal = app
                    .tn_local_application()
                    .call_step(&mut store, previous, &event)?;
                assert!(proposal.is_ok());
                samples.push(budget - store.get_fuel()?);
            }
            println!(
                "{count} rows, {width} label bytes, open/select/activate/feedback fuel {samples:?}"
            );
        }
        Ok(())
    }
}
