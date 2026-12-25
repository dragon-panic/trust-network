use serde_json::json;
use std::{env, fs, path::Path};
use tn_graphics::{batch::Frame, package::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["sign", options, view, wasm, asset, out] => {
            let pkg = sign(
                serde_json::from_slice(&read(options, 8192)?)?,
                serde_json::from_slice(&read(view, 65536)?)?,
                &read(wasm, 1 << 20)?,
                &read(asset, 256 * 256 * 4)?,
            );
            fs::write(out, pkg)?;
        }
        ["text", file] => {
            if let Admission::Text(rows) = install(&read(file, 2 << 20)?, &[], 1)? {
                for row in rows {
                    println!("{row}");
                }
            }
        }
        ["run", file, trace, out] => {
            let Admission::Graphics(app) = install(&read(file, 2 << 20)?, DISPLAY, 1)? else {
                return Err("missing drawing area".into());
            };
            let mut guest = app.program.start()?;
            let events: Vec<(u32, i32, i32)> = serde_json::from_slice(&read(trace, 16384)?)?;
            let [width, height] = app.area.size;
            let mut log = Vec::new();
            let mut last = None;
            for (i, &(kind, a, b)) in events.iter().enumerate() {
                if (i == 0) != (kind == 0)
                    || kind > 6
                    || (kind == 1 && !app.features.iter().any(|f| f == "ticks/1"))
                {
                    return Err("unsupported input".into());
                }
                let (state, batch) = guest.step(kind, a, b, 1)?;
                let frame = Frame::decode(&batch, width, height, &app.image)?;
                let pixels = frame.paint();
                log.push(json!({"event":[kind,a,b],"state":state,"batch":digest(&batch),"pixels":digest(&pixels)}));
                last = Some((batch, pixels));
            }
            let (batch, pixels) = last.ok_or("empty trace")?;
            let mut frame =
                serde_json::to_value(Frame::decode(&batch, width, height, &app.image)?)?;
            frame["view"] = app.area.view;
            let path = Path::new(out);
            fs::write(path.with_extension("json"), serde_json::to_vec(&frame)?)?;
            fs::write(
                path.with_extension("sha256"),
                format!("{}\n", digest(&pixels)),
            )?;
            fs::write(path.with_extension("rgba"), pixels)?;
            fs::write(path.with_extension("gfx"), batch)?;
            fs::write(path.with_extension("log"), serde_json::to_vec(&log)?)?;
        }
        _ => {
            return Err(
                "trial sign OPTIONS VIEW WASM ASSET PACKAGE | text PACKAGE | run PACKAGE TRACE OUT"
                    .into(),
            );
        }
    }
    Ok(())
}
