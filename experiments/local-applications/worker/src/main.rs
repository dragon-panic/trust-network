use std::io::{self, Read, Write};

#[cfg(feature = "component")]
mod component;
#[cfg(feature = "component")]
use component::Runtime;
#[cfg(all(feature = "interpreter", not(feature = "component")))]
mod interpreter;
#[cfg(all(feature = "interpreter", not(feature = "component")))]
use interpreter::Runtime;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MAX_FRAME: usize = 256 * 1024;

#[cfg(feature = "restricted")]
unsafe extern "C" {
    fn tn_restrict_worker() -> std::ffi::c_int;
}

fn run() -> Result<()> {
    #[cfg(feature = "restricted")]
    // SAFETY: the linked function takes no arguments. This single-threaded
    // process owns its descriptors and uses only the two pipes from now on.
    if unsafe { tn_restrict_worker() } != 0 {
        return Err("worker confinement unavailable".into());
    }

    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut args = std::env::args_os().skip(1);
    let runtime = match args.next() {
        None => Runtime::new()?,
        #[cfg(feature = "restricted")]
        Some(arg) if arg == "--load" && args.next().is_none() => {
            output.write_all(b"TNR1")?;
            output.flush()?;
            let mut length = [0; 4];
            input.read_exact(&mut length)?;
            let len = u32::from_le_bytes(length) as usize;
            if len > 1024 * 1024 {
                return Err("oversized component".into());
            }
            let mut bytes = vec![0; len];
            input.read_exact(&mut bytes)?;
            // Independent of the test signing key. No arbitrary code loader.
            const APPROVED: &[&[u8]] = &[
                include_bytes!("../../fixtures/list.wasm"),
                include_bytes!("../../fixtures/sidebar.wasm"),
                include_bytes!("../../fixtures/shortcuts.wasm"),
                include_bytes!("../../fixtures/notes.wasm"),
                include_bytes!("../../fixtures/quill.wasm"),
                include_bytes!("../../fixtures/publisher.wasm"),
                include_bytes!("../../fixtures/caller.wasm"),
                include_bytes!("../../fixtures/resources.wasm"),
                include_bytes!("../../fixtures/sessions.wasm"),
                include_bytes!("../../fixtures/screening.wasm"),
                include_bytes!("../../fixtures/files.wasm"),
                include_bytes!("../../fixtures/viewer.wasm"),
                include_bytes!("../../fixtures/crop-1.3.wasm"),
                include_bytes!("../../fixtures/crop-1.4.wasm"),
                include_bytes!("../../fixtures/square-1.0.wasm"),
                include_bytes!("../../fixtures/estimator-1.0.wasm"),
            ];
            if !APPROVED.contains(&bytes.as_slice()) {
                return Err("unknown developer fixture".into());
            }
            Runtime::compile(&bytes)?
        }
        _ => return Err("unsupported mode".into()),
    };
    output.write_all(b"TNA1")?;
    output.flush()?;
    let mut header = [0u8; 4];
    while input.read(&mut header[..1])? != 0 {
        input.read_exact(&mut header[1..])?;
        let len = u32::from_le_bytes(header) as usize;
        if len > MAX_FRAME {
            return Err("oversized request".into());
        }
        let mut request = vec![0; len];
        input.read_exact(&mut request)?;
        let encoded = runtime.step(&request)?;
        if encoded.len() > MAX_FRAME {
            return Err("oversized response".into());
        }
        output.write_all(&(encoded.len() as u32).to_le_bytes())?;
        output.write_all(&encoded)?;
        output.flush()?;
    }
    Ok(())
}

fn main() {
    if run().is_err() {
        eprintln!("Component worker failed");
        std::process::exit(1);
    }
}
