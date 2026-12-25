//! Measure delivery of a batch to a software renderer and of the resulting
//! pixels back to the driver. No GTK, compositing or scanout in this loop.
use std::{
    io::{self, Read, Write},
    time::Instant,
};
use tn_graphics::{
    batch::{Frame, MAX_BATCH},
    package::{Admission, DISPLAY, install},
};

// With both processes on one CPU the driver may still be asleep when
// the renderer finishes painting. Keep paint out of the command time.
fn proceed(input: &mut impl Read) -> io::Result<()> {
    let mut signal = [0];
    input.read_exact(&mut signal)?;
    if signal != *b"+" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let package = include_bytes!("../../fixtures/valley.pkg");
    let Admission::Graphics(app) = install(package, DISPLAY, 1)? else {
        return Err("missing valley".into());
    };
    let [width, height] = app.area.size;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    output.write_all(b"PIPE")?;
    output.flush()?;
    let mut header = [0; 4];
    while input.read(&mut header[..1])? != 0 {
        input.read_exact(&mut header[1..])?;
        let size = u32::from_le_bytes(header) as usize;
        if size > MAX_BATCH {
            return Err("oversized batch".into());
        }
        let mut batch = vec![0; size];
        input.read_exact(&mut batch)?;
        output.write_all(b"B")?;
        output.flush()?;
        proceed(&mut input)?;
        let start = Instant::now();
        let frame = Frame::decode(&batch, width, height, &app.image)?;
        let decoded = Instant::now();
        let pixels = frame.paint();
        let painted = Instant::now();
        for duration in [decoded - start, painted - decoded] {
            output.write_all(&(duration.as_nanos() as u64).to_le_bytes())?;
        }
        output.flush()?;
        proceed(&mut input)?;
        output.write_all(&pixels)?;
        output.flush()?;
    }
    Ok(())
}
