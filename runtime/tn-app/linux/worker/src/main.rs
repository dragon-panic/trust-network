use std::io::{self, Read, Write};
mod component;
use component::Runtime;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MAX_FRAME: usize = 256 * 1024;

unsafe extern "C" {
    fn tn_restrict_worker() -> std::ffi::c_int;
}

fn run() -> Result<()> {
    use app_runtime::admission::Inventory;
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().ok_or("missing mode")?;
    let participant = mode == "--reviewed";
    let approvals = if participant {
        Inventory::reviewed_bytes()?
    } else {
        Inventory::installed_bytes()?
    };

    // SAFETY: the linked function takes no arguments. This single-threaded
    // process owns its descriptors and uses only the two pipes from now on.
    if unsafe { tn_restrict_worker() } != 0 {
        return Err("worker confinement unavailable".into());
    }

    let inventory = if participant {
        Inventory::reviews(&approvals)?
    } else {
        Inventory::parse(&approvals)?
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let runtime = match args.next() {
        None if participant || mode == "--load" => {
            output.write_all(b"TNR2")?;
            output.flush()?;
            let mut length = [0; 4];
            input.read_exact(&mut length)?;
            let len = u32::from_le_bytes(length) as usize;
            if len > app_runtime::admission::MAX_PACKAGE {
                return Err("oversized component".into());
            }
            let mut bytes = vec![0; len];
            input.read_exact(&mut bytes)?;
            Runtime::compile(inventory.component(&bytes)?)?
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
        std::process::exit(1);
    }
}
