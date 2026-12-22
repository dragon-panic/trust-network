//! Wrap a Rust core module using the embedded WIT metadata. No WASI adapter.
use std::{env, fs};
use wasmparser::{Parser, Payload};
use wit_component::ComponentEncoder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let input = args.next().ok_or("expected core module")?;
    let output = args.next().ok_or("expected component destination")?;
    let module = fs::read(input)?;
    let component = ComponentEncoder::default()
        .module(&module)?
        .validate(true)
        .encode()?;
    // ComponentEncoder wires an internal adapter to the guest's types and
    // step function. Only imports of the outer component reach the host.
    let mut depth = 0;
    for payload in Parser::new(0).parse_all(&component) {
        match payload? {
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth != 0 => depth -= 1,
            Payload::ImportSection(imports) if imports.count() != 0 => {
                return Err("unexpected core import".into());
            }
            Payload::ComponentImportSection(imports) if depth == 0 && imports.count() != 0 => {
                return Err("unexpected host import".into());
            }
            Payload::ComponentExportSection(exports) if depth == 0 => {
                for export in exports {
                    println!("export {}", export?.name.0);
                }
            }
            _ => (),
        }
    }
    println!(
        "{} bytes, zero host imports and zero core imports",
        component.len()
    );
    fs::write(output, component)?;
    Ok(())
}
