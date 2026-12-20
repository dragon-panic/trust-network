use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    process::{Command, Output, Stdio},
};

fn cli(dir: &Path, args: &[&str]) -> Result<Output> {
    let result = Command::new(crate::share_bin())
        .arg("cas")
        .args(args)
        .current_dir(dir)
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(result)
}
fn generate(dir: &Path, length: usize, mode: &str) -> Result<()> {
    let mut f = File::create(dir.join("source"))?;
    let mut buf = [0u8; 8192];
    for at in (0..length).step_by(buf.len()) {
        for (i, b) in buf.iter_mut().enumerate() {
            let n = (at + i) as u64;
            *b = (n.wrapping_mul(1_234_567) >> 13) as u8;
        }
        let n = buf.len().min(length - at);
        f.write_all(&buf[..n])?;
    }
    cli(dir, &["pack", "source", "blocks", "share", "--mode", mode])?;
    Ok(())
}
fn seek(dir: &Path, start: usize, size: usize) -> Result<Value> {
    use std::io::{Seek, SeekFrom};
    let result = cli(
        dir,
        &[
            "read",
            "blocks",
            "share",
            "--start",
            &start.to_string(),
            "--length",
            &size.to_string(),
        ],
    )?;
    let mut source = File::open(dir.join("source"))?;
    source.seek(SeekFrom::Start(start as u64))?;
    let mut expected = vec![0; size];
    source.read_exact(&mut expected)?;
    assert_eq!(result.stdout, expected);
    Ok(serde_json::from_slice(&result.stderr)?)
}
#[given("a file extending five bytes into its second large CAS block")]
fn boundary(w: &mut World) -> Result<()> {
    generate(&w.temp.0, cas::Mode::Large.capacity() + 5, "large")
}

#[given("a generated 32 MiB file in an indexed CAS staging directory")]
fn large(w: &mut World) -> Result<()> {
    generate(&w.temp.0, 32 * 1024 * 1024, "large")
}
#[when("a separate client reads the private share and then seeks across one data block boundary")]
fn full_and_range(w: &mut World) -> Result<()> {
    let dir = &w.temp.0;
    let result = Command::new(crate::share_bin())
        .args(["cas", "read", "blocks", "share"])
        .current_dir(dir)
        .stdout(Stdio::from(File::create(dir.join("copy"))?))
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stats = seek(dir, cas::Mode::Large.capacity() - 3, 8)?;
    assert_eq!(stats["data_blocks"], 2);
    assert_eq!(stats["index_blocks"], 1);
    Ok(())
}
#[then("the full stream matches its source and the seek fetches two data blocks")]
fn same(w: &mut World) -> Result<()> {
    let digest = |name: &str| -> Result<_> {
        let mut h = Sha256::new();
        std::io::copy(&mut File::open(w.temp.0.join(name))?, &mut h)?;
        Ok(h.finalize())
    };
    assert_eq!(digest("source")?, digest("copy")?);
    Ok(())
}
#[given("a small-mode file with more addresses than fit on one index page")]
fn paged(w: &mut World) -> Result<()> {
    generate(&w.temp.0, 1200 * 1024, "small")
}
#[when("the client reads across the boundary described by the split address")]
fn cross_page(w: &mut World) -> Result<()> {
    let stats = seek(&w.temp.0, 126 * 4051 - 4, 9)?;
    fs::write(w.temp.0.join("stats"), serde_json::to_vec(&stats)?)?;
    Ok(())
}
#[then("exactly two index pages and two data blocks produce the expected range")]
fn page_counts(w: &mut World) -> Result<()> {
    let stats: Value = serde_json::from_slice(&fs::read(w.temp.0.join("stats"))?)?;
    assert_eq!(stats["index_blocks"], 2);
    assert_eq!(stats["data_blocks"], 2);
    let first = seek(&w.temp.0, 0, 1)?;
    assert_eq!(first["index_blocks"], 1);
    Ok(())
}
#[given("two private child shares whose payload blocks are offline")]
fn children(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    for (name, bytes) in [("a", "ab"), ("b", "def")] {
        fs::write(d.join(name), bytes)?;
        cli(
            d,
            &[
                "pack",
                name,
                "children",
                &format!("{name}-share"),
                "--mode",
                "small",
            ],
        )?;
    }
    fs::rename(d.join("children"), d.join("offline"))?;
    Ok(())
}
#[when("the publisher indexes the first child twice followed by the second")]
fn compose(w: &mut World) -> Result<()> {
    let o = cli(
        &w.temp.0,
        &[
            "compose", "blocks", "share", "a-share", "a-share", "b-share",
        ],
    )?;
    let stats: Value = serde_json::from_slice(&o.stdout)?;
    assert_eq!(stats["data_blocks"], 0);
    Ok(())
}
#[then("restoring the children yields the concatenation and an exact cross-child range")]
fn compose_read(w: &mut World) -> Result<()> {
    for file in fs::read_dir(w.temp.0.join("offline"))? {
        let file = file?;
        fs::rename(file.path(), w.temp.0.join("blocks").join(file.file_name()))?;
    }
    assert_eq!(
        cli(&w.temp.0, &["read", "blocks", "share"])?.stdout,
        b"ababdef"
    );
    assert_eq!(
        cli(
            &w.temp.0,
            &["read", "blocks", "share", "--start", "3", "--length", "2"]
        )?
        .stdout,
        b"bd"
    );
    Ok(())
}
mod custody;
mod paid;

#[given("the release build of the file sharing CLI and an empty working directory")]
fn release_cli(w: &mut World) -> Result<()> {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::root().join("target"));
    ensure!(
        target.join("release/trust-share").is_file(),
        "build with cargo build --release --locked --offline first"
    );
    ensure!(
        !w.temp.0.join("swarm").exists(),
        "expected a fresh directory"
    );
    Ok(())
}
#[when(
    "three independent households retain overlapping subsets and the publisher goes offline during the paid swarm trial"
)]
fn measured_swarm(w: &mut World) -> Result<()> {
    let trial = Command::new("python3")
        .arg(crate::root().join("experiments/storage/cas-paid-swarm.py"))
        .arg(w.temp.0.join("swarm"))
        .args(["--period-seconds", "60"])
        .output()?;
    ensure!(
        trial.status.success(),
        "{}",
        String::from_utf8_lossy(&trial.stderr)
    );
    fs::write(w.temp.0.join("report"), trial.stdout)?;
    Ok(())
}
#[then(
    "two households serve concurrent verified requests and recovering the final block completes the original file"
)]
fn measured_recovery(w: &mut World) -> Result<()> {
    let r: Value = serde_json::from_slice(&fs::read(w.temp.0.join("report"))?)?;
    assert!(
        r["interrupted"]["peak_concurrent_providers"]
            .as_u64()
            .unwrap_or_default()
            >= 2
    );
    assert_eq!(r["resumed"]["output_bytes"], 32 * 1024 * 1024);
    assert_eq!(r["duplicate_gets"], 0);
    assert_eq!(r["cached_range"]["dispatches"], 0);
    Ok(())
}
#[then(
    "the custodian's balances cover each household's matched deliveries and its audited installment"
)]
fn measured_balances(w: &mut World) -> Result<()> {
    let r: Value = serde_json::from_slice(&fs::read(w.temp.0.join("report"))?)?;
    for host in ["alice", "bob", "carol"] {
        assert_eq!(r["retention"][host], 12);
        assert_eq!(
            r["closing_provider_balances"][host].as_u64(),
            r["delivery"][host].as_u64().map(|n| n + 12)
        );
    }
    assert_eq!(r["closing_provider_balances"]["seed"], 1024);
    Ok(())
}
