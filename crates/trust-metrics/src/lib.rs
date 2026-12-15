//! Optional experiment counters. Each process appends a short line per measured
//! operation. No paths, participant identities, payment data or keys are logged.
use std::{
    fs::OpenOptions,
    io::Write,
    sync::{Mutex, OnceLock},
    time::Instant,
};

fn sink() -> Option<&'static Mutex<std::fs::File>> {
    static FILE: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    FILE.get_or_init(|| {
        let path = std::env::var_os("KERUX_COUNTERS")?;
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .ok()
            .map(Mutex::new)
    })
    .as_ref()
}
pub fn clock() -> Option<Instant> {
    sink().map(|_| Instant::now())
}
pub fn count(name: &str, kind: &str, amount: u64) {
    if let Some(out) = sink()
        && let Ok(mut f) = out.lock()
    {
        let line = format!("{name} {kind} {amount}\n");
        let _ = f.write_all(line.as_bytes());
    }
}

/// Optional application-level link shared by the trial households. Schedule
/// ciphertext bytes on one queue, then release the lock before waiting.
#[derive(serde::Serialize, serde::Deserialize)]
struct Link {
    bytes_per_second: u64,
    seed: u64,
    messages: u64,
    bytes: u64,
    available_us: u64,
}
pub fn reply(bytes: u64) -> anyhow::Result<()> {
    use std::io::{Read, Seek};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let Some(path) = std::env::var_os("KERUX_EXPERIMENT_LINK") else {
        return Ok(());
    };
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    file.lock()?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    let mut link: Link = serde_json::from_slice(&data)?;
    anyhow::ensure!(link.bytes_per_second > 0, "link rate must be positive");
    let now = || -> anyhow::Result<u64> {
        Ok(u64::try_from(
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros(),
        )?)
    };
    let noise = types::Address::of(&serde_json::to_vec(&(link.seed, link.messages))?);
    let jitter = u64::from(u16::from_be_bytes(noise.as_bytes()[..2].try_into()?)) % 41;
    let mut finish = now()? + (60 + jitter) * 1000;
    if bytes != 0 {
        finish =
            finish.max(link.available_us) + (bytes * 1_000_000).div_ceil(link.bytes_per_second);
        link.available_us = finish;
    }
    link.messages += 1;
    link.bytes += bytes;
    file.rewind()?;
    let encoded = serde_json::to_vec(&link)?;
    file.write_all(&encoded)?;
    file.set_len(encoded.len() as u64)?;
    drop(file);
    std::thread::sleep(Duration::from_micros(finish.saturating_sub(now()?)));
    Ok(())
}

// Count framed traffic at the server end only, after the FIFO rendezvous.
pub struct Traffic<'a, T>(pub &'a str, pub T);

impl<T: std::io::Read> std::io::Read for Traffic<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.1.read(buf)?;
        if n > 0 {
            count("operator_bytes", self.0, n as u64);
        }
        Ok(n)
    }
}

impl<T: std::io::Write> std::io::Write for Traffic<'_, T> {
    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        // Record the reply before the client can receive it and finish a
        // measurement. A failed send aborts the trial.
        count("operator_bytes", self.0, buf.len() as u64);
        self.1.write_all(buf)
    }

    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.1.write(buf)?;
        count("operator_bytes", self.0, n as u64);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.1.flush()
    }
}
