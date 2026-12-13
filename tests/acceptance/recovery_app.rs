//! The drill owns a controlling terminal and disposable participant directories.
use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
#[derive(Default)]
pub(super) struct Loss {
    finalized: bool,
    provider: String,
}
#[given("Mira will lose every participant installation after a terminal checkpoint")]
fn final_cutoff(w: &mut World) {
    w.loss.finalized = true;
}
#[given("Mira will lose every participant installation without a terminal checkpoint")]
fn interrupted(w: &mut World) {
    w.loss.finalized = false;
}
#[when(expr = "only the {word} recovery provider survives")]
fn surviving(w: &mut World, provider: String) {
    w.loss.provider = provider;
}
fn drill(w: &World, mode: &str) -> Result<()> {
    ensure!(w.loss.finalized == (mode != "rebuild"));
    let result = std::process::Command::new("python3")
        .args(["experiments/network/recovery.py", mode, &w.loss.provider])
        .env(
            "TN_DRILL_BIN",
            std::path::Path::new(&super::binary("tn")).parent().unwrap(),
        )
        .output()?;
    ensure!(
        result.status.success(),
        "recovery drill failed {}",
        String::from_utf8_lossy(&result.stderr)
    );
    ensure!(String::from_utf8_lossy(&result.stdout).contains("Verified recovery"));
    Ok(())
}
#[then("a fresh home verifies the manifest, preserves the password removal and signs a new note")]
fn complete(w: &mut World) -> Result<()> {
    drill(w, "resume")
}
#[then("she can see the provider gap, rebuild with a fresh authority and reconnect")]
fn rebuild(w: &mut World) -> Result<()> {
    drill(w, "rebuild")
}
#[then("pending edits prevent retirement and a damaged kit or missing archive prevents activation")]
fn corrupted(w: &mut World) -> Result<()> {
    drill(w, "bad")
}
