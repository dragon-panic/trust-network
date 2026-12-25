//! Compare three software transports with the same Wasm guest and pixels.
//! No device or worker pipe. Wall times end at the software back buffer.
use serde_json::{Value, json};
use std::{hint::black_box, time::Instant};
use tn_graphics::{
    batch::Frame,
    package::{Admission, DISPLAY, digest, install, read},
};

#[derive(Clone, Copy, Debug)]
enum Mode {
    Full,
    Dirty,
    Commands,
}

fn usage() -> (i64, i64) {
    let mut r = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // SAFETY: getrusage initializes the output on success.
    unsafe {
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, r.as_mut_ptr()), 0);
        let r = r.assume_init();
        let micros = |t: libc::timeval| t.tv_sec * 1_000_000 + t.tv_usec;
        (micros(r.ru_utime) + micros(r.ru_stime), r.ru_maxrss)
    }
}

fn scale(src: &[u8], [w, h]: [usize; 2], dst: &mut [u8], width: usize) {
    if width == w {
        dst.copy_from_slice(src);
        return;
    }
    let height = dst.len() / 4 / width;
    let input = src.as_chunks::<4>().0;
    for (row, out) in dst
        .as_chunks_mut::<4>()
        .0
        .chunks_exact_mut(width)
        .enumerate()
    {
        let y = (2 * row + 1) * h / (2 * height);
        for (x, p) in out.iter_mut().enumerate() {
            *p = input[y * w + (2 * x + 1) * w / (2 * width)];
        }
    }
}

// One changed horizontal span per row. Count a u32 offset and length per span.
fn upload(src: &[u8], cache: &mut [u8], width: usize, mode: Mode) -> usize {
    if matches!(mode, Mode::Full) {
        cache.copy_from_slice(src);
        return src.len();
    }
    let mut bytes = 0;
    for (new, old) in src
        .chunks_exact(width * 4)
        .zip(cache.chunks_exact_mut(width * 4))
    {
        if new == old {
            continue;
        }
        let first = new
            .iter()
            .zip(old.iter())
            .position(|(a, b)| a != b)
            .unwrap()
            / 4
            * 4;
        let last = (new
            .iter()
            .zip(old.iter())
            .rposition(|(a, b)| a != b)
            .unwrap()
            / 4
            + 1)
            * 4;
        old[first..last].copy_from_slice(&new[first..last]);
        bytes += 8 + last - first;
    }
    bytes
}

fn summary(mut samples: Vec<u128>) -> Value {
    samples.sort_unstable();
    let p = |n| samples[(samples.len() * n as usize).div_ceil(100) - 1];
    json!({"p50_us":p(50) as f64/1000.,"p95_us":p(95) as f64/1000.})
}

fn run(pkg: &[u8], mode: Mode, width: usize, count: i32, hz: i32) -> Result<Value, String> {
    let start = Instant::now();
    let Admission::Graphics(app) = install(pkg, DISPLAY, 1)? else {
        return Err("no drawing".into());
    };
    let mut guest = app.program.start()?;
    let [w, h] = app.area.size;
    let mut cache = vec![0; w * h * 4];
    let height = width * 9 / 16;
    let mut screen = vec![0; width * height * 4];
    let mut times = Vec::new();
    let mut sim = Vec::new();
    let mut transfer = Vec::new();
    let mut presentation = Vec::new();
    let mut response = Vec::new();
    let mut copied = 0;
    let mut guest_bytes = 0;
    let mut startup = 0;
    let mut cpu = 0;
    let mut hashes = Vec::new();
    for n in 0..=120 {
        // Replay two pans and a selection. An input consumes one draw.
        let (kind, a, b) = match n {
            0 => (0, count, 42),
            20 => (2, 32, 0),
            40 => (3, 435, 290),
            80 => (2, -32, 0),
            _ => (1, 60 / hz, 0),
        };
        let begin = Instant::now();
        let batch = guest.frame(kind, a, b, 1)?;
        let simulated = Instant::now();
        let bytes;
        let transferred;
        let frame = |data| Frame::decode(data, w, h, &app.image);
        match mode {
            Mode::Commands => {
                let wire = batch.clone();
                bytes = wire.len();
                transferred = Instant::now();
                let pixels = frame(&wire)?.paint();
                scale(&pixels, [w, h], &mut screen, width);
            }
            Mode::Full | Mode::Dirty => {
                let pixels = frame(&batch)?.paint();
                bytes = upload(&pixels, &mut cache, w, mode);
                transferred = Instant::now();
                scale(&cache, [w, h], &mut screen, width);
            }
        }
        black_box(&screen);
        let done = Instant::now();
        if n == 0 {
            startup = done.duration_since(start).as_micros();
            cpu = usage().0;
        } else {
            times.push(done.duration_since(begin).as_nanos());
            sim.push(simulated.duration_since(begin).as_nanos());
            transfer.push(transferred.duration_since(simulated).as_nanos());
            presentation.push(done.duration_since(transferred).as_nanos());
            if kind != 1 {
                response.push(*times.last().unwrap());
            }
            guest_bytes += batch.len();
            copied += bytes;
        }
        if [20, 40, 80, 120].contains(&n) {
            hashes.push(digest(&screen));
        }
    }
    let (end, rss) = usage();
    let misses = times
        .iter()
        .filter(|&&t| t > 1_000_000_000 / hz as u128)
        .count();
    Ok(
        json!({"mode":format!("{mode:?}"),"viewport":[width,height],"figures":count,"hz":hz,
        "frames":times.len(),"misses":misses,"frame":summary(times),"wasm":summary(sim),
        "prepare_and_transfer":summary(transfer),"present":summary(presentation),"input_to_buffer":summary(response),
        "cpu_us":end-cpu,"peak_rss_kib":rss,"first_frame_us":startup,"queue_capacity":1,
        "input_bytes":120*16,"guest_batch_bytes":guest_bytes,"transport_bytes":copied,
        "output_bytes":screen.len()*120,"checkpoints":hashes}),
    )
}

fn main() -> Result<(), String> {
    let pkg = read(std::env::args().nth(1).ok_or("measure PACKAGE")?, 2 << 20)?;
    let mut rows = Vec::new();
    for width in [800, 1280] {
        for hz in [60, 30] {
            for count in [1, 100, 500] {
                let mut expected = None;
                for mode in [Mode::Full, Mode::Dirty, Mode::Commands] {
                    let mut row = run(&pkg, mode, width, count, hz)?;
                    let hashes = row.as_object_mut().unwrap().remove("checkpoints").unwrap();
                    assert_eq!(expected.get_or_insert(hashes.clone()), &hashes);
                    rows.push(row);
                }
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&rows).unwrap());
    Ok(())
}
