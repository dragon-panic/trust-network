//! Synthetic pipe workload. No installed application interprets these bytes.
include!("../../../guest-kit/bindings.rs");
sandbox!(Trial, "../../guest-kit/wit-host");
mod valley;

struct Trial;

impl Guest for Trial {
    fn step(state: Vec<u8>, event: Event) -> Result<Frame, String> {
        let data = match event {
            Event::Change((kind, values)) => {
                let (a, b) = values.split_once(',').ok_or("input")?;
                let a = a.parse().map_err(|_| "a")?;
                let b = b.parse().map_err(|_| "b")?;
                if kind != 0 {
                    if state.len() != 28 {
                        return Err("world".into());
                    }
                    // The private guest buffer holds 8 + 16 KiB + 64 KiB.
                    unsafe {
                        std::ptr::copy_nonoverlapping(state.as_ptr(), valley::buffer(), 28);
                    }
                    valley::restore(28);
                }
                let out = valley::step(kind, a, b, 1);
                // Read only the initialized header, then the bounded payload.
                let size = unsafe { out.add(4).cast::<u32>().read_unaligned() } as usize;
                assert!(size <= 65536);
                let payload = unsafe { std::slice::from_raw_parts(out.add(8), 28 + size) };
                if payload.len() > 16384 {
                    return Err("state limit".into());
                }
                payload.to_vec()
            }
            // Fault probes, never used as a transport for the simulation.
            Event::Activate(1) => vec![0; 800 * 450 * 4],
            Event::Activate(2) => loop {
                std::hint::spin_loop();
            },
            Event::Activate(3) => state,
            _ => return Err("event".into()),
        };
        Ok(Frame {
            state: data,
            controls: vec![],
            bindings: vec![],
            messages: vec![],
            proposal: None,
        })
    }
}
