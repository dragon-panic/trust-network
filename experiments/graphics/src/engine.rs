//! In-process laboratory for reviewed fixtures only. This does not run the
//! component worker's process policy, WIT lifting or JSON pipe.
use std::{
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use wasmtime::{
    Config, Engine, Instance, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};

const STATE: usize = 16 << 10;
use crate::batch::MAX_BATCH as BATCH;
const MEMORY: usize = 16 << 20;
const FUEL: u64 = 2_000_000;
const WALL: Duration = Duration::from_millis(50);

type Result<T> = std::result::Result<T, String>;
type Machine = Store<StoreLimits>;

// One active call per compiled program. Sleep indefinitely between turns.
// Changing the deadline and advancing the epoch take the same lock so a
// late timer from a previous turn cannot interrupt the new one.
#[derive(Clone)]
struct Watchdog {
    deadline: Arc<Mutex<Option<Instant>>>,
    wake: mpsc::SyncSender<()>,
}

impl Watchdog {
    fn new(engine: Engine) -> Result<Self> {
        let deadline = Arc::new(Mutex::new(None::<Instant>));
        let timer = deadline.clone();
        let (wake, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .spawn(move || {
                while rx.recv().is_ok() {
                    loop {
                        let Some(until) = *timer.lock().unwrap() else {
                            break;
                        };
                        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                            Ok(()) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                let current = timer.lock().unwrap();
                                if *current == Some(until) {
                                    engine.increment_epoch();
                                }
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { deadline, wake })
    }

    fn run<T>(
        &self,
        store: &mut Machine,
        fuel: u64,
        call: impl FnOnce(&mut Machine) -> wasmtime::Result<T>,
    ) -> Result<T> {
        let mut active = self.deadline.lock().unwrap();
        if active.is_some() {
            return Err("concurrent turns".into());
        }
        store.set_fuel(fuel).map_err(|e| e.to_string())?;
        store.set_epoch_deadline(1);
        let until = Instant::now() + WALL;
        *active = Some(until);
        drop(active);
        // One pending notification is enough. The timer always reads the latest deadline.
        let _ = self.wake.try_send(());
        let result = call(store);
        *self.deadline.lock().unwrap() = None;
        if Instant::now() >= until {
            return Err("guest deadline expired".into());
        }
        result.map_err(|e| format!("{e:#}"))
    }
}

pub struct Program {
    module: Module,
    clock: Watchdog,
}

impl Program {
    pub fn compile(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 1 << 20 {
            return Err("oversized guest".into());
        }
        let mut config = Config::new();
        config
            .consume_fuel(true)
            .epoch_interruption(true)
            .memory_init_cow(false)
            .memory_reservation(MEMORY as u64)
            .memory_reservation_for_growth(0)
            .memory_guard_size(65536)
            .wasm_multi_memory(false)
            .wasm_memory64(false);
        let engine = Engine::new(&config).map_err(|e| e.to_string())?;
        let module = Module::new(&engine, bytes).map_err(|e| e.to_string())?;
        if module.imports().len() != 0 {
            return Err("guest imports".into());
        }
        Ok(Self {
            module,
            clock: Watchdog::new(engine)?,
        })
    }

    pub fn start(&self) -> Result<Guest> {
        self.instantiate(FUEL)
    }

    fn instantiate(&self, fuel: u64) -> Result<Guest> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MEMORY)
            .memories(1)
            .tables(1)
            .instances(1)
            .table_elements(1024)
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(self.module.engine(), limits);
        store.limiter(|limits| limits);
        let instance = self.clock.run(&mut store, fuel, |store| {
            Instance::new(store, &self.module, &[])
        })?;
        let mut export = |name| {
            instance
                .get_func(&mut store, name)
                .ok_or_else(|| format!("missing {name}"))
        };
        let step = export("step")?;
        let restore = export("restore")?;
        let buffer = export("buffer")?;
        let media = instance
            .get_func(&mut store, "media")
            .map(|func| func.typed(&store).map_err(|e| e.to_string()))
            .transpose()?;
        let resource = instance
            .get_func(&mut store, "resource")
            .map(|func| func.typed(&store).map_err(|e| e.to_string()))
            .transpose()?;
        Ok(Guest {
            media,
            resource,
            memory: instance
                .get_memory(&mut store, "memory")
                .ok_or("missing memory")?,
            step: step.typed(&store).map_err(|e| e.to_string())?,
            restore: restore.typed(&store).map_err(|e| e.to_string())?,
            buffer: buffer.typed(&store).map_err(|e| e.to_string())?,
            clock: self.clock.clone(),
            store,
        })
    }
}

pub struct Guest {
    media: Option<TypedFunc<(u32, u32, u32), u32>>,
    resource: Option<TypedFunc<u32, u32>>,
    store: Machine,
    memory: Memory,
    step: TypedFunc<(u32, i32, i32, u32), u32>,
    restore: TypedFunc<u32, ()>,
    buffer: TypedFunc<(), u32>,
    clock: Watchdog,
}

impl Guest {
    pub fn media(&mut self, event: u32, slot: u32, handle: u32) -> Result<u32> {
        let turn = self.media.as_ref().ok_or("missing media export")?;
        self.clock.run(&mut self.store, FUEL, |store| {
            turn.call(store, (event, slot, handle))
        })
    }

    /// A separate turn, never a callback from drawing or from a service.
    pub fn resource(&mut self, event: &[u8]) -> Result<Vec<u8>> {
        if !(1..=1025).contains(&event.len()) {
            return Err("resource event limit".into());
        }
        let turn = self.resource.as_ref().ok_or("missing resource export")?;
        let ptr = self.clock.run(&mut self.store, FUEL, |store| {
            let input = self.buffer.call(&mut *store, ())?;
            self.memory.write(&mut *store, input as usize, event)?;
            turn.call(store, event.len() as u32)
        })?;
        let (header, body) = self
            .memory
            .data(&self.store)
            .get(ptr as usize..)
            .and_then(|bytes| bytes.split_at_checked(4))
            .ok_or("bad resource pointer")?;
        let size = u32::from_le_bytes(header.try_into().unwrap()) as usize;
        if !(5..=517).contains(&size) {
            return Err("resource request limit".into());
        }
        Ok(body.get(..size).ok_or("short resource request")?.to_vec())
    }

    pub fn restore(&mut self, state: &[u8]) -> Result<()> {
        if state.len() > STATE {
            return Err("oversized state".into());
        }
        self.clock.run(&mut self.store, FUEL, |store| {
            let ptr = self.buffer.call(&mut *store, ())?;
            self.memory.write(&mut *store, ptr as usize, state)?;
            self.restore.call(store, state.len() as u32)
        })
    }

    pub fn step(&mut self, kind: u32, a: i32, b: i32, handle: u32) -> Result<(Vec<u8>, Vec<u8>)> {
        let (state, batch) = self.invoke(kind, a, b, handle)?;
        Ok((state.to_vec(), batch.to_vec()))
    }

    /// Keep the simulation resident. Only the drawing batch crosses the boundary.
    pub fn frame(&mut self, kind: u32, a: i32, b: i32, handle: u32) -> Result<Vec<u8>> {
        let (_, batch) = self.invoke(kind, a, b, handle)?;
        Ok(batch.to_vec())
    }

    fn invoke(&mut self, kind: u32, a: i32, b: i32, handle: u32) -> Result<(&[u8], &[u8])> {
        let ptr = self.clock.run(&mut self.store, FUEL, |store| {
            self.step.call(store, (kind, a, b, handle))
        })?;
        let output = self
            .memory
            .data(&self.store)
            .get(ptr as usize..)
            .ok_or("bad pointer")?;
        unpack(output)
    }
}

fn unpack(output: &[u8]) -> Result<(&[u8], &[u8])> {
    let (header, data) = output.split_at_checked(8).ok_or("short header")?;
    let state = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
    let batch = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    if state > STATE || batch > BATCH {
        return Err("oversized reply".into());
    }
    let (state, data) = data.split_at_checked(state).ok_or("short state")?;
    Ok((state, data.get(..batch).ok_or("short batch")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_replies_before_copying() {
        let mut reply = vec![0; 8 + STATE + BATCH];
        reply[..4].copy_from_slice(&(STATE as u32).to_le_bytes());
        reply[4..8].copy_from_slice(&(BATCH as u32).to_le_bytes());
        assert_eq!(unpack(&reply).unwrap().1.len(), BATCH);
        for size in [7, 8, 8 + STATE - 1, reply.len() - 1] {
            assert!(unpack(&reply[..size]).is_err());
        }
        for (offset, len) in [(4, BATCH as u32 + 1), (4, u32::MAX), (0, STATE as u32 + 1)] {
            let mut bad = reply.clone();
            bad[offset..offset + 4].copy_from_slice(&len.to_le_bytes());
            assert!(unpack(&bad).is_err());
        }
    }

    #[test]
    fn reject_imports_and_excessive_memory() {
        // (module (import "a" "b" (memory 1)))
        let imported = b"\0asm\x01\0\0\0\x02\x08\x01\x01a\x01b\x02\x00\x01";
        assert_eq!(Program::compile(imported).err().unwrap(), "guest imports");
        // (module (memory 257))
        let huge = b"\0asm\x01\0\0\0\x05\x04\x01\x00\x81\x02";
        let error = Program::compile(huge).unwrap().start().err().unwrap();
        assert!(error.contains("memory"), "{error}");
    }

    #[test]
    fn stop_non_yielding_start_with_either_budget() {
        // (module (func (loop br 0)) (start 0))
        let spin = b"\0asm\x01\0\0\0\x01\x04\x01\x60\x00\x00\x03\x02\x01\x00\x08\x01\x00\x0a\x09\x01\x07\x00\x03\x40\x0c\x00\x0b\x0b";
        let app = Program::compile(spin).unwrap();
        let error = app.instantiate(100).err().unwrap();
        assert!(error.contains("fuel"), "{error}");
        assert_eq!(
            app.instantiate(u64::MAX / 2).err().unwrap(),
            "guest deadline expired"
        );
        assert!(app.instantiate(100).err().unwrap().contains("fuel"));
    }
}
